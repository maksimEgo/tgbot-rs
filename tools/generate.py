"""Generate Rust from the checked-in Bot API snapshot."""
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
api = json.loads((ROOT / 'schema/api.json').read_text())
docs = json.loads((ROOT / 'schema/docs.json').read_text())
types = api['types']
primitives = {'Integer': 'i64', 'Float': 'f64', 'Boolean': 'bool', 'True': 'bool',
              'Integer or String': 'ChatId', 'String': 'String', 'InputFile or String': 'InputFile'}
# Credentials that must never reach logs through Debug.
SECRETS = {'secret_token', 'provider_token', 'secret'}
# The HTTP reference describes results in prose. Keep the mapping under review.
returns = {
    'Vec<Update>': 'getUpdates', 'WebhookInfo': 'getWebhookInfo', 'BotFullInfo': 'getMe',
    'Message': ('sendMessage forwardMessage sendPhoto sendLivePhoto sendAudio sendDocument '
                'sendVideo sendAnimation sendVoice sendVideoNote sendWidget sendSharedWidget '
                'sendPaidMedia sendLocation sendVenue sendContact sendPoll sendChecklist sendDice '
                'editMessageChecklist sendSticker sendRichMessage sendInvoice sendGame'),
    'Vec<Message>': 'sendMediaGroup getUserPersonalChatMessages',
    'Vec<MessageId>': 'forwardMessages copyMessages', 'MessageId': 'copyMessage',
    'UserProfilePhotos': 'getUserProfilePhotos', 'UserProfileAudios': 'getUserProfileAudios',
    'File': 'getFile uploadStickerFile',
    'String': 'exportChatInviteLink getManagedBotToken replaceManagedBotToken createInvoiceLink',
    'ChatInviteLink': ('createChatInviteLink editChatInviteLink createChatSubscriptionInviteLink '
                       'editChatSubscriptionInviteLink revokeChatInviteLink'),
    'ChatFullInfo': 'getChat', 'Vec<ChatMember>': 'getChatAdministrators',
    'i64': 'getChatMemberCount', 'ChatMember': 'getChatMember',
    'ChatShareThemeBackdrops': 'getChatShareThemeBackdrops',
    'Vec<Sticker>': 'getForumTopicIconStickers getCustomEmojiStickers',
    'ForumTopic': 'createForumTopic', 'SentGuestMessage': 'answerGuestQuery',
    'UserChatBoosts': 'getUserChatBoosts', 'BusinessConnection': 'getBusinessConnection',
    'BotAccessSettings': 'getManagedBotAccessSettings', 'Vec<BotCommand>': 'getMyCommands',
    'BotName': 'getMyName', 'BotDescription': 'getMyDescription',
    'BotShortDescription': 'getMyShortDescription', 'MenuButton': 'getChatMenuButton',
    'ChatAdministratorRights': 'getMyDefaultAdministratorRights', 'Gifts': 'getAvailableGifts',
    'StarAmount': 'getMyStarBalance getBusinessAccountStarBalance',
    'OwnedGifts': 'getBusinessAccountGifts getUserGifts getChatGifts',
    'UniqueGift': 'getUniqueGift', 'Story': 'postStory repostStory editStory',
    'SentWebAppMessage': 'answerWebAppQuery', 'PreparedInlineMessage': 'savePreparedInlineMessage',
    'PreparedKeyboardButton': 'savePreparedKeyboardButton',
    'MessageOrTrue': ('editMessageText editMessageCaption editMessageMedia editMessageLiveLocation '
                      'stopMessageLiveLocation editMessageReplyMarkup setGameScore'),
    'Poll': 'stopPoll', 'StickerSet': 'getStickerSet', 'StarTransactions': 'getStarTransactions',
    'Vec<GameHighScore>': 'getGameHighScores',
}
outputs = {name: ty for ty, names in returns.items() for name in names.split()}
assert outputs.keys() <= api['methods'].keys()
for method, spec in api['methods'].items():
    if method not in outputs and not spec.get('returns_true'):
        raise ValueError(f'Review return type of {method}')


def doc(text):
    """One rustdoc line. Escape prose and make bare links explicit."""
    def escape(match):
        url, special = match.groups()
        if url:
            return f'`{url}`' if '<' in url else f'<{url}>'
        return '\\' + special
    # Underscores inside words are literal in CommonMark.
    pattern = r'(https?://[^\s,)»”]*[^\s,)»”.:;])|([\\\[\]<>*`#|~]|\b_|_\b)'
    return '/// ' + re.sub(pattern, escape, text)


def rust_type(t):
    if t.endswith('?'):
        return f'Option<{rust_type(t[:-1])}>'
    if t.startswith('Array of '):
        return f'Vec<{rust_type(t[9:])}>'
    if t in primitives:
        return primitives[t]
    if t.startswith('InlineKeyboardMarkup or '):
        return 'ReplyMarkup'
    if t.startswith('InputMediaAudio,'):
        return 'AlbumMedia'
    if t.startswith('InputMediaAnimation or '):
        return 'RichMedia'
    if t not in types:
        raise ValueError(t)
    if t in ('Message', 'ChatFullInfo', 'CallbackQuery', 'GiveawayCompleted', 'Game'):
        return f'Box<{t}>'
    return t


def union(name, variants):
    if name == 'MaybeInaccessibleMessage':
        yield 'pub use crate::MaybeInaccessibleMessage;'
        return
    if name == 'RichText':
        yield '''#[derive(Debug,Clone,serde::Serialize,serde::Deserialize)]
            #[serde(untagged)]
            pub enum RichText {Plain(String), Array(Vec<RichText>), Formatted(RichTextFormat)}'''
        name = 'RichTextFormat'
    tagged = name not in ('InlineQueryResult','InputMessageContent','ReplyMarkup')
    if not tagged:
        # Venue is a strict superset of location.
        variants = sorted(variants, key=lambda v: 'Location' in v)
        yield '#[derive(Debug,Clone,serde::Serialize,serde::Deserialize)] #[serde(untagged)]'
    else:
        key = types[variants[0]]['tag'][0]
        yield f'#[derive(Debug,Clone,serde::Deserialize)] #[serde(tag="{key}")]'
    yield f'pub enum {name} {{'
    for v in variants:
        if 'tag' in types[v] and name != 'InlineQueryResult':
            yield '#[serde(rename="' + types[v]['tag'][1] + '")]'
        yield f'{v}(Box<{v}>),'
    if tagged:
        yield '/// Unrecognized tag. The original payload is unavailable for serialization.'
        yield '#[serde(other)] Unknown,'
    yield '}'
    for v in variants:
        yield f'impl From<{v}> for {name} {{fn from(value:{v})->Self{{Self::{v}(Box::new(value))}}}}'
    if tagged:
        yield f'impl serde::Serialize for {name} {{'
        yield 'fn serialize<S:serde::Serializer>(&self,s:S)->Result<S::Ok,S::Error>{ match self {'
        for v in variants:
            yield f'Self::{v}(obj)=>obj.serialize(s),'
        yield 'Self::Unknown => Err(serde::ser::Error::custom("cannot serialize unknown {0} variant")),'.format(name)
        yield '}}}'


def model(name, spec, method, notes):
    if 'variants' in spec:
        yield from union(name, spec['variants'])
        return
    if name == 'InputFile':
        yield 'pub use crate::InputFile;'
        return
    fields = spec.get('fields', {}).copy()
    inline = 'tag' in spec and name.startswith('InlineQueryResult')
    if 'tag' in spec:
        key, tag = spec['tag']
        fields.pop(key)
        if inline:
            yield '#[derive(Debug,Clone,Default,serde::Serialize,serde::Deserialize)]'
            yield f'pub enum {name}Tag {{ #[default] #[serde(rename="{tag}")] Kind }}'
    derives = ['Clone', 'serde::Serialize']
    redacted = SECRETS & fields.keys()
    if not redacted:
        derives.insert(0, 'Debug')
    if not method:
        derives.append('serde::Deserialize')
    if all(t.endswith('?') for t in fields.values()):
        derives.append('Default')
    yield '#[derive(' + ','.join(derives) + ')]'
    if 'tag' in spec and not inline:
        yield f'#[serde(tag="{key}",rename="{tag}")]'
    yield f'pub struct {name} {{'
    if inline:
        yield f'#[serde(rename="type")] pub kind: {name}Tag,'
    for field, ty in fields.items():
        if ty.endswith('?'):
            yield '#[serde(skip_serializing_if = "Option::is_none")]'
        if field in ('type', 'ref', 'match', 'move', 'box', 'self', 'loop', 'async'):
            field = 'r#' + field
        if field.removeprefix('r#') in notes:
            yield doc(notes[field.removeprefix('r#')])
        rust = rust_type(ty)
        # Most Telegram events populate exactly one branch. Keep uncommon payloads
        # off the stack and leave the frequently used message sender inline.
        target = ty.removesuffix('?')
        if (name in ('Update', 'Message') and ty.endswith('?') and target in types
                and types[target].get('fields') and not rust.startswith('Option<Box<')
                and field != 'from'):
            rust = f'Option<Box<{target}>>'
        yield f'pub {field}: {rust},'
    yield '}'
    if redacted:
        yield f"impl std::fmt::Debug for {name} {{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{{"
        yield f'f.debug_struct("{name}")'
        for field in fields:
            if field in redacted:
                yield f'.field("{field}",&"[redacted]")'
            else:
                ident = 'r#type' if field == 'type' else field
                yield f'.field("{field}",&self.{ident})'
        yield '.finish()}}'


def builder(name, spec):
    fields = spec.get('fields', {}).copy()
    if 'tag' in spec:
        fields.pop(spec['tag'][0])
    fields = {('r#type' if k == 'type' else k):v for k,v in fields.items()}
    if not fields:
        return
    required = {k: rust_type(v) for k,v in fields.items() if not v.endswith('?')}
    yield f'impl {name} {{'
    if required:
        args = ','.join(f'{k}: {v}' for k,v in required.items())
        init = ','.join(k if k in required else k + ': None' for k in fields)
        if 'tag' in spec and name.startswith('InlineQueryResult'):
            init += ',kind:Default::default()'
        if len(required) > 7:
            yield '#[allow(clippy::too_many_arguments)]'
        yield 'pub fn new(' + args + ') -> Self {Self {' + init + '}}'
    for field, ty in fields.items():
        if ty.endswith('?'):
            ty = rust_type(ty[:-1])
            yield f'#[must_use] pub fn {field}(mut self, value: impl Into<{ty}>) -> Self {{ self.{field}=Some(value.into()); self }}'
    yield '}'


def validation(name, spec):
    """Only enforce cross-field rules stated in the Bot API reference."""
    fields = spec.get('fields', {})
    rules = []
    if 'ephemeral_message_parameters' in fields and fields.get('chat_id','').endswith('?'):
        rules.append(('self.chat_id.is_none() && self.ephemeral_message_parameters.as_ref().and_then(|e|e.callback_query_id.as_ref()).is_none()', 'chat_id or ephemeral callback_query_id required'))
    if {'chat_id','message_id','inline_message_id'} <= fields.keys():
        rules.append(('self.inline_message_id.is_none() && (self.chat_id.is_none() || self.message_id.is_none())', 'chat_id and message_id or inline_message_id required'))
    if name == 'sendGift':
        rules.append(('self.user_id.is_none() && self.chat_id.is_none()', 'gift recipient required'))
    if name in ('createChatInviteLink','editChatInviteLink'):
        rules.append(('self.member_limit.is_some() && self.creates_join_request == Some(true)', 'member_limit conflicts with creates_join_request'))
        rules.append(('self.member_limit.is_some_and(|n| !(1..=99999).contains(&n))','member_limit must be 1..=99999'))
    if name == 'sendMediaGroup':
        rules.append(('!(2..=10).contains(&self.media.len())', 'album requires 2 to 10 items'))
    if name == 'getUpdates':
        rules.append(('self.limit.is_some_and(|n|!(1..=100).contains(&n)) || self.timeout.is_some_and(|n|n<0)', 'invalid getUpdates limit or timeout'))
    if name == 'setWebhook':
        rules.append(('self.secret_token.as_deref().is_some_and(|s|!crate::valid_secret(s))','webhook secret'))
    if rules:
        yield 'fn validate(&self)->Result<(),crate::Error>{'
        for predicate, reason in rules:
            yield f'if {predicate} {{return Err(crate::Error::Invalid("{reason}"));}}'
        yield 'Ok(())}'


def target_chat(name, spec):
    """Methods that count towards Telegram's per-chat message rate."""
    ty = spec.get('fields', {}).get('chat_id')
    if (ty and name != 'sendChatAction'
            and name.startswith(('send', 'forward', 'copyMessage', 'editMessage'))):
        value = {'Integer': 'Some(self.chat_id.into())', 'Integer?': 'self.chat_id.map(Into::into)',
                 'Integer or String': 'Some(self.chat_id.clone())',
                 'Integer or String?': 'self.chat_id.clone()'}[ty]
        yield f'fn target_chat(&self)->Option<ChatId>{{{value}}}'


def generate():
    yield '// Generated by tools/generate.py. Do not edit.'
    events = [key for key in types['Update']['fields'] if key != 'update_id']
    def variant(key):
        return ''.join(word.capitalize() for word in key.split('_'))
    yield '/// One borrowed Telegram event. Unknown names retain their original payload.'
    yield "#[derive(Debug)] #[non_exhaustive] pub enum UpdateKind<'a> { Empty,"
    for key in events:
        yield f"{variant(key)}(&'a serde_json::value::RawValue),"
    yield "Unknown(std::borrow::Cow<'a,str>, &'a serde_json::value::RawValue) }"
    yield "impl<'a> UpdateKind<'a>{"
    yield "pub(crate) fn event(key:std::borrow::Cow<'a,str>, raw:&'a serde_json::value::RawValue)->Self{match key.as_ref(){"
    for key in events:
        yield f'"{key}" => Self::{variant(key)}(raw),'
    yield '_=>Self::Unknown(key,raw)}}'
    yield "pub fn payload(&self)->Option<&'a serde_json::value::RawValue>{match self{"
    for key in events:
        yield f'Self::{variant(key)}(raw)=>Some(*raw),'
    yield 'Self::Unknown(_,raw)=>Some(*raw), Self::Empty=>None}}}'
    yield '/// Borrowed event payloads for routing before full deserialization.'
    yield '#[derive(serde::Deserialize)]'
    yield "pub struct UpdateView<'a> {pub update_id: i64,"
    for name in api['types']['Update']['fields']:
        if name != 'update_id':
            yield f"#[serde(borrow)] pub {name}: Option<&'a serde_json::value::RawValue>,"
    yield '}'
    yield f'pub const API_VERSION: &str = "{api["version"]}";'
    for group in ['types', 'methods']:
        method = group == 'methods'
        yield f'pub mod {group} {{'
        yield 'use crate::ChatId;'
        if method:
            yield 'use super::types::*; use crate::{Request, MessageOrTrue};'
        if not method:
            yield from union('ReplyMarkup',['InlineKeyboardMarkup','ReplyKeyboardMarkup','ReplyKeyboardRemove','ForceReply'])
            yield from union('AlbumMedia',['InputMediaAudio','InputMediaDocument','InputMediaLivePhoto','InputMediaPhoto','InputMediaVideo'])
            yield from union('RichMedia',['InputMediaAnimation','InputMediaAudio','InputMediaDocument','InputMediaPhoto','InputMediaVideo','InputMediaVoiceNote'])
        for name, spec in api[group].items():
            ident = name[0].upper() + name[1:]
            notes = docs[group].get(name, {})
            if notes.get(''):
                yield doc(notes[''])
                yield '///'
            yield f'/// <https://core.telegram.org/bots/api#{name.lower()}>'
            yield from model(ident, spec, method, notes)
            if method or (not spec.get('variants') and ident.startswith(
                    ('Input', 'Inline', 'Reply', 'Keyboard', 'LabeledPrice', 'BotCommand',
                     'ChatPermissions', 'MenuButton', 'LinkPreviewOptions', 'ShippingOption',
                     'MessageEntity', 'ReactionType', 'WebAppInfo', 'MaskPosition', 'ForceReply'))):
                if ident != 'InputFile':
                    yield from builder(ident, spec)
            if method:
                yield f'impl Request for {ident} {{'
                yield from validation(name, spec)
                yield from target_chat(name, spec)
                yield f'const NAME: &\'static str = "{name}";'
                yield f'type Output = {outputs.get(name, "bool")};'
                yield '}'
        yield '}'


code = '\n'.join(generate()) + '\n'
(ROOT / 'src/generated.rs').write_text(code)


def sample(ty):
    """Minimal wire fixture for the declared shape, without business constraints."""
    if ty.startswith('Array of '):
        return [sample(ty[9:])]
    if ty.startswith('Vec<'):
        return [sample(ty[4:-1])]
    if ty in ('Boolean','True','bool','MessageOrTrue'):
        return True
    if ty in ('Integer','Integer or String','i64'):
        return 7
    if ty == 'Float':
        return 1.5
    if ty in ('String','InputFile','InputFile or String','RichText'):
        return 'test'
    if ty.startswith('InputMediaAudio,') or ty.startswith('InputMediaAnimation or '):
        return sample('InputMediaPhoto')
    if ty.startswith('InlineKeyboardMarkup or'):
        return sample('InlineKeyboardMarkup')
    spec = types[ty]
    if 'variants' in spec:
        return sample(spec['variants'][0])
    data = {k:sample(v) for k,v in spec.get('fields',{}).items() if not v.endswith('?')}
    if 'tag' in spec:
        key, tag = spec['tag']
        data[key] = tag
    return data


def contracts():
    yield '// Generated by tools/generate.py. Structural tests, no external calls.'
    yield 'use tgbot_rs::{methods::*, Request};'
    yield '''fn check<R:Request>(r:R, method:&str, body:&str, result:&str){
        assert_eq!(R::NAME,method);
        assert_eq!(serde_json::to_value(r).unwrap(), serde_json::from_str::<serde_json::Value>(body).unwrap());
        let _:R::Output=serde_json::from_str(result).unwrap();
    }'''
    for name, spec in api['methods'].items():
        ident = name[0].upper()+name[1:]
        data = {k: sample(v) for k,v in spec.get('fields',{}).items() if not v.endswith('?')}
        args = ','.join('serde_json::from_str(r#"' + json.dumps(v) + '"#).unwrap()' for v in data.values())
        ctor = f'{ident}::new({args})' if data else f'{ident}::default()'
        result = json.dumps(sample(outputs.get(name,'bool')))
        yield f'#[test] fn {name.lower()}() {{check({ctor},"{name}",r#"{json.dumps(data)}"#,r#"{result}"#);}}'


(ROOT / 'tests/contracts.rs').write_text('\n'.join(contracts())+'\n')


def model_tests():
    yield '// Generated structural tests for each type and union branch.'
    yield 'use tgbot_rs::types::*;'
    yield '''fn check<T:serde::de::DeserializeOwned + serde::Serialize>(json:&str){
        let value:T=serde_json::from_str(json).unwrap();
        assert_eq!(serde_json::to_value(value).unwrap(),serde_json::from_str::<serde_json::Value>(json).unwrap());
    }'''
    for name, spec in types.items():
        yield f'#[test] fn {name.lower()}() {{'
        for branch in spec.get('variants', [name]):
            data = sample(branch)
            if branch == 'InaccessibleMessage':
                data['date'] = 0
            yield f'check::<{name}>(r#"{json.dumps(data)}"#);'
        yield '}'


(ROOT / 'tests/types.rs').write_text('\n'.join(model_tests())+'\n')
