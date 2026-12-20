// Generated structural tests for each type and union branch.
use tgbot_rs::types::*;
fn check<T: serde::de::DeserializeOwned + serde::Serialize>(json: &str) {
    let value: T = serde_json::from_str(json).unwrap();
    assert_eq!(
        serde_json::to_value(value).unwrap(),
        serde_json::from_str::<serde_json::Value>(json).unwrap()
    );
}
#[test]
fn update() {
    check::<Update>(r#"{"update_id": 7}"#);
}
#[test]
fn webhookinfo() {
    check::<WebhookInfo>(
        r#"{"url": "test", "has_custom_certificate": true, "pending_update_count": 7}"#,
    );
}
#[test]
fn botfullinfo() {
    check::<BotFullInfo>(
        r#"{"id": 7, "is_bot": true, "first_name": "test", "can_join_groups": true, "can_read_all_group_messages": true, "supports_guest_queries": true, "supports_inline_queries": true, "needs_inline_query_location": true, "can_connect_to_business": true, "has_main_web_app": true, "has_topics_enabled": true, "allows_users_to_create_topics": true, "has_topic_sidebar": true, "can_manage_bots": true, "supports_join_request_queries": true}"#,
    );
}
#[test]
fn user() {
    check::<User>(r#"{"id": 7, "is_bot": true, "first_name": "test"}"#);
}
#[test]
fn chat() {
    check::<Chat>(r#"{"id": 7, "type": "test"}"#);
}
#[test]
fn chatfullinfo() {
    check::<ChatFullInfo>(
        r#"{"id": 7, "type": "test", "accent_color_id": 7, "max_reaction_count": 7, "accepted_gift_types": {"unlimited_gifts": true, "limited_gifts": true, "unique_gifts": true, "premium_subscription": true, "gifts_from_channels": true}}"#,
    );
}
#[test]
fn message() {
    check::<Message>(r#"{"message_id": 7, "date": 7, "chat": {"id": 7, "type": "test"}}"#);
}
#[test]
fn messageid() {
    check::<MessageId>(r#"{"message_id": 7}"#);
}
#[test]
fn inaccessiblemessage() {
    check::<InaccessibleMessage>(
        r#"{"chat": {"id": 7, "type": "test"}, "message_id": 7, "date": 0}"#,
    );
}
#[test]
fn maybeinaccessiblemessage() {
    check::<MaybeInaccessibleMessage>(
        r#"{"message_id": 7, "date": 7, "chat": {"id": 7, "type": "test"}}"#,
    );
    check::<MaybeInaccessibleMessage>(
        r#"{"chat": {"id": 7, "type": "test"}, "message_id": 7, "date": 0}"#,
    );
}
#[test]
fn messageentity() {
    check::<MessageEntity>(r#"{"type": "test", "offset": 7, "length": 7}"#);
}
#[test]
fn textquote() {
    check::<TextQuote>(r#"{"text": "test", "position": 7}"#);
}
#[test]
fn externalreplyinfo() {
    check::<ExternalReplyInfo>(
        r#"{"origin": {"type": "user", "date": 7, "sender_user": {"id": 7, "is_bot": true, "first_name": "test"}}}"#,
    );
}
#[test]
fn replyparameters() {
    check::<ReplyParameters>(r#"{}"#);
}
#[test]
fn ephemeralmessageparameters() {
    check::<EphemeralMessageParameters>(r#"{}"#);
}
#[test]
fn messageorigin() {
    check::<MessageOrigin>(
        r#"{"type": "user", "date": 7, "sender_user": {"id": 7, "is_bot": true, "first_name": "test"}}"#,
    );
    check::<MessageOrigin>(r#"{"type": "hidden_user", "date": 7, "sender_user_name": "test"}"#);
    check::<MessageOrigin>(
        r#"{"type": "chat", "date": 7, "sender_chat": {"id": 7, "type": "test"}}"#,
    );
    check::<MessageOrigin>(
        r#"{"type": "channel", "date": 7, "chat": {"id": 7, "type": "test"}, "message_id": 7}"#,
    );
}
#[test]
fn messageoriginuser() {
    check::<MessageOriginUser>(
        r#"{"type": "user", "date": 7, "sender_user": {"id": 7, "is_bot": true, "first_name": "test"}}"#,
    );
}
#[test]
fn messageoriginhiddenuser() {
    check::<MessageOriginHiddenUser>(
        r#"{"type": "hidden_user", "date": 7, "sender_user_name": "test"}"#,
    );
}
#[test]
fn messageoriginchat() {
    check::<MessageOriginChat>(
        r#"{"type": "chat", "date": 7, "sender_chat": {"id": 7, "type": "test"}}"#,
    );
}
#[test]
fn messageoriginchannel() {
    check::<MessageOriginChannel>(
        r#"{"type": "channel", "date": 7, "chat": {"id": 7, "type": "test"}, "message_id": 7}"#,
    );
}
#[test]
fn photosize() {
    check::<PhotoSize>(r#"{"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7}"#);
}
#[test]
fn animation() {
    check::<Animation>(
        r#"{"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7, "duration": 7}"#,
    );
}
#[test]
fn audio() {
    check::<Audio>(r#"{"file_id": "test", "file_unique_id": "test", "duration": 7}"#);
}
#[test]
fn document() {
    check::<Document>(r#"{"file_id": "test", "file_unique_id": "test"}"#);
}
#[test]
fn livephoto() {
    check::<LivePhoto>(
        r#"{"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7, "duration": 7}"#,
    );
}
#[test]
fn story() {
    check::<Story>(r#"{"chat": {"id": 7, "type": "test"}, "id": 7}"#);
}
#[test]
fn videoquality() {
    check::<VideoQuality>(
        r#"{"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7, "codec": "test"}"#,
    );
}
#[test]
fn video() {
    check::<Video>(
        r#"{"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7, "duration": 7}"#,
    );
}
#[test]
fn videonote() {
    check::<VideoNote>(
        r#"{"file_id": "test", "file_unique_id": "test", "length": 7, "duration": 7}"#,
    );
}
#[test]
fn voice() {
    check::<Voice>(r#"{"file_id": "test", "file_unique_id": "test", "duration": 7}"#);
}
#[test]
fn widget() {
    check::<Widget>(r#"{"html": "test"}"#);
}
#[test]
fn paidmediainfo() {
    check::<PaidMediaInfo>(
        r#"{"star_count": 7, "paid_media": [{"type": "live_photo", "live_photo": {"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7, "duration": 7}}]}"#,
    );
}
#[test]
fn paidmedia() {
    check::<PaidMedia>(
        r#"{"type": "live_photo", "live_photo": {"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7, "duration": 7}}"#,
    );
    check::<PaidMedia>(
        r#"{"type": "photo", "photo": [{"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7}]}"#,
    );
    check::<PaidMedia>(r#"{"type": "preview"}"#);
    check::<PaidMedia>(
        r#"{"type": "video", "video": {"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7, "duration": 7}}"#,
    );
}
#[test]
fn paidmedialivephoto() {
    check::<PaidMediaLivePhoto>(
        r#"{"type": "live_photo", "live_photo": {"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7, "duration": 7}}"#,
    );
}
#[test]
fn paidmediaphoto() {
    check::<PaidMediaPhoto>(
        r#"{"type": "photo", "photo": [{"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7}]}"#,
    );
}
#[test]
fn paidmediapreview() {
    check::<PaidMediaPreview>(r#"{"type": "preview"}"#);
}
#[test]
fn paidmediavideo() {
    check::<PaidMediaVideo>(
        r#"{"type": "video", "video": {"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7, "duration": 7}}"#,
    );
}
#[test]
fn contact() {
    check::<Contact>(r#"{"phone_number": "test", "first_name": "test"}"#);
}
#[test]
fn dice() {
    check::<Dice>(r#"{"emoji": "test", "value": 7}"#);
}
#[test]
fn link() {
    check::<Link>(r#"{"url": "test"}"#);
}
#[test]
fn pollmedia() {
    check::<PollMedia>(r#"{}"#);
}
#[test]
fn inputpollmedia() {
    check::<InputPollMedia>(r#"{"type": "animation", "media": "test"}"#);
    check::<InputPollMedia>(r#"{"type": "audio", "media": "test"}"#);
    check::<InputPollMedia>(r#"{"type": "document", "media": "test"}"#);
    check::<InputPollMedia>(r#"{"type": "live_photo", "media": "test", "photo": "test"}"#);
    check::<InputPollMedia>(r#"{"type": "location", "latitude": 1.5, "longitude": 1.5}"#);
    check::<InputPollMedia>(r#"{"type": "photo", "media": "test"}"#);
    check::<InputPollMedia>(
        r#"{"type": "venue", "latitude": 1.5, "longitude": 1.5, "title": "test", "address": "test"}"#,
    );
    check::<InputPollMedia>(r#"{"type": "video", "media": "test"}"#);
}
#[test]
fn inputpolloptionmedia() {
    check::<InputPollOptionMedia>(r#"{"type": "animation", "media": "test"}"#);
    check::<InputPollOptionMedia>(r#"{"type": "link", "url": "test"}"#);
    check::<InputPollOptionMedia>(r#"{"type": "live_photo", "media": "test", "photo": "test"}"#);
    check::<InputPollOptionMedia>(r#"{"type": "location", "latitude": 1.5, "longitude": 1.5}"#);
    check::<InputPollOptionMedia>(r#"{"type": "photo", "media": "test"}"#);
    check::<InputPollOptionMedia>(r#"{"type": "sticker", "media": "test"}"#);
    check::<InputPollOptionMedia>(
        r#"{"type": "venue", "latitude": 1.5, "longitude": 1.5, "title": "test", "address": "test"}"#,
    );
    check::<InputPollOptionMedia>(r#"{"type": "video", "media": "test"}"#);
}
#[test]
fn polloption() {
    check::<PollOption>(r#"{"persistent_id": "test", "text": "test", "voter_count": 7}"#);
}
#[test]
fn inputpolloption() {
    check::<InputPollOption>(r#"{"text": "test"}"#);
}
#[test]
fn pollanswer() {
    check::<PollAnswer>(
        r#"{"poll_id": "test", "option_ids": [7], "option_persistent_ids": ["test"]}"#,
    );
}
#[test]
fn poll() {
    check::<Poll>(
        r#"{"id": "test", "question": "test", "options": [{"persistent_id": "test", "text": "test", "voter_count": 7}], "total_voter_count": 7, "is_closed": true, "is_anonymous": true, "type": "test", "allows_multiple_answers": true, "allows_revoting": true, "members_only": true}"#,
    );
}
#[test]
fn checklisttask() {
    check::<ChecklistTask>(r#"{"id": 7, "text": "test"}"#);
}
#[test]
fn checklist() {
    check::<Checklist>(r#"{"title": "test", "tasks": [{"id": 7, "text": "test"}]}"#);
}
#[test]
fn inputchecklisttask() {
    check::<InputChecklistTask>(r#"{"id": 7, "text": "test"}"#);
}
#[test]
fn inputchecklist() {
    check::<InputChecklist>(r#"{"title": "test", "tasks": [{"id": 7, "text": "test"}]}"#);
}
#[test]
fn location() {
    check::<Location>(r#"{"latitude": 1.5, "longitude": 1.5}"#);
}
#[test]
fn venue() {
    check::<Venue>(
        r#"{"location": {"latitude": 1.5, "longitude": 1.5}, "title": "test", "address": "test"}"#,
    );
}
#[test]
fn webappdata() {
    check::<WebAppData>(r#"{"data": "test", "button_text": "test"}"#);
}
#[test]
fn proximityalerttriggered() {
    check::<ProximityAlertTriggered>(
        r#"{"traveler": {"id": 7, "is_bot": true, "first_name": "test"}, "watcher": {"id": 7, "is_bot": true, "first_name": "test"}, "distance": 7}"#,
    );
}
#[test]
fn messageautodeletetimerchanged() {
    check::<MessageAutoDeleteTimerChanged>(r#"{"message_auto_delete_time": 7}"#);
}
#[test]
fn managedbotcreated() {
    check::<ManagedBotCreated>(r#"{"bot": {"id": 7, "is_bot": true, "first_name": "test"}}"#);
}
#[test]
fn managedbotupdated() {
    check::<ManagedBotUpdated>(
        r#"{"user": {"id": 7, "is_bot": true, "first_name": "test"}, "bot": {"id": 7, "is_bot": true, "first_name": "test"}}"#,
    );
}
#[test]
fn botsubscriptionupdated() {
    check::<BotSubscriptionUpdated>(
        r#"{"user": {"id": 7, "is_bot": true, "first_name": "test"}, "invoice_payload": "test", "state": "test"}"#,
    );
}
#[test]
fn messagegenerationstopped() {
    check::<MessageGenerationStopped>(r#"{"chat": {"id": 7, "type": "test"}, "draft_id": 7}"#);
}
#[test]
fn polloptionadded() {
    check::<PollOptionAdded>(r#"{"option_persistent_id": "test", "option_text": "test"}"#);
}
#[test]
fn polloptiondeleted() {
    check::<PollOptionDeleted>(r#"{"option_persistent_id": "test", "option_text": "test"}"#);
}
#[test]
fn chatboostadded() {
    check::<ChatBoostAdded>(r#"{"boost_count": 7}"#);
}
#[test]
fn backgroundfill() {
    check::<BackgroundFill>(r#"{"type": "solid", "color": 7}"#);
    check::<BackgroundFill>(
        r#"{"type": "gradient", "top_color": 7, "bottom_color": 7, "rotation_angle": 7}"#,
    );
    check::<BackgroundFill>(r#"{"type": "freeform_gradient", "colors": [7]}"#);
}
#[test]
fn backgroundfillsolid() {
    check::<BackgroundFillSolid>(r#"{"type": "solid", "color": 7}"#);
}
#[test]
fn backgroundfillgradient() {
    check::<BackgroundFillGradient>(
        r#"{"type": "gradient", "top_color": 7, "bottom_color": 7, "rotation_angle": 7}"#,
    );
}
#[test]
fn backgroundfillfreeformgradient() {
    check::<BackgroundFillFreeformGradient>(r#"{"type": "freeform_gradient", "colors": [7]}"#);
}
#[test]
fn backgroundtype() {
    check::<BackgroundType>(
        r#"{"type": "fill", "fill": {"type": "solid", "color": 7}, "dark_theme_dimming": 7}"#,
    );
    check::<BackgroundType>(
        r#"{"type": "wallpaper", "document": {"file_id": "test", "file_unique_id": "test"}, "dark_theme_dimming": 7}"#,
    );
    check::<BackgroundType>(
        r#"{"type": "pattern", "document": {"file_id": "test", "file_unique_id": "test"}, "fill": {"type": "solid", "color": 7}, "intensity": 7}"#,
    );
    check::<BackgroundType>(r#"{"type": "chat_theme", "theme_name": "test"}"#);
}
#[test]
fn backgroundtypefill() {
    check::<BackgroundTypeFill>(
        r#"{"type": "fill", "fill": {"type": "solid", "color": 7}, "dark_theme_dimming": 7}"#,
    );
}
#[test]
fn backgroundtypewallpaper() {
    check::<BackgroundTypeWallpaper>(
        r#"{"type": "wallpaper", "document": {"file_id": "test", "file_unique_id": "test"}, "dark_theme_dimming": 7}"#,
    );
}
#[test]
fn backgroundtypepattern() {
    check::<BackgroundTypePattern>(
        r#"{"type": "pattern", "document": {"file_id": "test", "file_unique_id": "test"}, "fill": {"type": "solid", "color": 7}, "intensity": 7}"#,
    );
}
#[test]
fn backgroundtypechattheme() {
    check::<BackgroundTypeChatTheme>(r#"{"type": "chat_theme", "theme_name": "test"}"#);
}
#[test]
fn chatbackground() {
    check::<ChatBackground>(
        r#"{"type": {"type": "fill", "fill": {"type": "solid", "color": 7}, "dark_theme_dimming": 7}}"#,
    );
}
#[test]
fn checklisttasksdone() {
    check::<ChecklistTasksDone>(r#"{}"#);
}
#[test]
fn checklisttasksadded() {
    check::<ChecklistTasksAdded>(r#"{"tasks": [{"id": 7, "text": "test"}]}"#);
}
#[test]
fn communitychatadded() {
    check::<CommunityChatAdded>(r#"{"community": {"id": 7, "name": "test"}}"#);
}
#[test]
fn communitychatjoined() {
    check::<CommunityChatJoined>(r#"{"community": {"id": 7, "name": "test"}}"#);
}
#[test]
fn communitychatremoved() {
    check::<CommunityChatRemoved>(r#"{}"#);
}
#[test]
fn forumtopiccreated() {
    check::<ForumTopicCreated>(r#"{"name": "test", "icon_color": 7}"#);
}
#[test]
fn forumtopicclosed() {
    check::<ForumTopicClosed>(r#"{}"#);
}
#[test]
fn forumtopicedited() {
    check::<ForumTopicEdited>(r#"{}"#);
}
#[test]
fn forumtopicreopened() {
    check::<ForumTopicReopened>(r#"{}"#);
}
#[test]
fn generalforumtopichidden() {
    check::<GeneralForumTopicHidden>(r#"{}"#);
}
#[test]
fn generalforumtopicunhidden() {
    check::<GeneralForumTopicUnhidden>(r#"{}"#);
}
#[test]
fn shareduser() {
    check::<SharedUser>(r#"{"user_id": 7}"#);
}
#[test]
fn usersshared() {
    check::<UsersShared>(r#"{"request_id": 7, "users": [{"user_id": 7}]}"#);
}
#[test]
fn chatshared() {
    check::<ChatShared>(r#"{"request_id": 7, "chat_id": 7}"#);
}
#[test]
fn writeaccessallowed() {
    check::<WriteAccessAllowed>(r#"{}"#);
}
#[test]
fn videochatscheduled() {
    check::<VideoChatScheduled>(r#"{"start_date": 7}"#);
}
#[test]
fn videochatstarted() {
    check::<VideoChatStarted>(r#"{}"#);
}
#[test]
fn videochatended() {
    check::<VideoChatEnded>(r#"{"duration": 7}"#);
}
#[test]
fn videochatparticipantsinvited() {
    check::<VideoChatParticipantsInvited>(
        r#"{"users": [{"id": 7, "is_bot": true, "first_name": "test"}]}"#,
    );
}
#[test]
fn paidmessagepricechanged() {
    check::<PaidMessagePriceChanged>(r#"{"paid_message_star_count": 7}"#);
}
#[test]
fn directmessagepricechanged() {
    check::<DirectMessagePriceChanged>(r#"{"are_direct_messages_enabled": true}"#);
}
#[test]
fn suggestedpostapproved() {
    check::<SuggestedPostApproved>(r#"{"send_date": 7}"#);
}
#[test]
fn suggestedpostapprovalfailed() {
    check::<SuggestedPostApprovalFailed>(r#"{"price": {"currency": "test", "amount": 7}}"#);
}
#[test]
fn suggestedpostdeclined() {
    check::<SuggestedPostDeclined>(r#"{}"#);
}
#[test]
fn suggestedpostpaid() {
    check::<SuggestedPostPaid>(r#"{"currency": "test"}"#);
}
#[test]
fn suggestedpostrefunded() {
    check::<SuggestedPostRefunded>(r#"{"reason": "test"}"#);
}
#[test]
fn paidmessageswaived() {
    check::<PaidMessagesWaived>(r#"{}"#);
}
#[test]
fn tonwallettransfer() {
    check::<TonWalletTransfer>(
        r#"{"transaction_id": "test", "peer_address": "test", "amount": "test"}"#,
    );
}
#[test]
fn giveawaycreated() {
    check::<GiveawayCreated>(r#"{}"#);
}
#[test]
fn giveaway() {
    check::<Giveaway>(
        r#"{"chats": [{"id": 7, "type": "test"}], "winners_selection_date": 7, "winner_count": 7}"#,
    );
}
#[test]
fn giveawaywinners() {
    check::<GiveawayWinners>(
        r#"{"chat": {"id": 7, "type": "test"}, "giveaway_message_id": 7, "winners_selection_date": 7, "winner_count": 7, "winners": [{"id": 7, "is_bot": true, "first_name": "test"}]}"#,
    );
}
#[test]
fn giveawaycompleted() {
    check::<GiveawayCompleted>(r#"{"winner_count": 7}"#);
}
#[test]
fn linkpreviewoptions() {
    check::<LinkPreviewOptions>(r#"{}"#);
}
#[test]
fn suggestedpostprice() {
    check::<SuggestedPostPrice>(r#"{"currency": "test", "amount": 7}"#);
}
#[test]
fn suggestedpostinfo() {
    check::<SuggestedPostInfo>(r#"{"state": "test"}"#);
}
#[test]
fn suggestedpostparameters() {
    check::<SuggestedPostParameters>(r#"{}"#);
}
#[test]
fn directmessagestopic() {
    check::<DirectMessagesTopic>(r#"{"topic_id": 7}"#);
}
#[test]
fn userprofilephotos() {
    check::<UserProfilePhotos>(
        r#"{"total_count": 7, "photos": [[{"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7}]]}"#,
    );
}
#[test]
fn userprofileaudios() {
    check::<UserProfileAudios>(
        r#"{"total_count": 7, "audios": [{"file_id": "test", "file_unique_id": "test", "duration": 7}]}"#,
    );
}
#[test]
fn file() {
    check::<File>(r#"{"file_id": "test", "file_unique_id": "test"}"#);
}
#[test]
fn webappinfo() {
    check::<WebAppInfo>(r#"{"url": "test"}"#);
}
#[test]
fn replykeyboardmarkup() {
    check::<ReplyKeyboardMarkup>(r#"{"keyboard": [[{"text": "test"}]]}"#);
}
#[test]
fn keyboardbutton() {
    check::<KeyboardButton>(r#"{"text": "test"}"#);
}
#[test]
fn keyboardbuttonrequestusers() {
    check::<KeyboardButtonRequestUsers>(r#"{"request_id": 7}"#);
}
#[test]
fn keyboardbuttonrequestchat() {
    check::<KeyboardButtonRequestChat>(r#"{"request_id": 7, "chat_is_channel": true}"#);
}
#[test]
fn keyboardbuttonrequestmanagedbot() {
    check::<KeyboardButtonRequestManagedBot>(r#"{"request_id": 7}"#);
}
#[test]
fn keyboardbuttonpolltype() {
    check::<KeyboardButtonPollType>(r#"{}"#);
}
#[test]
fn replykeyboardremove() {
    check::<ReplyKeyboardRemove>(r#"{"remove_keyboard": true}"#);
}
#[test]
fn inlinekeyboardmarkup() {
    check::<InlineKeyboardMarkup>(r#"{"inline_keyboard": [[{"text": "test"}]]}"#);
}
#[test]
fn inlinekeyboardbutton() {
    check::<InlineKeyboardButton>(r#"{"text": "test"}"#);
}
#[test]
fn loginurl() {
    check::<LoginUrl>(r#"{"url": "test"}"#);
}
#[test]
fn switchinlinequerychosenchat() {
    check::<SwitchInlineQueryChosenChat>(r#"{}"#);
}
#[test]
fn copytextbutton() {
    check::<CopyTextButton>(r#"{"text": "test"}"#);
}
#[test]
fn disabledbutton() {
    check::<DisabledButton>(r#"{}"#);
}
#[test]
fn callbackquery() {
    check::<CallbackQuery>(
        r#"{"id": "test", "from": {"id": 7, "is_bot": true, "first_name": "test"}, "chat_instance": "test"}"#,
    );
}
#[test]
fn widgetquerytype() {
    check::<WidgetQueryType>(r#"{"type": "data"}"#);
    check::<WidgetQueryType>(
        r#"{"type": "sign_data", "wallet": {"address": "test", "amount": "test"}, "sign_data": "test"}"#,
    );
    check::<WidgetQueryType>(
        r#"{"type": "sent_transaction", "wallet": {"address": "test", "amount": "test"}, "msg_hash": "test"}"#,
    );
}
#[test]
fn widgetquerytypedata() {
    check::<WidgetQueryTypeData>(r#"{"type": "data"}"#);
}
#[test]
fn widgetquerytypesigndata() {
    check::<WidgetQueryTypeSignData>(
        r#"{"type": "sign_data", "wallet": {"address": "test", "amount": "test"}, "sign_data": "test"}"#,
    );
}
#[test]
fn widgetquerytypesenttransaction() {
    check::<WidgetQueryTypeSentTransaction>(
        r#"{"type": "sent_transaction", "wallet": {"address": "test", "amount": "test"}, "msg_hash": "test"}"#,
    );
}
#[test]
fn widgetquerywallet() {
    check::<WidgetQueryWallet>(r#"{"address": "test", "amount": "test"}"#);
}
#[test]
fn widgetquery() {
    check::<WidgetQuery>(
        r#"{"id": "test", "from": {"id": 7, "is_bot": true, "first_name": "test"}, "chat_instance": "test", "type": {"type": "data"}, "data": "test"}"#,
    );
}
#[test]
fn sharedwidgetquery() {
    check::<SharedWidgetQuery>(
        r#"{"id": "test", "from": {"id": 7, "is_bot": true, "first_name": "test"}, "type": {"type": "data"}, "data": "test", "widget_id": "test"}"#,
    );
}
#[test]
fn forcereply() {
    check::<ForceReply>(r#"{"force_reply": true}"#);
}
#[test]
fn community() {
    check::<Community>(r#"{"id": 7, "name": "test"}"#);
}
#[test]
fn chatphoto() {
    check::<ChatPhoto>(
        r#"{"small_file_id": "test", "small_file_unique_id": "test", "big_file_id": "test", "big_file_unique_id": "test"}"#,
    );
}
#[test]
fn chatinvitelink() {
    check::<ChatInviteLink>(
        r#"{"invite_link": "test", "creator": {"id": 7, "is_bot": true, "first_name": "test"}, "creates_join_request": true, "is_primary": true, "is_revoked": true}"#,
    );
}
#[test]
fn chatadministratorrights() {
    check::<ChatAdministratorRights>(
        r#"{"is_anonymous": true, "can_manage_chat": true, "can_delete_messages": true, "can_manage_video_chats": true, "can_restrict_members": true, "can_promote_members": true, "can_change_info": true, "can_invite_users": true, "can_post_stories": true, "can_edit_stories": true, "can_delete_stories": true, "can_send_welcome_messages": true}"#,
    );
}
#[test]
fn chatmemberupdated() {
    check::<ChatMemberUpdated>(
        r#"{"chat": {"id": 7, "type": "test"}, "from": {"id": 7, "is_bot": true, "first_name": "test"}, "date": 7, "old_chat_member": {"status": "creator", "user": {"id": 7, "is_bot": true, "first_name": "test"}, "is_anonymous": true}, "new_chat_member": {"status": "creator", "user": {"id": 7, "is_bot": true, "first_name": "test"}, "is_anonymous": true}}"#,
    );
}
#[test]
fn chatmember() {
    check::<ChatMember>(
        r#"{"status": "creator", "user": {"id": 7, "is_bot": true, "first_name": "test"}, "is_anonymous": true}"#,
    );
    check::<ChatMember>(
        r#"{"status": "administrator", "user": {"id": 7, "is_bot": true, "first_name": "test"}, "can_be_edited": true, "is_anonymous": true, "can_manage_chat": true, "can_delete_messages": true, "can_manage_video_chats": true, "can_restrict_members": true, "can_promote_members": true, "can_change_info": true, "can_invite_users": true, "can_post_stories": true, "can_edit_stories": true, "can_delete_stories": true, "can_send_welcome_messages": true}"#,
    );
    check::<ChatMember>(
        r#"{"status": "member", "user": {"id": 7, "is_bot": true, "first_name": "test"}}"#,
    );
    check::<ChatMember>(
        r#"{"status": "restricted", "user": {"id": 7, "is_bot": true, "first_name": "test"}, "is_member": true, "can_send_messages": true, "can_send_audios": true, "can_send_documents": true, "can_send_photos": true, "can_send_videos": true, "can_send_video_notes": true, "can_send_voice_notes": true, "can_send_polls": true, "can_send_other_messages": true, "can_add_web_page_previews": true, "can_react_to_messages": true, "can_edit_tag": true, "can_change_info": true, "can_invite_users": true, "can_pin_messages": true, "can_manage_topics": true, "until_date": 7}"#,
    );
    check::<ChatMember>(
        r#"{"status": "left", "user": {"id": 7, "is_bot": true, "first_name": "test"}}"#,
    );
    check::<ChatMember>(
        r#"{"status": "kicked", "user": {"id": 7, "is_bot": true, "first_name": "test"}, "until_date": 7}"#,
    );
}
#[test]
fn chatmemberowner() {
    check::<ChatMemberOwner>(
        r#"{"status": "creator", "user": {"id": 7, "is_bot": true, "first_name": "test"}, "is_anonymous": true}"#,
    );
}
#[test]
fn chatmemberadministrator() {
    check::<ChatMemberAdministrator>(
        r#"{"status": "administrator", "user": {"id": 7, "is_bot": true, "first_name": "test"}, "can_be_edited": true, "is_anonymous": true, "can_manage_chat": true, "can_delete_messages": true, "can_manage_video_chats": true, "can_restrict_members": true, "can_promote_members": true, "can_change_info": true, "can_invite_users": true, "can_post_stories": true, "can_edit_stories": true, "can_delete_stories": true, "can_send_welcome_messages": true}"#,
    );
}
#[test]
fn chatmembermember() {
    check::<ChatMemberMember>(
        r#"{"status": "member", "user": {"id": 7, "is_bot": true, "first_name": "test"}}"#,
    );
}
#[test]
fn chatmemberrestricted() {
    check::<ChatMemberRestricted>(
        r#"{"status": "restricted", "user": {"id": 7, "is_bot": true, "first_name": "test"}, "is_member": true, "can_send_messages": true, "can_send_audios": true, "can_send_documents": true, "can_send_photos": true, "can_send_videos": true, "can_send_video_notes": true, "can_send_voice_notes": true, "can_send_polls": true, "can_send_other_messages": true, "can_add_web_page_previews": true, "can_react_to_messages": true, "can_edit_tag": true, "can_change_info": true, "can_invite_users": true, "can_pin_messages": true, "can_manage_topics": true, "until_date": 7}"#,
    );
}
#[test]
fn chatmemberleft() {
    check::<ChatMemberLeft>(
        r#"{"status": "left", "user": {"id": 7, "is_bot": true, "first_name": "test"}}"#,
    );
}
#[test]
fn chatmemberbanned() {
    check::<ChatMemberBanned>(
        r#"{"status": "kicked", "user": {"id": 7, "is_bot": true, "first_name": "test"}, "until_date": 7}"#,
    );
}
#[test]
fn chatjoinrequest() {
    check::<ChatJoinRequest>(
        r#"{"chat": {"id": 7, "type": "test"}, "from": {"id": 7, "is_bot": true, "first_name": "test"}, "user_chat_id": 7, "date": 7}"#,
    );
}
#[test]
fn chatpermissions() {
    check::<ChatPermissions>(r#"{}"#);
}
#[test]
fn birthdate() {
    check::<Birthdate>(r#"{"day": 7, "month": 7}"#);
}
#[test]
fn businessintro() {
    check::<BusinessIntro>(r#"{}"#);
}
#[test]
fn businesslocation() {
    check::<BusinessLocation>(r#"{"address": "test"}"#);
}
#[test]
fn businessopeninghoursinterval() {
    check::<BusinessOpeningHoursInterval>(r#"{"opening_minute": 7, "closing_minute": 7}"#);
}
#[test]
fn businessopeninghours() {
    check::<BusinessOpeningHours>(
        r#"{"time_zone_name": "test", "opening_hours": [{"opening_minute": 7, "closing_minute": 7}]}"#,
    );
}
#[test]
fn userrating() {
    check::<UserRating>(r#"{"level": 7, "rating": 7, "current_level_rating": 7}"#);
}
#[test]
fn areaposition() {
    check::<AreaPosition>(
        r#"{"x_percentage": 1.5, "y_percentage": 1.5, "width_percentage": 1.5, "height_percentage": 1.5, "rotation_angle": 1.5, "corner_radius_percentage": 1.5}"#,
    );
}
#[test]
fn tonnft() {
    check::<TonNft>(
        r#"{"address": "test", "index": "test", "name": "test", "description": "test"}"#,
    );
}
#[test]
fn tonnftattribute() {
    check::<TonNftAttribute>(r#"{"trait_type": "test", "value": "test"}"#);
}
#[test]
fn tonwalletcardsticker() {
    check::<TonWalletCardSticker>(
        r#"{"position": {"x_percentage": 1.5, "y_percentage": 1.5, "width_percentage": 1.5, "height_percentage": 1.5, "rotation_angle": 1.5, "corner_radius_percentage": 1.5}, "nft": {"address": "test", "index": "test", "name": "test", "description": "test"}}"#,
    );
}
#[test]
fn tonwalletcard() {
    check::<TonWalletCard>(
        r#"{"address": "test", "amount": "test", "stickers": [{"position": {"x_percentage": 1.5, "y_percentage": 1.5, "width_percentage": 1.5, "height_percentage": 1.5, "rotation_angle": 1.5, "corner_radius_percentage": 1.5}, "nft": {"address": "test", "index": "test", "name": "test", "description": "test"}}]}"#,
    );
}
#[test]
fn emojitype() {
    check::<EmojiType>(r#"{"type": "emoji", "emoji": "test"}"#);
    check::<EmojiType>(r#"{"type": "custom_emoji", "custom_emoji_id": "test"}"#);
}
#[test]
fn emojitypeemoji() {
    check::<EmojiTypeEmoji>(r#"{"type": "emoji", "emoji": "test"}"#);
}
#[test]
fn emojitypecustomemoji() {
    check::<EmojiTypeCustomEmoji>(r#"{"type": "custom_emoji", "custom_emoji_id": "test"}"#);
}
#[test]
fn chatsharetheme() {
    check::<ChatShareTheme>(r#"{"type": "emoji", "emojis": [{"type": "emoji", "emoji": "test"}]}"#);
    check::<ChatShareTheme>(
        r#"{"type": "unique_gift", "gift": {"gift_id": "test", "base_name": "test", "name": "test", "number": 7, "model": {"name": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "rarity_per_mille": 7}, "symbol": {"name": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "rarity_per_mille": 7}, "backdrop": {"name": "test", "colors": {"center_color": 7, "edge_color": 7, "symbol_color": 7, "text_color": 7}, "rarity_per_mille": 7}}}"#,
    );
}
#[test]
fn chatsharethemeemoji() {
    check::<ChatShareThemeEmoji>(
        r#"{"type": "emoji", "emojis": [{"type": "emoji", "emoji": "test"}]}"#,
    );
}
#[test]
fn chatsharethemeuniquegift() {
    check::<ChatShareThemeUniqueGift>(
        r#"{"type": "unique_gift", "gift": {"gift_id": "test", "base_name": "test", "name": "test", "number": 7, "model": {"name": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "rarity_per_mille": 7}, "symbol": {"name": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "rarity_per_mille": 7}, "backdrop": {"name": "test", "colors": {"center_color": 7, "edge_color": 7, "symbol_color": 7, "text_color": 7}, "rarity_per_mille": 7}}}"#,
    );
}
#[test]
fn chatsharethemebackdrops() {
    check::<ChatShareThemeBackdrops>(
        r#"{"backdrops": [{"id": 7, "name": "test", "colors": {"center_color": 7, "edge_color": 7, "symbol_color": 7, "text_color": 7}}]}"#,
    );
}
#[test]
fn chatsharethemebackdrop() {
    check::<ChatShareThemeBackdrop>(
        r#"{"id": 7, "name": "test", "colors": {"center_color": 7, "edge_color": 7, "symbol_color": 7, "text_color": 7}}"#,
    );
}
#[test]
fn locationaddress() {
    check::<LocationAddress>(r#"{"country_code": "test"}"#);
}
#[test]
fn storyareatype() {
    check::<StoryAreaType>(r#"{"type": "location", "latitude": 1.5, "longitude": 1.5}"#);
    check::<StoryAreaType>(
        r#"{"type": "suggested_reaction", "reaction_type": {"type": "emoji", "emoji": "test"}}"#,
    );
    check::<StoryAreaType>(r#"{"type": "link", "url": "test"}"#);
    check::<StoryAreaType>(
        r#"{"type": "weather", "temperature": 1.5, "emoji": "test", "background_color": 7}"#,
    );
    check::<StoryAreaType>(r#"{"type": "unique_gift", "name": "test"}"#);
}
#[test]
fn storyareatypelocation() {
    check::<StoryAreaTypeLocation>(r#"{"type": "location", "latitude": 1.5, "longitude": 1.5}"#);
}
#[test]
fn storyareatypesuggestedreaction() {
    check::<StoryAreaTypeSuggestedReaction>(
        r#"{"type": "suggested_reaction", "reaction_type": {"type": "emoji", "emoji": "test"}}"#,
    );
}
#[test]
fn storyareatypelink() {
    check::<StoryAreaTypeLink>(r#"{"type": "link", "url": "test"}"#);
}
#[test]
fn storyareatypeweather() {
    check::<StoryAreaTypeWeather>(
        r#"{"type": "weather", "temperature": 1.5, "emoji": "test", "background_color": 7}"#,
    );
}
#[test]
fn storyareatypeuniquegift() {
    check::<StoryAreaTypeUniqueGift>(r#"{"type": "unique_gift", "name": "test"}"#);
}
#[test]
fn storyarea() {
    check::<StoryArea>(
        r#"{"position": {"x_percentage": 1.5, "y_percentage": 1.5, "width_percentage": 1.5, "height_percentage": 1.5, "rotation_angle": 1.5, "corner_radius_percentage": 1.5}, "type": {"type": "location", "latitude": 1.5, "longitude": 1.5}}"#,
    );
}
#[test]
fn chatlocation() {
    check::<ChatLocation>(
        r#"{"location": {"latitude": 1.5, "longitude": 1.5}, "address": "test"}"#,
    );
}
#[test]
fn reactiontype() {
    check::<ReactionType>(r#"{"type": "emoji", "emoji": "test"}"#);
    check::<ReactionType>(r#"{"type": "custom_emoji", "custom_emoji_id": "test"}"#);
    check::<ReactionType>(r#"{"type": "paid"}"#);
}
#[test]
fn reactiontypeemoji() {
    check::<ReactionTypeEmoji>(r#"{"type": "emoji", "emoji": "test"}"#);
}
#[test]
fn reactiontypecustomemoji() {
    check::<ReactionTypeCustomEmoji>(r#"{"type": "custom_emoji", "custom_emoji_id": "test"}"#);
}
#[test]
fn reactiontypepaid() {
    check::<ReactionTypePaid>(r#"{"type": "paid"}"#);
}
#[test]
fn reactioncount() {
    check::<ReactionCount>(r#"{"type": {"type": "emoji", "emoji": "test"}, "total_count": 7}"#);
}
#[test]
fn messagereactionupdated() {
    check::<MessageReactionUpdated>(
        r#"{"chat": {"id": 7, "type": "test"}, "message_id": 7, "date": 7, "old_reaction": [{"type": "emoji", "emoji": "test"}], "new_reaction": [{"type": "emoji", "emoji": "test"}]}"#,
    );
}
#[test]
fn messagereactioncountupdated() {
    check::<MessageReactionCountUpdated>(
        r#"{"chat": {"id": 7, "type": "test"}, "message_id": 7, "date": 7, "reactions": [{"type": {"type": "emoji", "emoji": "test"}, "total_count": 7}]}"#,
    );
}
#[test]
fn forumtopic() {
    check::<ForumTopic>(r#"{"message_thread_id": 7, "name": "test", "icon_color": 7}"#);
}
#[test]
fn giftbackground() {
    check::<GiftBackground>(r#"{"center_color": 7, "edge_color": 7, "text_color": 7}"#);
}
#[test]
fn gift() {
    check::<Gift>(
        r#"{"id": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "star_count": 7}"#,
    );
}
#[test]
fn gifts() {
    check::<Gifts>(
        r#"{"gifts": [{"id": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "star_count": 7}]}"#,
    );
}
#[test]
fn uniquegiftmodel() {
    check::<UniqueGiftModel>(
        r#"{"name": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "rarity_per_mille": 7}"#,
    );
}
#[test]
fn uniquegiftsymbol() {
    check::<UniqueGiftSymbol>(
        r#"{"name": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "rarity_per_mille": 7}"#,
    );
}
#[test]
fn uniquegiftbackdropcolors() {
    check::<UniqueGiftBackdropColors>(
        r#"{"center_color": 7, "edge_color": 7, "symbol_color": 7, "text_color": 7}"#,
    );
}
#[test]
fn uniquegiftbackdrop() {
    check::<UniqueGiftBackdrop>(
        r#"{"name": "test", "colors": {"center_color": 7, "edge_color": 7, "symbol_color": 7, "text_color": 7}, "rarity_per_mille": 7}"#,
    );
}
#[test]
fn uniquegiftcolors() {
    check::<UniqueGiftColors>(
        r#"{"model_custom_emoji_id": "test", "symbol_custom_emoji_id": "test", "light_theme_main_color": 7, "light_theme_other_colors": [7], "dark_theme_main_color": 7, "dark_theme_other_colors": [7]}"#,
    );
}
#[test]
fn uniquegift() {
    check::<UniqueGift>(
        r#"{"gift_id": "test", "base_name": "test", "name": "test", "number": 7, "model": {"name": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "rarity_per_mille": 7}, "symbol": {"name": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "rarity_per_mille": 7}, "backdrop": {"name": "test", "colors": {"center_color": 7, "edge_color": 7, "symbol_color": 7, "text_color": 7}, "rarity_per_mille": 7}}"#,
    );
}
#[test]
fn giftinfo() {
    check::<GiftInfo>(
        r#"{"gift": {"id": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "star_count": 7}}"#,
    );
}
#[test]
fn uniquegiftinfo() {
    check::<UniqueGiftInfo>(
        r#"{"gift": {"gift_id": "test", "base_name": "test", "name": "test", "number": 7, "model": {"name": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "rarity_per_mille": 7}, "symbol": {"name": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "rarity_per_mille": 7}, "backdrop": {"name": "test", "colors": {"center_color": 7, "edge_color": 7, "symbol_color": 7, "text_color": 7}, "rarity_per_mille": 7}}, "origin": "test"}"#,
    );
}
#[test]
fn ownedgift() {
    check::<OwnedGift>(
        r#"{"type": "regular", "gift": {"id": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "star_count": 7}, "send_date": 7}"#,
    );
    check::<OwnedGift>(
        r#"{"type": "unique", "gift": {"gift_id": "test", "base_name": "test", "name": "test", "number": 7, "model": {"name": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "rarity_per_mille": 7}, "symbol": {"name": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "rarity_per_mille": 7}, "backdrop": {"name": "test", "colors": {"center_color": 7, "edge_color": 7, "symbol_color": 7, "text_color": 7}, "rarity_per_mille": 7}}, "send_date": 7}"#,
    );
}
#[test]
fn ownedgiftregular() {
    check::<OwnedGiftRegular>(
        r#"{"type": "regular", "gift": {"id": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "star_count": 7}, "send_date": 7}"#,
    );
}
#[test]
fn ownedgiftunique() {
    check::<OwnedGiftUnique>(
        r#"{"type": "unique", "gift": {"gift_id": "test", "base_name": "test", "name": "test", "number": 7, "model": {"name": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "rarity_per_mille": 7}, "symbol": {"name": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "rarity_per_mille": 7}, "backdrop": {"name": "test", "colors": {"center_color": 7, "edge_color": 7, "symbol_color": 7, "text_color": 7}, "rarity_per_mille": 7}}, "send_date": 7}"#,
    );
}
#[test]
fn ownedgifts() {
    check::<OwnedGifts>(
        r#"{"total_count": 7, "gifts": [{"type": "regular", "gift": {"id": "test", "sticker": {"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}, "star_count": 7}, "send_date": 7}]}"#,
    );
}
#[test]
fn botaccesssettings() {
    check::<BotAccessSettings>(r#"{"is_access_restricted": true}"#);
}
#[test]
fn acceptedgifttypes() {
    check::<AcceptedGiftTypes>(
        r#"{"unlimited_gifts": true, "limited_gifts": true, "unique_gifts": true, "premium_subscription": true, "gifts_from_channels": true}"#,
    );
}
#[test]
fn staramount() {
    check::<StarAmount>(r#"{"amount": 7}"#);
}
#[test]
fn botcommand() {
    check::<BotCommand>(r#"{"command": "test", "description": "test"}"#);
}
#[test]
fn botcommandscope() {
    check::<BotCommandScope>(r#"{"type": "default"}"#);
    check::<BotCommandScope>(r#"{"type": "all_private_chats"}"#);
    check::<BotCommandScope>(r#"{"type": "all_group_chats"}"#);
    check::<BotCommandScope>(r#"{"type": "all_chat_administrators"}"#);
    check::<BotCommandScope>(r#"{"type": "chat", "chat_id": 7}"#);
    check::<BotCommandScope>(r#"{"type": "chat_administrators", "chat_id": 7}"#);
    check::<BotCommandScope>(r#"{"type": "chat_member", "chat_id": 7, "user_id": 7}"#);
}
#[test]
fn botcommandscopedefault() {
    check::<BotCommandScopeDefault>(r#"{"type": "default"}"#);
}
#[test]
fn botcommandscopeallprivatechats() {
    check::<BotCommandScopeAllPrivateChats>(r#"{"type": "all_private_chats"}"#);
}
#[test]
fn botcommandscopeallgroupchats() {
    check::<BotCommandScopeAllGroupChats>(r#"{"type": "all_group_chats"}"#);
}
#[test]
fn botcommandscopeallchatadministrators() {
    check::<BotCommandScopeAllChatAdministrators>(r#"{"type": "all_chat_administrators"}"#);
}
#[test]
fn botcommandscopechat() {
    check::<BotCommandScopeChat>(r#"{"type": "chat", "chat_id": 7}"#);
}
#[test]
fn botcommandscopechatadministrators() {
    check::<BotCommandScopeChatAdministrators>(r#"{"type": "chat_administrators", "chat_id": 7}"#);
}
#[test]
fn botcommandscopechatmember() {
    check::<BotCommandScopeChatMember>(r#"{"type": "chat_member", "chat_id": 7, "user_id": 7}"#);
}
#[test]
fn botname() {
    check::<BotName>(r#"{"name": "test"}"#);
}
#[test]
fn botdescription() {
    check::<BotDescription>(r#"{"description": "test"}"#);
}
#[test]
fn botshortdescription() {
    check::<BotShortDescription>(r#"{"short_description": "test"}"#);
}
#[test]
fn menubutton() {
    check::<MenuButton>(r#"{"type": "commands"}"#);
    check::<MenuButton>(r#"{"type": "web_app", "text": "test", "web_app": {"url": "test"}}"#);
    check::<MenuButton>(r#"{"type": "default"}"#);
}
#[test]
fn menubuttoncommands() {
    check::<MenuButtonCommands>(r#"{"type": "commands"}"#);
}
#[test]
fn menubuttonwebapp() {
    check::<MenuButtonWebApp>(r#"{"type": "web_app", "text": "test", "web_app": {"url": "test"}}"#);
}
#[test]
fn menubuttondefault() {
    check::<MenuButtonDefault>(r#"{"type": "default"}"#);
}
#[test]
fn chatboostsource() {
    check::<ChatBoostSource>(
        r#"{"source": "premium", "user": {"id": 7, "is_bot": true, "first_name": "test"}}"#,
    );
    check::<ChatBoostSource>(
        r#"{"source": "gift_code", "user": {"id": 7, "is_bot": true, "first_name": "test"}}"#,
    );
    check::<ChatBoostSource>(r#"{"source": "giveaway", "giveaway_message_id": 7}"#);
}
#[test]
fn chatboostsourcepremium() {
    check::<ChatBoostSourcePremium>(
        r#"{"source": "premium", "user": {"id": 7, "is_bot": true, "first_name": "test"}}"#,
    );
}
#[test]
fn chatboostsourcegiftcode() {
    check::<ChatBoostSourceGiftCode>(
        r#"{"source": "gift_code", "user": {"id": 7, "is_bot": true, "first_name": "test"}}"#,
    );
}
#[test]
fn chatboostsourcegiveaway() {
    check::<ChatBoostSourceGiveaway>(r#"{"source": "giveaway", "giveaway_message_id": 7}"#);
}
#[test]
fn chatboost() {
    check::<ChatBoost>(
        r#"{"boost_id": "test", "add_date": 7, "expiration_date": 7, "source": {"source": "premium", "user": {"id": 7, "is_bot": true, "first_name": "test"}}}"#,
    );
}
#[test]
fn chatboostupdated() {
    check::<ChatBoostUpdated>(
        r#"{"chat": {"id": 7, "type": "test"}, "boost": {"boost_id": "test", "add_date": 7, "expiration_date": 7, "source": {"source": "premium", "user": {"id": 7, "is_bot": true, "first_name": "test"}}}}"#,
    );
}
#[test]
fn chatboostremoved() {
    check::<ChatBoostRemoved>(
        r#"{"chat": {"id": 7, "type": "test"}, "boost_id": "test", "remove_date": 7, "source": {"source": "premium", "user": {"id": 7, "is_bot": true, "first_name": "test"}}}"#,
    );
}
#[test]
fn chatownerleft() {
    check::<ChatOwnerLeft>(r#"{}"#);
}
#[test]
fn chatownerchanged() {
    check::<ChatOwnerChanged>(r#"{"new_owner": {"id": 7, "is_bot": true, "first_name": "test"}}"#);
}
#[test]
fn userchatboosts() {
    check::<UserChatBoosts>(
        r#"{"boosts": [{"boost_id": "test", "add_date": 7, "expiration_date": 7, "source": {"source": "premium", "user": {"id": 7, "is_bot": true, "first_name": "test"}}}]}"#,
    );
}
#[test]
fn businessbotrights() {
    check::<BusinessBotRights>(r#"{}"#);
}
#[test]
fn businessconnection() {
    check::<BusinessConnection>(
        r#"{"id": "test", "user": {"id": 7, "is_bot": true, "first_name": "test"}, "user_chat_id": 7, "date": 7, "is_enabled": true}"#,
    );
}
#[test]
fn businessmessagesdeleted() {
    check::<BusinessMessagesDeleted>(
        r#"{"business_connection_id": "test", "chat": {"id": 7, "type": "test"}, "message_ids": [7]}"#,
    );
}
#[test]
fn sentwebappmessage() {
    check::<SentWebAppMessage>(r#"{}"#);
}
#[test]
fn sentguestmessage() {
    check::<SentGuestMessage>(r#"{"inline_message_id": "test"}"#);
}
#[test]
fn preparedinlinemessage() {
    check::<PreparedInlineMessage>(r#"{"id": "test", "expiration_date": 7}"#);
}
#[test]
fn preparedkeyboardbutton() {
    check::<PreparedKeyboardButton>(r#"{"id": "test"}"#);
}
#[test]
fn responseparameters() {
    check::<ResponseParameters>(r#"{}"#);
}
#[test]
fn inputmedia() {
    check::<InputMedia>(r#"{"type": "animation", "media": "test"}"#);
    check::<InputMedia>(r#"{"type": "audio", "media": "test"}"#);
    check::<InputMedia>(r#"{"type": "document", "media": "test"}"#);
    check::<InputMedia>(r#"{"type": "live_photo", "media": "test", "photo": "test"}"#);
    check::<InputMedia>(r#"{"type": "photo", "media": "test"}"#);
    check::<InputMedia>(r#"{"type": "video", "media": "test"}"#);
}
#[test]
fn inputmediaanimation() {
    check::<InputMediaAnimation>(r#"{"type": "animation", "media": "test"}"#);
}
#[test]
fn inputmediaaudio() {
    check::<InputMediaAudio>(r#"{"type": "audio", "media": "test"}"#);
}
#[test]
fn inputmediadocument() {
    check::<InputMediaDocument>(r#"{"type": "document", "media": "test"}"#);
}
#[test]
fn inputmedialink() {
    check::<InputMediaLink>(r#"{"type": "link", "url": "test"}"#);
}
#[test]
fn inputmedialivephoto() {
    check::<InputMediaLivePhoto>(r#"{"type": "live_photo", "media": "test", "photo": "test"}"#);
}
#[test]
fn inputmedialocation() {
    check::<InputMediaLocation>(r#"{"type": "location", "latitude": 1.5, "longitude": 1.5}"#);
}
#[test]
fn inputmediaphoto() {
    check::<InputMediaPhoto>(r#"{"type": "photo", "media": "test"}"#);
}
#[test]
fn inputmediasticker() {
    check::<InputMediaSticker>(r#"{"type": "sticker", "media": "test"}"#);
}
#[test]
fn inputmediavenue() {
    check::<InputMediaVenue>(
        r#"{"type": "venue", "latitude": 1.5, "longitude": 1.5, "title": "test", "address": "test"}"#,
    );
}
#[test]
fn inputmediavideo() {
    check::<InputMediaVideo>(r#"{"type": "video", "media": "test"}"#);
}
#[test]
fn inputmediavoicenote() {
    check::<InputMediaVoiceNote>(r#"{"type": "test", "media": "test"}"#);
}
#[test]
fn inputfile() {
    check::<InputFile>(r#""test""#);
}
#[test]
fn inputpaidmedia() {
    check::<InputPaidMedia>(r#"{"type": "live_photo", "media": "test", "photo": "test"}"#);
    check::<InputPaidMedia>(r#"{"type": "photo", "media": "test"}"#);
    check::<InputPaidMedia>(r#"{"type": "video", "media": "test"}"#);
}
#[test]
fn inputpaidmedialivephoto() {
    check::<InputPaidMediaLivePhoto>(r#"{"type": "live_photo", "media": "test", "photo": "test"}"#);
}
#[test]
fn inputpaidmediaphoto() {
    check::<InputPaidMediaPhoto>(r#"{"type": "photo", "media": "test"}"#);
}
#[test]
fn inputpaidmediavideo() {
    check::<InputPaidMediaVideo>(r#"{"type": "video", "media": "test"}"#);
}
#[test]
fn inputprofilephoto() {
    check::<InputProfilePhoto>(r#"{"type": "static", "photo": "test"}"#);
    check::<InputProfilePhoto>(r#"{"type": "animated", "animation": "test"}"#);
}
#[test]
fn inputprofilephotostatic() {
    check::<InputProfilePhotoStatic>(r#"{"type": "static", "photo": "test"}"#);
}
#[test]
fn inputprofilephotoanimated() {
    check::<InputProfilePhotoAnimated>(r#"{"type": "animated", "animation": "test"}"#);
}
#[test]
fn inputstorycontent() {
    check::<InputStoryContent>(r#"{"type": "photo", "photo": "test"}"#);
    check::<InputStoryContent>(r#"{"type": "video", "video": "test"}"#);
}
#[test]
fn inputstorycontentphoto() {
    check::<InputStoryContentPhoto>(r#"{"type": "photo", "photo": "test"}"#);
}
#[test]
fn inputstorycontentvideo() {
    check::<InputStoryContentVideo>(r#"{"type": "video", "video": "test"}"#);
}
#[test]
fn sticker() {
    check::<Sticker>(
        r#"{"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}"#,
    );
}
#[test]
fn stickerset() {
    check::<StickerSet>(
        r#"{"name": "test", "title": "test", "sticker_type": "test", "stickers": [{"file_id": "test", "file_unique_id": "test", "type": "test", "width": 7, "height": 7, "is_animated": true, "is_video": true}]}"#,
    );
}
#[test]
fn maskposition() {
    check::<MaskPosition>(r#"{"point": "test", "x_shift": 1.5, "y_shift": 1.5, "scale": 1.5}"#);
}
#[test]
fn inputsticker() {
    check::<InputSticker>(r#"{"sticker": "test", "format": "test", "emoji_list": ["test"]}"#);
}
#[test]
fn inlinequery() {
    check::<InlineQuery>(
        r#"{"id": "test", "from": {"id": 7, "is_bot": true, "first_name": "test"}, "query": "test", "offset": "test"}"#,
    );
}
#[test]
fn inlinequeryresultsbutton() {
    check::<InlineQueryResultsButton>(r#"{"text": "test"}"#);
}
#[test]
fn inlinequeryresult() {
    check::<InlineQueryResult>(r#"{"type": "audio", "id": "test", "audio_file_id": "test"}"#);
    check::<InlineQueryResult>(
        r#"{"type": "document", "id": "test", "title": "test", "document_file_id": "test"}"#,
    );
    check::<InlineQueryResult>(r#"{"type": "gif", "id": "test", "gif_file_id": "test"}"#);
    check::<InlineQueryResult>(r#"{"type": "mpeg4_gif", "id": "test", "mpeg4_file_id": "test"}"#);
    check::<InlineQueryResult>(r#"{"type": "photo", "id": "test", "photo_file_id": "test"}"#);
    check::<InlineQueryResult>(r#"{"type": "sticker", "id": "test", "sticker_file_id": "test"}"#);
    check::<InlineQueryResult>(
        r#"{"type": "video", "id": "test", "video_file_id": "test", "title": "test"}"#,
    );
    check::<InlineQueryResult>(
        r#"{"type": "voice", "id": "test", "voice_file_id": "test", "title": "test"}"#,
    );
    check::<InlineQueryResult>(
        r#"{"type": "article", "id": "test", "title": "test", "input_message_content": {"message_text": "test"}}"#,
    );
    check::<InlineQueryResult>(
        r#"{"type": "audio", "id": "test", "audio_url": "test", "title": "test"}"#,
    );
    check::<InlineQueryResult>(
        r#"{"type": "contact", "id": "test", "phone_number": "test", "first_name": "test"}"#,
    );
    check::<InlineQueryResult>(r#"{"type": "game", "id": "test", "game_short_name": "test"}"#);
    check::<InlineQueryResult>(
        r#"{"type": "document", "id": "test", "title": "test", "document_url": "test", "mime_type": "test"}"#,
    );
    check::<InlineQueryResult>(
        r#"{"type": "gif", "id": "test", "gif_url": "test", "thumbnail_url": "test"}"#,
    );
    check::<InlineQueryResult>(
        r#"{"type": "location", "id": "test", "latitude": 1.5, "longitude": 1.5, "title": "test"}"#,
    );
    check::<InlineQueryResult>(
        r#"{"type": "mpeg4_gif", "id": "test", "mpeg4_url": "test", "thumbnail_url": "test"}"#,
    );
    check::<InlineQueryResult>(
        r#"{"type": "photo", "id": "test", "photo_url": "test", "thumbnail_url": "test"}"#,
    );
    check::<InlineQueryResult>(
        r#"{"type": "venue", "id": "test", "latitude": 1.5, "longitude": 1.5, "title": "test", "address": "test"}"#,
    );
    check::<InlineQueryResult>(
        r#"{"type": "video", "id": "test", "video_url": "test", "mime_type": "test", "thumbnail_url": "test", "title": "test"}"#,
    );
    check::<InlineQueryResult>(
        r#"{"type": "voice", "id": "test", "voice_url": "test", "title": "test"}"#,
    );
}
#[test]
fn inlinequeryresultarticle() {
    check::<InlineQueryResultArticle>(
        r#"{"type": "article", "id": "test", "title": "test", "input_message_content": {"message_text": "test"}}"#,
    );
}
#[test]
fn inlinequeryresultphoto() {
    check::<InlineQueryResultPhoto>(
        r#"{"type": "photo", "id": "test", "photo_url": "test", "thumbnail_url": "test"}"#,
    );
}
#[test]
fn inlinequeryresultgif() {
    check::<InlineQueryResultGif>(
        r#"{"type": "gif", "id": "test", "gif_url": "test", "thumbnail_url": "test"}"#,
    );
}
#[test]
fn inlinequeryresultmpeg4gif() {
    check::<InlineQueryResultMpeg4Gif>(
        r#"{"type": "mpeg4_gif", "id": "test", "mpeg4_url": "test", "thumbnail_url": "test"}"#,
    );
}
#[test]
fn inlinequeryresultvideo() {
    check::<InlineQueryResultVideo>(
        r#"{"type": "video", "id": "test", "video_url": "test", "mime_type": "test", "thumbnail_url": "test", "title": "test"}"#,
    );
}
#[test]
fn inlinequeryresultaudio() {
    check::<InlineQueryResultAudio>(
        r#"{"type": "audio", "id": "test", "audio_url": "test", "title": "test"}"#,
    );
}
#[test]
fn inlinequeryresultvoice() {
    check::<InlineQueryResultVoice>(
        r#"{"type": "voice", "id": "test", "voice_url": "test", "title": "test"}"#,
    );
}
#[test]
fn inlinequeryresultdocument() {
    check::<InlineQueryResultDocument>(
        r#"{"type": "document", "id": "test", "title": "test", "document_url": "test", "mime_type": "test"}"#,
    );
}
#[test]
fn inlinequeryresultlocation() {
    check::<InlineQueryResultLocation>(
        r#"{"type": "location", "id": "test", "latitude": 1.5, "longitude": 1.5, "title": "test"}"#,
    );
}
#[test]
fn inlinequeryresultvenue() {
    check::<InlineQueryResultVenue>(
        r#"{"type": "venue", "id": "test", "latitude": 1.5, "longitude": 1.5, "title": "test", "address": "test"}"#,
    );
}
#[test]
fn inlinequeryresultcontact() {
    check::<InlineQueryResultContact>(
        r#"{"type": "contact", "id": "test", "phone_number": "test", "first_name": "test"}"#,
    );
}
#[test]
fn inlinequeryresultgame() {
    check::<InlineQueryResultGame>(r#"{"type": "game", "id": "test", "game_short_name": "test"}"#);
}
#[test]
fn inlinequeryresultcachedphoto() {
    check::<InlineQueryResultCachedPhoto>(
        r#"{"type": "photo", "id": "test", "photo_file_id": "test"}"#,
    );
}
#[test]
fn inlinequeryresultcachedgif() {
    check::<InlineQueryResultCachedGif>(r#"{"type": "gif", "id": "test", "gif_file_id": "test"}"#);
}
#[test]
fn inlinequeryresultcachedmpeg4gif() {
    check::<InlineQueryResultCachedMpeg4Gif>(
        r#"{"type": "mpeg4_gif", "id": "test", "mpeg4_file_id": "test"}"#,
    );
}
#[test]
fn inlinequeryresultcachedsticker() {
    check::<InlineQueryResultCachedSticker>(
        r#"{"type": "sticker", "id": "test", "sticker_file_id": "test"}"#,
    );
}
#[test]
fn inlinequeryresultcacheddocument() {
    check::<InlineQueryResultCachedDocument>(
        r#"{"type": "document", "id": "test", "title": "test", "document_file_id": "test"}"#,
    );
}
#[test]
fn inlinequeryresultcachedvideo() {
    check::<InlineQueryResultCachedVideo>(
        r#"{"type": "video", "id": "test", "video_file_id": "test", "title": "test"}"#,
    );
}
#[test]
fn inlinequeryresultcachedvoice() {
    check::<InlineQueryResultCachedVoice>(
        r#"{"type": "voice", "id": "test", "voice_file_id": "test", "title": "test"}"#,
    );
}
#[test]
fn inlinequeryresultcachedaudio() {
    check::<InlineQueryResultCachedAudio>(
        r#"{"type": "audio", "id": "test", "audio_file_id": "test"}"#,
    );
}
#[test]
fn inputmessagecontent() {
    check::<InputMessageContent>(r#"{"message_text": "test"}"#);
    check::<InputMessageContent>(r#"{"rich_message": {}}"#);
    check::<InputMessageContent>(r#"{"latitude": 1.5, "longitude": 1.5}"#);
    check::<InputMessageContent>(
        r#"{"latitude": 1.5, "longitude": 1.5, "title": "test", "address": "test"}"#,
    );
    check::<InputMessageContent>(r#"{"phone_number": "test", "first_name": "test"}"#);
    check::<InputMessageContent>(
        r#"{"title": "test", "description": "test", "payload": "test", "currency": "test", "prices": [{"label": "test", "amount": 7}]}"#,
    );
    check::<InputMessageContent>(r#"{"html": "test"}"#);
    check::<InputMessageContent>(r#"{"widget_id": "test"}"#);
}
#[test]
fn inputtextmessagecontent() {
    check::<InputTextMessageContent>(r#"{"message_text": "test"}"#);
}
#[test]
fn inputrichmessagecontent() {
    check::<InputRichMessageContent>(r#"{"rich_message": {}}"#);
}
#[test]
fn inputlocationmessagecontent() {
    check::<InputLocationMessageContent>(r#"{"latitude": 1.5, "longitude": 1.5}"#);
}
#[test]
fn inputvenuemessagecontent() {
    check::<InputVenueMessageContent>(
        r#"{"latitude": 1.5, "longitude": 1.5, "title": "test", "address": "test"}"#,
    );
}
#[test]
fn inputcontactmessagecontent() {
    check::<InputContactMessageContent>(r#"{"phone_number": "test", "first_name": "test"}"#);
}
#[test]
fn inputinvoicemessagecontent() {
    check::<InputInvoiceMessageContent>(
        r#"{"title": "test", "description": "test", "payload": "test", "currency": "test", "prices": [{"label": "test", "amount": 7}]}"#,
    );
}
#[test]
fn inputwidgetmessagecontent() {
    check::<InputWidgetMessageContent>(r#"{"html": "test"}"#);
}
#[test]
fn inputsharedwidgetmessagecontent() {
    check::<InputSharedWidgetMessageContent>(r#"{"widget_id": "test"}"#);
}
#[test]
fn choseninlineresult() {
    check::<ChosenInlineResult>(
        r#"{"result_id": "test", "from": {"id": 7, "is_bot": true, "first_name": "test"}, "query": "test"}"#,
    );
}
#[test]
fn labeledprice() {
    check::<LabeledPrice>(r#"{"label": "test", "amount": 7}"#);
}
#[test]
fn invoice() {
    check::<Invoice>(
        r#"{"title": "test", "description": "test", "start_parameter": "test", "currency": "test", "total_amount": 7}"#,
    );
}
#[test]
fn shippingaddress() {
    check::<ShippingAddress>(
        r#"{"country_code": "test", "state": "test", "city": "test", "street_line1": "test", "street_line2": "test", "post_code": "test"}"#,
    );
}
#[test]
fn orderinfo() {
    check::<OrderInfo>(r#"{}"#);
}
#[test]
fn shippingoption() {
    check::<ShippingOption>(
        r#"{"id": "test", "title": "test", "prices": [{"label": "test", "amount": 7}]}"#,
    );
}
#[test]
fn successfulpayment() {
    check::<SuccessfulPayment>(
        r#"{"currency": "test", "total_amount": 7, "invoice_payload": "test", "telegram_payment_charge_id": "test", "provider_payment_charge_id": "test"}"#,
    );
}
#[test]
fn refundedpayment() {
    check::<RefundedPayment>(
        r#"{"currency": "test", "total_amount": 7, "invoice_payload": "test", "telegram_payment_charge_id": "test"}"#,
    );
}
#[test]
fn shippingquery() {
    check::<ShippingQuery>(
        r#"{"id": "test", "from": {"id": 7, "is_bot": true, "first_name": "test"}, "invoice_payload": "test", "shipping_address": {"country_code": "test", "state": "test", "city": "test", "street_line1": "test", "street_line2": "test", "post_code": "test"}}"#,
    );
}
#[test]
fn precheckoutquery() {
    check::<PreCheckoutQuery>(
        r#"{"id": "test", "from": {"id": 7, "is_bot": true, "first_name": "test"}, "currency": "test", "total_amount": 7, "invoice_payload": "test"}"#,
    );
}
#[test]
fn paidmediapurchased() {
    check::<PaidMediaPurchased>(
        r#"{"from": {"id": 7, "is_bot": true, "first_name": "test"}, "paid_media_payload": "test"}"#,
    );
}
#[test]
fn revenuewithdrawalstate() {
    check::<RevenueWithdrawalState>(r#"{"type": "pending"}"#);
    check::<RevenueWithdrawalState>(r#"{"type": "succeeded", "date": 7, "url": "test"}"#);
    check::<RevenueWithdrawalState>(r#"{"type": "failed"}"#);
}
#[test]
fn revenuewithdrawalstatepending() {
    check::<RevenueWithdrawalStatePending>(r#"{"type": "pending"}"#);
}
#[test]
fn revenuewithdrawalstatesucceeded() {
    check::<RevenueWithdrawalStateSucceeded>(r#"{"type": "succeeded", "date": 7, "url": "test"}"#);
}
#[test]
fn revenuewithdrawalstatefailed() {
    check::<RevenueWithdrawalStateFailed>(r#"{"type": "failed"}"#);
}
#[test]
fn affiliateinfo() {
    check::<AffiliateInfo>(r#"{"commission_per_mille": 7, "amount": 7}"#);
}
#[test]
fn transactionpartner() {
    check::<TransactionPartner>(
        r#"{"type": "user", "transaction_type": "test", "user": {"id": 7, "is_bot": true, "first_name": "test"}}"#,
    );
    check::<TransactionPartner>(r#"{"type": "chat", "chat": {"id": 7, "type": "test"}}"#);
    check::<TransactionPartner>(r#"{"type": "affiliate_program", "commission_per_mille": 7}"#);
    check::<TransactionPartner>(r#"{"type": "fragment"}"#);
    check::<TransactionPartner>(r#"{"type": "telegram_ads"}"#);
    check::<TransactionPartner>(r#"{"type": "telegram_api", "request_count": 7}"#);
    check::<TransactionPartner>(r#"{"type": "other"}"#);
}
#[test]
fn transactionpartneruser() {
    check::<TransactionPartnerUser>(
        r#"{"type": "user", "transaction_type": "test", "user": {"id": 7, "is_bot": true, "first_name": "test"}}"#,
    );
}
#[test]
fn transactionpartnerchat() {
    check::<TransactionPartnerChat>(r#"{"type": "chat", "chat": {"id": 7, "type": "test"}}"#);
}
#[test]
fn transactionpartneraffiliateprogram() {
    check::<TransactionPartnerAffiliateProgram>(
        r#"{"type": "affiliate_program", "commission_per_mille": 7}"#,
    );
}
#[test]
fn transactionpartnerfragment() {
    check::<TransactionPartnerFragment>(r#"{"type": "fragment"}"#);
}
#[test]
fn transactionpartnertelegramads() {
    check::<TransactionPartnerTelegramAds>(r#"{"type": "telegram_ads"}"#);
}
#[test]
fn transactionpartnertelegramapi() {
    check::<TransactionPartnerTelegramApi>(r#"{"type": "telegram_api", "request_count": 7}"#);
}
#[test]
fn transactionpartnerother() {
    check::<TransactionPartnerOther>(r#"{"type": "other"}"#);
}
#[test]
fn startransaction() {
    check::<StarTransaction>(r#"{"id": "test", "amount": 7, "date": 7}"#);
}
#[test]
fn startransactions() {
    check::<StarTransactions>(r#"{"transactions": [{"id": "test", "amount": 7, "date": 7}]}"#);
}
#[test]
fn passportdata() {
    check::<PassportData>(
        r#"{"data": [{"type": "test", "hash": "test"}], "credentials": {"data": "test", "hash": "test", "secret": "test"}}"#,
    );
}
#[test]
fn passportfile() {
    check::<PassportFile>(
        r#"{"file_id": "test", "file_unique_id": "test", "file_size": 7, "file_date": 7}"#,
    );
}
#[test]
fn encryptedpassportelement() {
    check::<EncryptedPassportElement>(r#"{"type": "test", "hash": "test"}"#);
}
#[test]
fn encryptedcredentials() {
    check::<EncryptedCredentials>(r#"{"data": "test", "hash": "test", "secret": "test"}"#);
}
#[test]
fn passportelementerror() {
    check::<PassportElementError>(
        r#"{"source": "data", "type": "test", "field_name": "test", "data_hash": "test", "message": "test"}"#,
    );
    check::<PassportElementError>(
        r#"{"source": "front_side", "type": "test", "file_hash": "test", "message": "test"}"#,
    );
    check::<PassportElementError>(
        r#"{"source": "reverse_side", "type": "test", "file_hash": "test", "message": "test"}"#,
    );
    check::<PassportElementError>(
        r#"{"source": "selfie", "type": "test", "file_hash": "test", "message": "test"}"#,
    );
    check::<PassportElementError>(
        r#"{"source": "file", "type": "test", "file_hash": "test", "message": "test"}"#,
    );
    check::<PassportElementError>(
        r#"{"source": "files", "type": "test", "file_hashes": ["test"], "message": "test"}"#,
    );
    check::<PassportElementError>(
        r#"{"source": "translation_file", "type": "test", "file_hash": "test", "message": "test"}"#,
    );
    check::<PassportElementError>(
        r#"{"source": "translation_files", "type": "test", "file_hashes": ["test"], "message": "test"}"#,
    );
    check::<PassportElementError>(
        r#"{"source": "unspecified", "type": "test", "element_hash": "test", "message": "test"}"#,
    );
}
#[test]
fn passportelementerrordatafield() {
    check::<PassportElementErrorDataField>(
        r#"{"source": "data", "type": "test", "field_name": "test", "data_hash": "test", "message": "test"}"#,
    );
}
#[test]
fn passportelementerrorfrontside() {
    check::<PassportElementErrorFrontSide>(
        r#"{"source": "front_side", "type": "test", "file_hash": "test", "message": "test"}"#,
    );
}
#[test]
fn passportelementerrorreverseside() {
    check::<PassportElementErrorReverseSide>(
        r#"{"source": "reverse_side", "type": "test", "file_hash": "test", "message": "test"}"#,
    );
}
#[test]
fn passportelementerrorselfie() {
    check::<PassportElementErrorSelfie>(
        r#"{"source": "selfie", "type": "test", "file_hash": "test", "message": "test"}"#,
    );
}
#[test]
fn passportelementerrorfile() {
    check::<PassportElementErrorFile>(
        r#"{"source": "file", "type": "test", "file_hash": "test", "message": "test"}"#,
    );
}
#[test]
fn passportelementerrorfiles() {
    check::<PassportElementErrorFiles>(
        r#"{"source": "files", "type": "test", "file_hashes": ["test"], "message": "test"}"#,
    );
}
#[test]
fn passportelementerrortranslationfile() {
    check::<PassportElementErrorTranslationFile>(
        r#"{"source": "translation_file", "type": "test", "file_hash": "test", "message": "test"}"#,
    );
}
#[test]
fn passportelementerrortranslationfiles() {
    check::<PassportElementErrorTranslationFiles>(
        r#"{"source": "translation_files", "type": "test", "file_hashes": ["test"], "message": "test"}"#,
    );
}
#[test]
fn passportelementerrorunspecified() {
    check::<PassportElementErrorUnspecified>(
        r#"{"source": "unspecified", "type": "test", "element_hash": "test", "message": "test"}"#,
    );
}
#[test]
fn game() {
    check::<Game>(
        r#"{"title": "test", "description": "test", "photo": [{"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7}]}"#,
    );
}
#[test]
fn callbackgame() {
    check::<CallbackGame>(r#"{}"#);
}
#[test]
fn gamehighscore() {
    check::<GameHighScore>(
        r#"{"position": 7, "user": {"id": 7, "is_bot": true, "first_name": "test"}, "score": 7}"#,
    );
}
#[test]
fn richmessage() {
    check::<RichMessage>(r#"{"blocks": [{"type": "paragraph", "text": "test"}]}"#);
}
#[test]
fn inputrichmessage() {
    check::<InputRichMessage>(r#"{}"#);
}
#[test]
fn inputrichmessagemedia() {
    check::<InputRichMessageMedia>(
        r#"{"id": "test", "media": {"type": "photo", "media": "test"}}"#,
    );
}
#[test]
fn richmessagebutton() {
    check::<RichMessageButton>(r#"{"text": "test"}"#);
}
#[test]
fn richtext() {
    check::<RichText>(r#"{"type": "bold", "text": "test"}"#);
    check::<RichText>(r#"{"type": "italic", "text": "test"}"#);
    check::<RichText>(r#"{"type": "underline", "text": "test"}"#);
    check::<RichText>(r#"{"type": "strikethrough", "text": "test"}"#);
    check::<RichText>(r#"{"type": "spoiler", "text": "test"}"#);
    check::<RichText>(
        r#"{"type": "date_time", "text": "test", "unix_time": 7, "date_time_format": "test"}"#,
    );
    check::<RichText>(
        r#"{"type": "text_mention", "text": "test", "user": {"id": 7, "is_bot": true, "first_name": "test"}}"#,
    );
    check::<RichText>(r#"{"type": "subscript", "text": "test"}"#);
    check::<RichText>(r#"{"type": "superscript", "text": "test"}"#);
    check::<RichText>(r#"{"type": "marked", "text": "test"}"#);
    check::<RichText>(r#"{"type": "code", "text": "test"}"#);
    check::<RichText>(
        r#"{"type": "custom_emoji", "custom_emoji_id": "test", "alternative_text": "test"}"#,
    );
    check::<RichText>(r#"{"type": "mathematical_expression", "expression": "test"}"#);
    check::<RichText>(r#"{"type": "url", "text": "test", "url": "test"}"#);
    check::<RichText>(r#"{"type": "email_address", "text": "test", "email_address": "test"}"#);
    check::<RichText>(r#"{"type": "phone_number", "text": "test", "phone_number": "test"}"#);
    check::<RichText>(
        r#"{"type": "bank_card_number", "text": "test", "bank_card_number": "test"}"#,
    );
    check::<RichText>(r#"{"type": "ton_address", "text": "test", "address": "test"}"#);
    check::<RichText>(r#"{"type": "mention", "text": "test", "username": "test"}"#);
    check::<RichText>(r#"{"type": "hashtag", "text": "test", "hashtag": "test"}"#);
    check::<RichText>(r#"{"type": "cashtag", "text": "test", "cashtag": "test"}"#);
    check::<RichText>(r#"{"type": "bot_command", "text": "test", "bot_command": "test"}"#);
    check::<RichText>(r#"{"type": "button", "button": {"text": "test"}}"#);
    check::<RichText>(r#"{"type": "anchor", "name": "test"}"#);
    check::<RichText>(r#"{"type": "anchor_link", "text": "test", "anchor_name": "test"}"#);
    check::<RichText>(r#"{"type": "reference", "text": "test", "name": "test"}"#);
    check::<RichText>(r#"{"type": "reference_link", "text": "test", "reference_name": "test"}"#);
}
#[test]
fn richtextbold() {
    check::<RichTextBold>(r#"{"type": "bold", "text": "test"}"#);
}
#[test]
fn richtextitalic() {
    check::<RichTextItalic>(r#"{"type": "italic", "text": "test"}"#);
}
#[test]
fn richtextunderline() {
    check::<RichTextUnderline>(r#"{"type": "underline", "text": "test"}"#);
}
#[test]
fn richtextstrikethrough() {
    check::<RichTextStrikethrough>(r#"{"type": "strikethrough", "text": "test"}"#);
}
#[test]
fn richtextspoiler() {
    check::<RichTextSpoiler>(r#"{"type": "spoiler", "text": "test"}"#);
}
#[test]
fn richtextdatetime() {
    check::<RichTextDateTime>(
        r#"{"type": "date_time", "text": "test", "unix_time": 7, "date_time_format": "test"}"#,
    );
}
#[test]
fn richtexttextmention() {
    check::<RichTextTextMention>(
        r#"{"type": "text_mention", "text": "test", "user": {"id": 7, "is_bot": true, "first_name": "test"}}"#,
    );
}
#[test]
fn richtextsubscript() {
    check::<RichTextSubscript>(r#"{"type": "subscript", "text": "test"}"#);
}
#[test]
fn richtextsuperscript() {
    check::<RichTextSuperscript>(r#"{"type": "superscript", "text": "test"}"#);
}
#[test]
fn richtextmarked() {
    check::<RichTextMarked>(r#"{"type": "marked", "text": "test"}"#);
}
#[test]
fn richtextcode() {
    check::<RichTextCode>(r#"{"type": "code", "text": "test"}"#);
}
#[test]
fn richtextcustomemoji() {
    check::<RichTextCustomEmoji>(
        r#"{"type": "custom_emoji", "custom_emoji_id": "test", "alternative_text": "test"}"#,
    );
}
#[test]
fn richtextmathematicalexpression() {
    check::<RichTextMathematicalExpression>(
        r#"{"type": "mathematical_expression", "expression": "test"}"#,
    );
}
#[test]
fn richtexturl() {
    check::<RichTextUrl>(r#"{"type": "url", "text": "test", "url": "test"}"#);
}
#[test]
fn richtextemailaddress() {
    check::<RichTextEmailAddress>(
        r#"{"type": "email_address", "text": "test", "email_address": "test"}"#,
    );
}
#[test]
fn richtextphonenumber() {
    check::<RichTextPhoneNumber>(
        r#"{"type": "phone_number", "text": "test", "phone_number": "test"}"#,
    );
}
#[test]
fn richtextbankcardnumber() {
    check::<RichTextBankCardNumber>(
        r#"{"type": "bank_card_number", "text": "test", "bank_card_number": "test"}"#,
    );
}
#[test]
fn richtexttonaddress() {
    check::<RichTextTonAddress>(r#"{"type": "ton_address", "text": "test", "address": "test"}"#);
}
#[test]
fn richtextmention() {
    check::<RichTextMention>(r#"{"type": "mention", "text": "test", "username": "test"}"#);
}
#[test]
fn richtexthashtag() {
    check::<RichTextHashtag>(r#"{"type": "hashtag", "text": "test", "hashtag": "test"}"#);
}
#[test]
fn richtextcashtag() {
    check::<RichTextCashtag>(r#"{"type": "cashtag", "text": "test", "cashtag": "test"}"#);
}
#[test]
fn richtextbotcommand() {
    check::<RichTextBotCommand>(
        r#"{"type": "bot_command", "text": "test", "bot_command": "test"}"#,
    );
}
#[test]
fn richtextbutton() {
    check::<RichTextButton>(r#"{"type": "button", "button": {"text": "test"}}"#);
}
#[test]
fn richtextanchor() {
    check::<RichTextAnchor>(r#"{"type": "anchor", "name": "test"}"#);
}
#[test]
fn richtextanchorlink() {
    check::<RichTextAnchorLink>(
        r#"{"type": "anchor_link", "text": "test", "anchor_name": "test"}"#,
    );
}
#[test]
fn richtextreference() {
    check::<RichTextReference>(r#"{"type": "reference", "text": "test", "name": "test"}"#);
}
#[test]
fn richtextreferencelink() {
    check::<RichTextReferenceLink>(
        r#"{"type": "reference_link", "text": "test", "reference_name": "test"}"#,
    );
}
#[test]
fn richblockcaption() {
    check::<RichBlockCaption>(r#"{"text": "test"}"#);
}
#[test]
fn richblocktablecell() {
    check::<RichBlockTableCell>(r#"{"align": "test", "valign": "test"}"#);
}
#[test]
fn richblocklistitem() {
    check::<RichBlockListItem>(
        r#"{"label": "test", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
}
#[test]
fn richblock() {
    check::<RichBlock>(r#"{"type": "paragraph", "text": "test"}"#);
    check::<RichBlock>(r#"{"type": "heading", "text": "test", "size": 7}"#);
    check::<RichBlock>(r#"{"type": "pre", "text": "test"}"#);
    check::<RichBlock>(r#"{"type": "footer", "text": "test"}"#);
    check::<RichBlock>(r#"{"type": "divider"}"#);
    check::<RichBlock>(r#"{"type": "mathematical_expression", "expression": "test"}"#);
    check::<RichBlock>(r#"{"type": "anchor", "name": "test"}"#);
    check::<RichBlock>(
        r#"{"type": "list", "items": [{"label": "test", "blocks": [{"type": "paragraph", "text": "test"}]}]}"#,
    );
    check::<RichBlock>(
        r#"{"type": "blockquote", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
    check::<RichBlock>(
        r#"{"type": "expandable_blockquote", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
    check::<RichBlock>(r#"{"type": "pullquote", "text": "test"}"#);
    check::<RichBlock>(r#"{"type": "collage", "blocks": [{"type": "paragraph", "text": "test"}]}"#);
    check::<RichBlock>(
        r#"{"type": "slideshow", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
    check::<RichBlock>(r#"{"type": "table", "cells": [[{"align": "test", "valign": "test"}]]}"#);
    check::<RichBlock>(
        r#"{"type": "details", "summary": "test", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
    check::<RichBlock>(
        r#"{"type": "map", "location": {"latitude": 1.5, "longitude": 1.5}, "zoom": 7, "width": 7, "height": 7}"#,
    );
    check::<RichBlock>(r#"{"type": "buttons", "buttons": [{"text": "test"}]}"#);
    check::<RichBlock>(
        r#"{"type": "animation", "animation": {"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7, "duration": 7}}"#,
    );
    check::<RichBlock>(
        r#"{"type": "audio", "audio": {"file_id": "test", "file_unique_id": "test", "duration": 7}}"#,
    );
    check::<RichBlock>(
        r#"{"type": "document", "document": {"file_id": "test", "file_unique_id": "test"}}"#,
    );
    check::<RichBlock>(
        r#"{"type": "photo", "photo": [{"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7}]}"#,
    );
    check::<RichBlock>(
        r#"{"type": "video", "video": {"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7, "duration": 7}}"#,
    );
    check::<RichBlock>(
        r#"{"type": "voice_note", "voice_note": {"file_id": "test", "file_unique_id": "test", "duration": 7}}"#,
    );
    check::<RichBlock>(r#"{"type": "thinking", "text": "test"}"#);
}
#[test]
fn richblockparagraph() {
    check::<RichBlockParagraph>(r#"{"type": "paragraph", "text": "test"}"#);
}
#[test]
fn richblocksectionheading() {
    check::<RichBlockSectionHeading>(r#"{"type": "heading", "text": "test", "size": 7}"#);
}
#[test]
fn richblockpreformatted() {
    check::<RichBlockPreformatted>(r#"{"type": "pre", "text": "test"}"#);
}
#[test]
fn richblockfooter() {
    check::<RichBlockFooter>(r#"{"type": "footer", "text": "test"}"#);
}
#[test]
fn richblockdivider() {
    check::<RichBlockDivider>(r#"{"type": "divider"}"#);
}
#[test]
fn richblockmathematicalexpression() {
    check::<RichBlockMathematicalExpression>(
        r#"{"type": "mathematical_expression", "expression": "test"}"#,
    );
}
#[test]
fn richblockanchor() {
    check::<RichBlockAnchor>(r#"{"type": "anchor", "name": "test"}"#);
}
#[test]
fn richblocklist() {
    check::<RichBlockList>(
        r#"{"type": "list", "items": [{"label": "test", "blocks": [{"type": "paragraph", "text": "test"}]}]}"#,
    );
}
#[test]
fn richblockblockquotation() {
    check::<RichBlockBlockQuotation>(
        r#"{"type": "blockquote", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
}
#[test]
fn richblockexpandableblockquotation() {
    check::<RichBlockExpandableBlockQuotation>(
        r#"{"type": "expandable_blockquote", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
}
#[test]
fn richblockpullquotation() {
    check::<RichBlockPullQuotation>(r#"{"type": "pullquote", "text": "test"}"#);
}
#[test]
fn richblockcollage() {
    check::<RichBlockCollage>(
        r#"{"type": "collage", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
}
#[test]
fn richblockslideshow() {
    check::<RichBlockSlideshow>(
        r#"{"type": "slideshow", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
}
#[test]
fn richblocktable() {
    check::<RichBlockTable>(
        r#"{"type": "table", "cells": [[{"align": "test", "valign": "test"}]]}"#,
    );
}
#[test]
fn richblockdetails() {
    check::<RichBlockDetails>(
        r#"{"type": "details", "summary": "test", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
}
#[test]
fn richblockmap() {
    check::<RichBlockMap>(
        r#"{"type": "map", "location": {"latitude": 1.5, "longitude": 1.5}, "zoom": 7, "width": 7, "height": 7}"#,
    );
}
#[test]
fn richblockbuttons() {
    check::<RichBlockButtons>(r#"{"type": "buttons", "buttons": [{"text": "test"}]}"#);
}
#[test]
fn richblockanimation() {
    check::<RichBlockAnimation>(
        r#"{"type": "animation", "animation": {"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7, "duration": 7}}"#,
    );
}
#[test]
fn richblockaudio() {
    check::<RichBlockAudio>(
        r#"{"type": "audio", "audio": {"file_id": "test", "file_unique_id": "test", "duration": 7}}"#,
    );
}
#[test]
fn richblockdocument() {
    check::<RichBlockDocument>(
        r#"{"type": "document", "document": {"file_id": "test", "file_unique_id": "test"}}"#,
    );
}
#[test]
fn richblockphoto() {
    check::<RichBlockPhoto>(
        r#"{"type": "photo", "photo": [{"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7}]}"#,
    );
}
#[test]
fn richblockvideo() {
    check::<RichBlockVideo>(
        r#"{"type": "video", "video": {"file_id": "test", "file_unique_id": "test", "width": 7, "height": 7, "duration": 7}}"#,
    );
}
#[test]
fn richblockvoicenote() {
    check::<RichBlockVoiceNote>(
        r#"{"type": "voice_note", "voice_note": {"file_id": "test", "file_unique_id": "test", "duration": 7}}"#,
    );
}
#[test]
fn richblockthinking() {
    check::<RichBlockThinking>(r#"{"type": "thinking", "text": "test"}"#);
}
#[test]
fn inputrichblocklistitem() {
    check::<InputRichBlockListItem>(r#"{"blocks": [{"type": "paragraph", "text": "test"}]}"#);
}
#[test]
fn inputrichblock() {
    check::<InputRichBlock>(r#"{"type": "paragraph", "text": "test"}"#);
    check::<InputRichBlock>(r#"{"type": "heading", "text": "test", "size": 7}"#);
    check::<InputRichBlock>(r#"{"type": "pre", "text": "test"}"#);
    check::<InputRichBlock>(r#"{"type": "footer", "text": "test"}"#);
    check::<InputRichBlock>(r#"{"type": "divider"}"#);
    check::<InputRichBlock>(r#"{"type": "mathematical_expression", "expression": "test"}"#);
    check::<InputRichBlock>(r#"{"type": "anchor", "name": "test"}"#);
    check::<InputRichBlock>(
        r#"{"type": "list", "items": [{"blocks": [{"type": "paragraph", "text": "test"}]}]}"#,
    );
    check::<InputRichBlock>(
        r#"{"type": "blockquote", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
    check::<InputRichBlock>(
        r#"{"type": "expandable_blockquote", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
    check::<InputRichBlock>(r#"{"type": "pullquote", "text": "test"}"#);
    check::<InputRichBlock>(
        r#"{"type": "collage", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
    check::<InputRichBlock>(
        r#"{"type": "slideshow", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
    check::<InputRichBlock>(
        r#"{"type": "table", "cells": [[{"align": "test", "valign": "test"}]]}"#,
    );
    check::<InputRichBlock>(
        r#"{"type": "details", "summary": "test", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
    check::<InputRichBlock>(r#"{"type": "map", "location": {"latitude": 1.5, "longitude": 1.5}}"#);
    check::<InputRichBlock>(r#"{"type": "buttons", "buttons": [{"text": "test"}]}"#);
    check::<InputRichBlock>(
        r#"{"type": "animation", "animation": {"type": "animation", "media": "test"}}"#,
    );
    check::<InputRichBlock>(r#"{"type": "audio", "audio": {"type": "audio", "media": "test"}}"#);
    check::<InputRichBlock>(
        r#"{"type": "document", "document": {"type": "document", "media": "test"}}"#,
    );
    check::<InputRichBlock>(r#"{"type": "photo", "photo": {"type": "photo", "media": "test"}}"#);
    check::<InputRichBlock>(r#"{"type": "video", "video": {"type": "video", "media": "test"}}"#);
    check::<InputRichBlock>(
        r#"{"type": "voice_note", "voice_note": {"type": "test", "media": "test"}}"#,
    );
    check::<InputRichBlock>(r#"{"type": "thinking", "text": "test"}"#);
}
#[test]
fn inputrichblockparagraph() {
    check::<InputRichBlockParagraph>(r#"{"type": "paragraph", "text": "test"}"#);
}
#[test]
fn inputrichblocksectionheading() {
    check::<InputRichBlockSectionHeading>(r#"{"type": "heading", "text": "test", "size": 7}"#);
}
#[test]
fn inputrichblockpreformatted() {
    check::<InputRichBlockPreformatted>(r#"{"type": "pre", "text": "test"}"#);
}
#[test]
fn inputrichblockfooter() {
    check::<InputRichBlockFooter>(r#"{"type": "footer", "text": "test"}"#);
}
#[test]
fn inputrichblockdivider() {
    check::<InputRichBlockDivider>(r#"{"type": "divider"}"#);
}
#[test]
fn inputrichblockmathematicalexpression() {
    check::<InputRichBlockMathematicalExpression>(
        r#"{"type": "mathematical_expression", "expression": "test"}"#,
    );
}
#[test]
fn inputrichblockanchor() {
    check::<InputRichBlockAnchor>(r#"{"type": "anchor", "name": "test"}"#);
}
#[test]
fn inputrichblocklist() {
    check::<InputRichBlockList>(
        r#"{"type": "list", "items": [{"blocks": [{"type": "paragraph", "text": "test"}]}]}"#,
    );
}
#[test]
fn inputrichblockblockquotation() {
    check::<InputRichBlockBlockQuotation>(
        r#"{"type": "blockquote", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
}
#[test]
fn inputrichblockexpandableblockquotation() {
    check::<InputRichBlockExpandableBlockQuotation>(
        r#"{"type": "expandable_blockquote", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
}
#[test]
fn inputrichblockpullquotation() {
    check::<InputRichBlockPullQuotation>(r#"{"type": "pullquote", "text": "test"}"#);
}
#[test]
fn inputrichblockcollage() {
    check::<InputRichBlockCollage>(
        r#"{"type": "collage", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
}
#[test]
fn inputrichblockslideshow() {
    check::<InputRichBlockSlideshow>(
        r#"{"type": "slideshow", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
}
#[test]
fn inputrichblocktable() {
    check::<InputRichBlockTable>(
        r#"{"type": "table", "cells": [[{"align": "test", "valign": "test"}]]}"#,
    );
}
#[test]
fn inputrichblockdetails() {
    check::<InputRichBlockDetails>(
        r#"{"type": "details", "summary": "test", "blocks": [{"type": "paragraph", "text": "test"}]}"#,
    );
}
#[test]
fn inputrichblockmap() {
    check::<InputRichBlockMap>(
        r#"{"type": "map", "location": {"latitude": 1.5, "longitude": 1.5}}"#,
    );
}
#[test]
fn inputrichblockbuttons() {
    check::<InputRichBlockButtons>(r#"{"type": "buttons", "buttons": [{"text": "test"}]}"#);
}
#[test]
fn inputrichblockanimation() {
    check::<InputRichBlockAnimation>(
        r#"{"type": "animation", "animation": {"type": "animation", "media": "test"}}"#,
    );
}
#[test]
fn inputrichblockaudio() {
    check::<InputRichBlockAudio>(
        r#"{"type": "audio", "audio": {"type": "audio", "media": "test"}}"#,
    );
}
#[test]
fn inputrichblockdocument() {
    check::<InputRichBlockDocument>(
        r#"{"type": "document", "document": {"type": "document", "media": "test"}}"#,
    );
}
#[test]
fn inputrichblockphoto() {
    check::<InputRichBlockPhoto>(
        r#"{"type": "photo", "photo": {"type": "photo", "media": "test"}}"#,
    );
}
#[test]
fn inputrichblockvideo() {
    check::<InputRichBlockVideo>(
        r#"{"type": "video", "video": {"type": "video", "media": "test"}}"#,
    );
}
#[test]
fn inputrichblockvoicenote() {
    check::<InputRichBlockVoiceNote>(
        r#"{"type": "voice_note", "voice_note": {"type": "test", "media": "test"}}"#,
    );
}
#[test]
fn inputrichblockthinking() {
    check::<InputRichBlockThinking>(r#"{"type": "thinking", "text": "test"}"#);
}
