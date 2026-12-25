//! Optional typed update routing. Filters apply globally. Middleware wraps the
//! first matching route, in registration order, and may short-circuit delivery.
mod context;
mod order;
#[cfg(feature = "polling")]
mod polling;

use crate::{Bot, Error, types::Update};
#[cfg(any(feature = "polling", feature = "webhook"))]
use crate::{
    RawUpdate,
    incoming::{DecodeHook, Incoming},
};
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
        let ctx = Context {
            bot: self.bot.clone(),
            update,
            username: self.routes.username.clone(),
        };
        if !self.routes.filters.iter().all(|allow| allow(&ctx)) {
            return Ok(());
        }
        let id = ctx.update.update_id;
        #[cfg(feature = "tracing")]
        let started = std::time::Instant::now();
        let result = Next {
            routes: self.routes.clone(),
            index: 0,
        }
        .run(ctx)
        .await;
        event!(
            debug,
            bot_id = self.bot.id,
            update_id = id,
            ok = result.is_ok(),
            elapsed = ?started.elapsed(),
            "update handled"
        );
        match (result, &self.routes.on_error) {
            (Err(error), Some(handler)) => handler(id, error).await,
            (result, _) => result,
        }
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
