//! Optional typed update routing. Filters apply globally. Middleware wraps the
//! first matching route, in registration order, and may short-circuit delivery.
mod callback;
mod context;
mod order;
#[cfg(feature = "polling")]
mod polling;

use crate::{
    Bot, Error,
    storage::{DedupStore, DialogKey, DialogStore},
    types::Update,
};
#[cfg(any(feature = "polling", feature = "webhook"))]
use crate::{
    RawUpdate,
    incoming::{DecodeHook, Incoming},
};
pub use callback::CallbackData;
#[cfg(feature = "multibot")]
pub(crate) use context::sent_at;
pub use context::{Command, Context};
use std::{collections::HashMap, pin::Pin, sync::Arc};
use tokio::sync::Semaphore;

type Task = Pin<Box<dyn Future<Output = Result<(), Error>> + Send>>;
type Action = Arc<dyn Fn(Context) -> Task + Send + Sync>;
type Layer = Arc<dyn Fn(Context, Next) -> Task + Send + Sync>;
type ErrorHandler = Arc<dyn Fn(i64, Error) -> Task + Send + Sync>;
type Predicate = Arc<dyn Fn(&Context) -> bool + Send + Sync>;

#[derive(Clone, Default)]
struct Routes {
    username: Option<Arc<str>>,
    filters: Vec<Predicate>,
    layers: Vec<Layer>,
    rules: Vec<(Predicate, Action)>,
    // Exact routes record how many predicates preceded them, so an indexed
    // hit never bypasses an earlier generic handler.
    commands: HashMap<String, (usize, Action)>,
    callbacks: HashMap<String, (usize, Action)>,
    fallback: Option<Action>,
    on_error: Option<ErrorHandler>,
    #[cfg(any(feature = "polling", feature = "webhook"))]
    undecodable: DecodeHook,
}

impl Routes {
    async fn failed(&self, id: i64, error: Error) -> Result<(), Error> {
        match &self.on_error {
            Some(handler) => handler(id, error).await,
            None => Err(error),
        }
    }
    async fn run(self: Arc<Self>, ctx: Context) -> Result<(), Error> {
        let id = ctx.update.update_id;
        let next = Next {
            routes: self.clone(),
            index: 0,
        };
        match next.run(ctx).await {
            Ok(()) => Ok(()),
            Err(error) => self.failed(id, error).await,
        }
    }
    fn resolve(&self, ctx: &Context) -> Option<&Action> {
        let exact = if let Some(data) = ctx.callback_data() {
            self.callbacks.get(data)
        } else if !self.commands.is_empty() {
            ctx.command().and_then(|cmd| {
                if cmd.name.bytes().any(|b| b.is_ascii_uppercase()) {
                    self.commands.get(&cmd.name.to_ascii_lowercase())
                } else {
                    self.commands.get(cmd.name)
                }
            })
        } else {
            None
        };
        let end = exact.map_or(self.rules.len(), |(n, _)| *n);
        for (matches, handler) in &self.rules[..end] {
            if matches(ctx) {
                return Some(handler);
            }
        }
        exact.map(|(_, handler)| handler).or(self.fallback.as_ref())
    }
}

/// The rest of the middleware chain. Consumed on use to avoid duplicate delivery.
pub struct Next {
    routes: Arc<Routes>,
    index: usize,
}
impl Next {
    /// Continue with the next layer or the first matching handler.
    pub async fn run(mut self, ctx: Context) -> Result<(), Error> {
        if let Some(layer) = self.routes.layers.get(self.index).cloned() {
            self.index += 1;
            return layer(ctx, self).await;
        }
        if let Some(action) = self.routes.resolve(&ctx) {
            return action(ctx).await;
        }
        Ok(())
    }
}

/// One bot's routes. Clones share chat locks and the concurrency budget.
/// By default at most 32 handlers run concurrently. Configure before cloning.
#[derive(Clone)]
pub struct Router {
    bot: Bot,
    routes: Arc<Routes>,
    dialogs: Option<Arc<dyn DialogStore>>,
    dedup: Option<Arc<dyn DedupStore>>,
    lanes: Arc<order::Lanes>,
    slots: Arc<Semaphore>,
    #[cfg(feature = "multibot")]
    pub(crate) fleet_slots: Option<Arc<Semaphore>>,
    #[cfg(feature = "polling")]
    concurrency: usize,
}

fn action<F, Fut>(f: F) -> Action
where
    F: Fn(Context) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<(), Error>> + Send + 'static,
{
    Arc::new(move |ctx| Box::pin(f(ctx)))
}

impl Bot {
    pub fn router(self) -> Router {
        Router::new(self)
    }
    /// Start a command-based router.
    pub fn on_command<F, Fut>(self, name: &str, handler: F) -> Router
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        self.router().on_command(name, handler)
    }
}

impl Router {
    pub fn new(bot: Bot) -> Self {
        Self {
            bot,
            routes: Arc::default(),
            dialogs: None,
            dedup: None,
            lanes: Arc::default(),
            slots: Arc::new(Semaphore::new(32)),
            #[cfg(feature = "multibot")]
            fleet_slots: None,
            #[cfg(feature = "polling")]
            concurrency: 32,
        }
    }
    /// Set a shared limit for this router and subsequent clones.
    pub fn with_concurrency(mut self, n: usize) -> Result<Self, Error> {
        if !(1..=Semaphore::MAX_PERMITS).contains(&n) {
            return Err(Error::Invalid("router concurrency"));
        }
        self.slots = Arc::new(Semaphore::new(n));
        #[cfg(feature = "polling")]
        {
            self.concurrency = n;
        }
        Ok(self)
    }
    /// Enable /command@username. Bare commands work without this setting.
    pub fn username(mut self, name: &str) -> Self {
        Arc::make_mut(&mut self.routes).username =
            Some(name.strip_prefix('@').unwrap_or(name).into());
        self
    }
    /// Rejecting an update skips middleware and handlers and acknowledges it.
    pub fn filter(mut self, allow: impl Fn(&Context) -> bool + Send + Sync + 'static) -> Self {
        Arc::make_mut(&mut self.routes)
            .filters
            .push(Arc::new(allow));
        self
    }
    pub fn middleware<F, Fut>(mut self, layer: F) -> Self
    where
        F: Fn(Context, Next) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        Arc::make_mut(&mut self.routes)
            .layers
            .push(Arc::new(move |ctx, next| Box::pin(layer(ctx, next))));
        self
    }
    /// Register an arbitrary predicate against the full Update, including new event types.
    pub fn on_if<F, Fut>(
        mut self,
        condition: impl Fn(&Context) -> bool + Send + Sync + 'static,
        handler: F,
    ) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        Arc::make_mut(&mut self.routes)
            .rules
            .push((Arc::new(condition), action(handler)));
        self
    }
    /// Match a command in a new message. Register before on_message.
    pub fn on_command<F, Fut>(mut self, name: &str, handler: F) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        let name = name.strip_prefix('/').unwrap_or(name).to_ascii_lowercase();
        let routes = Arc::make_mut(&mut self.routes);
        routes
            .commands
            .entry(name)
            .or_insert_with(|| (routes.rules.len(), action(handler)));
        self
    }
    pub fn on_message<F, Fut>(self, handler: F) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        self.on_if(|ctx| ctx.update.message.is_some(), handler)
    }
    pub fn on_callback<F, Fut>(self, handler: F) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        self.on_if(|ctx| ctx.update.callback_query.is_some(), handler)
    }
    pub fn on_callback_data<F, Fut>(mut self, data: impl Into<String>, handler: F) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        let routes = Arc::make_mut(&mut self.routes);
        routes
            .callbacks
            .entry(data.into())
            .or_insert_with(|| (routes.rules.len(), action(handler)));
        self
    }
    pub fn on_callback_prefix<F, Fut>(self, prefix: impl Into<String>, handler: F) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        let prefix = prefix.into();
        self.on_if(
            move |ctx| ctx.callback_data().is_some_and(|d| d.starts_with(&prefix)),
            handler,
        )
    }
    /// Match buttons created with `CallbackData::pack`. Undecodable data falls through
    /// to later routes, where `on_callback` can report an outdated button.
    pub fn on_callback_typed<T, F, Fut>(self, handler: F) -> Self
    where
        T: CallbackData,
        F: Fn(Context, T) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        let decode = |ctx: &Context| ctx.callback_data().and_then(T::unpack);
        let handler = Arc::new(handler);
        self.on_if(
            move |ctx| decode(ctx).is_some(),
            move |ctx| {
                let data = decode(&ctx);
                let handler = handler.clone();
                async move {
                    match data {
                        Some(data) => handler(ctx, data).await,
                        None => Ok(()),
                    }
                }
            },
        )
    }
    /// Skip updates that were already handled, for example after a webhook timeout or a
    /// crash before the offset was saved. An update is recorded once its handler or
    /// `on_error` returns Ok. A repeated delivery to this process waits for the first one.
    ///
    /// A crash between a side effect and the record still causes a replay, so payments
    /// need their own idempotency key. If the check fails, the error goes to `on_error`.
    /// If recording fails, the update is acknowledged and may be handled again.
    pub fn deduplicate(mut self, store: Arc<dyn DedupStore>) -> Self {
        self.dedup = Some(store);
        self
    }
    /// Keep conversation state per chat and user. The state is loaded once per update,
    /// before filters. Storage errors are passed to `on_error`.
    pub fn dialogs(mut self, store: Arc<dyn DialogStore>) -> Self {
        self.dialogs = Some(store);
        self
    }
    /// Match events of a user whose conversation state satisfies the condition. Routes are
    /// checked in registration order, so register commands such as /cancel first.
    /// A state of another type does not match.
    pub fn on_state<S, F, Fut>(
        self,
        condition: impl Fn(&S) -> bool + Send + Sync + 'static,
        handler: F,
    ) -> Self
    where
        S: serde::de::DeserializeOwned + Send + 'static,
        F: Fn(Context, S) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        let handler = Arc::new(handler);
        self.on_if(
            move |ctx| matches!(ctx.state::<S>(), Ok(Some(state)) if condition(&state)),
            move |ctx| {
                let state = ctx.state::<S>();
                let handler = handler.clone();
                async move {
                    match state? {
                        Some(state) => handler(ctx, state).await,
                        None => Ok(()),
                    }
                }
            },
        )
    }
    /// Add a group of routes with its own filters, middleware and error handler.
    /// If the condition, the filters or all routes reject an update, matching continues
    /// after the group. Settings of the inner router outside its routes are ignored.
    pub fn nest(
        self,
        condition: impl Fn(&Context) -> bool + Send + Sync + 'static,
        build: impl FnOnce(Router) -> Router,
    ) -> Self {
        let inner = build(Router::new(self.bot.clone())).routes;
        let routes = inner.clone();
        self.on_if(
            move |ctx| {
                condition(ctx)
                    && inner.filters.iter().all(|allow| allow(ctx))
                    && inner.resolve(ctx).is_some()
            },
            move |ctx| Routes::run(routes.clone(), ctx),
        )
    }
    /// Answer with `Context::answer_inline`.
    pub fn on_inline_query<F, Fut>(self, handler: F) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        self.on_if(|ctx| ctx.update.inline_query.is_some(), handler)
    }
    /// Requires inline feedback to be enabled in BotFather.
    pub fn on_chosen_inline_result<F, Fut>(self, handler: F) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        self.on_if(|ctx| ctx.update.chosen_inline_result.is_some(), handler)
    }
    /// Sent for invoices with a flexible price.
    pub fn on_shipping_query<F, Fut>(self, handler: F) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        self.on_if(|ctx| ctx.update.shipping_query.is_some(), handler)
    }
    /// Answer with `Context::answer_pre_checkout` within 10 seconds.
    pub fn on_pre_checkout_query<F, Fut>(self, handler: F) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        self.on_if(|ctx| ctx.update.pre_checkout_query.is_some(), handler)
    }
    /// Register before `on_message`. Deliver goods here, not on pre-checkout.
    pub fn on_successful_payment<F, Fut>(self, handler: F) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        self.on_if(
            |ctx| {
                ctx.update
                    .message
                    .as_ref()
                    .is_some_and(|m| m.successful_payment.is_some())
            },
            handler,
        )
    }
    pub fn on_chat_join_request<F, Fut>(self, handler: F) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        self.on_if(|ctx| ctx.update.chat_join_request.is_some(), handler)
    }
    pub fn fallback<F, Fut>(mut self, handler: F) -> Self
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        Arc::make_mut(&mut self.routes).fallback = Some(action(handler));
        self
    }
    /// Handle a middleware or route error once, with the update ID.
    /// Return Ok(()) to acknowledge the update or Err to propagate the failure.
    /// By default errors propagate. A later registration replaces the previous one.
    pub fn on_error<F, Fut>(mut self, handler: F) -> Self
    where
        F: Fn(i64, Error) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        Arc::make_mut(&mut self.routes).on_error =
            Some(Arc::new(move |id, err| Box::pin(handler(id, err))));
        self
    }

    /// Handle updates that do not match this version's typed model. They skip filters,
    /// middleware and routes. Return Ok(()) to acknowledge or Err to propagate.
    /// By default they are skipped, so one malformed event cannot block the queue.
    #[cfg(any(feature = "polling", feature = "webhook"))]
    pub fn on_decode_error<F, Fut>(mut self, hook: F) -> Self
    where
        F: Fn(RawUpdate, Error) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        Arc::make_mut(&mut self.routes).undecodable = DecodeHook::new(hook);
        self
    }

    #[cfg(any(feature = "polling", feature = "webhook"))]
    pub(crate) async fn accept(&self, incoming: Incoming) -> Result<(), Error> {
        match incoming {
            Incoming::Typed(update) => self.dispatch(update).await,
            Incoming::Raw(raw, err) => self.routes.undecodable.handle(raw, err).await,
        }
    }

    async fn dialog(&self, update: &Update) -> Result<Option<context::Dialog>, Error> {
        let (Some(store), Some(chat_id), Some(user)) = (
            &self.dialogs,
            context::chat_id(update),
            context::user(update),
        ) else {
            return Ok(None);
        };
        let key = DialogKey {
            bot_id: self.bot.id,
            chat_id,
            user_id: user.id,
        };
        Ok(Some(context::Dialog {
            state: store.load(key).await?.into(),
            store: store.clone(),
            key,
        }))
    }

    /// Run one update, serialized in lock arrival order by chat, or by user
    /// if there is no chat. Unmatched updates are acknowledged by default.
    pub async fn dispatch(&self, update: Update) -> Result<(), Error> {
        let ticket = self.lanes.reserve(order::key(&update));
        let _guard = ticket.lock.lock().await;
        let _permit = self
            .slots
            .acquire()
            .await
            .expect("private semaphore never closes");
        #[cfg(feature = "multibot")]
        let _shared = match &self.fleet_slots {
            Some(slots) => Some(
                slots
                    .acquire()
                    .await
                    .expect("private semaphore never closes"),
            ),
            None => None,
        };
        let id = update.update_id;
        if let Some(store) = &self.dedup {
            match store.contains(self.bot.id, id).await {
                Ok(false) => {}
                Ok(true) => {
                    event!(
                        debug,
                        bot_id = self.bot.id,
                        update_id = id,
                        "duplicate skipped"
                    );
                    return Ok(());
                }
                Err(error) => return self.routes.failed(id, error.into()).await,
            }
        }
        let dialog = match self.dialog(&update).await {
            Ok(dialog) => dialog,
            Err(error) => return self.routes.failed(id, error).await,
        };
        let ctx = Context {
            bot: self.bot.clone(),
            update,
            username: self.routes.username.clone(),
            dialog,
        };
        if !self.routes.filters.iter().all(|allow| allow(&ctx)) {
            return Ok(());
        }
        #[cfg(feature = "tracing")]
        let started = std::time::Instant::now();
        let result = Routes::run(self.routes.clone(), ctx).await;
        event!(
            debug,
            bot_id = self.bot.id,
            update_id = id,
            ok = result.is_ok(),
            elapsed = ?started.elapsed(),
            "update handled"
        );
        if result.is_ok()
            && let Some(store) = &self.dedup
            && let Err(_error) = store.insert(self.bot.id, id).await
        {
            event!(warn, bot_id = self.bot.id, update_id = id, error = %_error, "deduplication record failed");
        }
        result
    }

    /// Mount the router behind the standard webhook secret and request limits.
    #[cfg(feature = "webhook")]
    pub fn webhook(self, webhook: crate::webhook::Webhook) -> axum::Router {
        webhook.incoming_router(move |update| {
            let router = self.clone();
            async move { router.accept(update).await }
        })
    }
}
