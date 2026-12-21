//! The bodies the API takes and the typed answers it gives. Unknown keys in an answer are ignored.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The body of `POST /v1/messages`: who, on which channel, and one kind of content.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SendMessage {
    /// A phone in E.164 or a WhatsApp `user_id` for WhatsApp, the `from` of the customer's message for Instagram.
    pub to: String,
    pub channel: String,
    /// The message's type: `text`, `template`, `image`, `voice`, `document`, `buttons`, `list` or `location`.
    /// Rust reserves `type`.
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Text::is_empty")]
    pub text: Text,
    #[serde(skip_serializing_if = "Template::is_empty")]
    pub template: Template,
    #[serde(skip_serializing_if = "Image::is_empty")]
    pub image: Image,
    #[serde(skip_serializing_if = "Voice::is_empty")]
    pub voice: Voice,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document: Option<Document>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buttons: Option<Buttons>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list: Option<List>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Text {
    pub body: String,
}

impl Text {
    pub fn is_empty(&self) -> bool {
        self.body.is_empty()
    }
}

/// An approved WhatsApp template. `Templates::list` fills every field. In a `SendMessage`, `name`, `language`
/// and `parameters` are what count.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Template {
    pub name: String,
    pub language: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}

impl Template {
    pub fn is_empty(&self) -> bool {
        self.name.is_empty()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Image {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub media_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub caption: String,
}

impl Image {
    pub fn is_empty(&self) -> bool {
        self.url.is_empty() && self.media_id.is_empty()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Voice {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub media_id: String,
}

impl Voice {
    pub fn is_empty(&self) -> bool {
        self.url.is_empty() && self.media_id.is_empty()
    }
}

/// A document, by public link or by an uploaded file's id, with the name the customer sees.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Document {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub media_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub filename: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub caption: String,
}

/// A reply button: the `id` you get back on a tap, and the `title` on the button, up to 20 characters.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ButtonOption {
    pub id: String,
    pub title: String,
}

/// A text with 1 to 3 reply buttons.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Buttons {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    pub body: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
    pub options: Vec<ButtonOption>,
}

/// A row of a list: the `id` you get back on a choice, a `title` up to 24 characters and a `description` up to 72.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListRow {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A titled group of a list's rows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListSection {
    pub title: String,
    pub rows: Vec<ListRow>,
}

/// A list that opens from its `button`, up to 10 rows in all. WhatsApp only.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct List {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    pub body: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
    pub button: String,
    pub sections: Vec<ListSection>,
}

/// A point on the map. WhatsApp only.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Location {
    pub latitude: f64,
    pub longitude: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

/// A text message for `Messages::send_text`. A missing channel means `auto`: the one the customer last wrote on.
#[derive(Clone, Debug, Default)]
pub struct SendText {
    pub to: String,
    pub body: String,
    pub channel: Option<String>,
}

/// An image by `url` or `media_id`. The caption is optional. A missing channel means `auto`.
#[derive(Clone, Debug, Default)]
pub struct SendImage {
    pub to: String,
    pub url: Option<String>,
    pub media_id: Option<String>,
    pub caption: Option<String>,
    pub channel: Option<String>,
}

/// A video by `url` or `media_id`. The caption is optional. A missing channel means `auto`.
#[derive(Clone, Debug, Default)]
pub struct SendVideo {
    pub to: String,
    pub url: Option<String>,
    pub media_id: Option<String>,
    pub caption: Option<String>,
    pub channel: Option<String>,
}

/// An audio file by `url` or `media_id`. A missing channel means `auto`.
#[derive(Clone, Debug, Default)]
pub struct SendAudio {
    pub to: String,
    pub url: Option<String>,
    pub media_id: Option<String>,
    pub channel: Option<String>,
}

/// A voice message by `url` or `media_id`. A missing channel means `auto`.
#[derive(Clone, Debug, Default)]
pub struct SendVoice {
    pub to: String,
    pub url: Option<String>,
    pub media_id: Option<String>,
    pub channel: Option<String>,
}

/// A document by `url` or `media_id`, with the `filename` the customer sees. The caption is optional. A missing
/// channel means `auto`.
#[derive(Clone, Debug, Default)]
pub struct SendDocument {
    pub to: String,
    pub url: Option<String>,
    pub media_id: Option<String>,
    pub filename: Option<String>,
    pub caption: Option<String>,
    pub channel: Option<String>,
}

/// A text with 1 to 3 reply buttons. A tap comes back as `button_reply`. A missing channel means `auto`.
#[derive(Clone, Debug, Default)]
pub struct SendButtons {
    pub to: String,
    pub header: Option<String>,
    pub body: String,
    pub footer: Option<String>,
    pub options: Vec<ButtonOption>,
    pub channel: Option<String>,
}

/// A list to choose from. A choice comes back as `list_reply`. A missing channel means `auto`.
#[derive(Clone, Debug, Default)]
pub struct SendList {
    pub to: String,
    pub header: Option<String>,
    pub body: String,
    pub footer: Option<String>,
    pub button: String,
    pub sections: Vec<ListSection>,
    pub channel: Option<String>,
}

/// A point on the map, with an optional name and address. A missing channel means `auto`.
#[derive(Clone, Debug, Default)]
pub struct SendLocation {
    pub to: String,
    pub latitude: f64,
    pub longitude: f64,
    pub name: Option<String>,
    pub address: Option<String>,
    pub channel: Option<String>,
}

/// The values for a template's placeholders: a list for positional ones, a map for named ones.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum TemplateParameters {
    List(Vec<String>),
    Map(BTreeMap<String, String>),
}

impl From<Vec<String>> for TemplateParameters {
    fn from(list: Vec<String>) -> Self {
        Self::List(list)
    }
}

impl From<Vec<&str>> for TemplateParameters {
    fn from(list: Vec<&str>) -> Self {
        Self::List(list.into_iter().map(String::from).collect())
    }
}

impl From<BTreeMap<String, String>> for TemplateParameters {
    fn from(map: BTreeMap<String, String>) -> Self {
        Self::Map(map)
    }
}

/// A template send for `Templates::send`. A missing channel means `whatsapp`.
#[derive(Clone, Debug, Default)]
pub struct SendTemplate {
    pub to: String,
    pub language: String,
    pub parameters: Option<TemplateParameters>,
    pub channel: Option<String>,
}

/// A file to upload. The channel defaults to `whatsapp`, the filename to `file`,
/// the content type to `application/octet-stream`.
#[derive(Clone, Debug, Default)]
pub struct Upload {
    pub filename: Option<String>,
    pub content_type: Option<String>,
    pub channel: Option<String>,
}

/// A made-up customer's message for `TestCalls::inbound`. `text` is the body.
#[derive(Clone, Debug, Default)]
pub struct Inbound {
    /// A phone in E.164 or a WhatsApp `user_id` such as `KZ.13491208655302741918`.
    pub from: String,
    pub text: String,
    pub name: Option<String>,
    /// `text`, `voice`, `audio`, `image`, `video`, `document`, `location`, `button_reply` or `list_reply`. Rust
    /// reserves `type`.
    pub kind: Option<String>,
    pub caption: Option<String>,
    pub location: Option<Location>,
    /// Answers the last buttons the test key sent the number.
    pub button_reply: Option<ButtonOption>,
    /// Answers the last list the test key sent the number.
    pub list_reply: Option<ListRow>,
    /// Makes a text an answer to an Instagram story.
    pub reply_to: Option<ReplyTo>,
}

/// A made-up customer's reaction for `TestCalls::reaction`. Leave `emoji` out to take a reaction back.
#[derive(Clone, Debug, Default)]
pub struct TestReaction {
    pub from: String,
    /// The `id` of the message reacted to, one the customer wrote or one you sent.
    pub message_id: String,
    pub emoji: Option<String>,
    /// `added`, or `removed` to take the reaction back. `added` when left out.
    pub action: Option<String>,
}

/// A made-up customer's edit of a text they wrote, for `TestCalls::edit`.
#[derive(Clone, Debug, Default)]
pub struct TestEdit {
    pub from: String,
    /// The `id` of the text message to edit.
    pub message_id: String,
    pub text: String,
}

/// Filters for `Contacts::list`. A field left `None` is not sent.
#[derive(Clone, Debug, Default)]
pub struct ListContacts {
    /// Only the contact with this phone, in E.164 such as `+77011234567`.
    pub phone: Option<String>,
    /// How many contacts to return, 1 to 100. The API's default is 20.
    pub limit: Option<u32>,
    /// The `id` of the last contact on the previous page.
    pub after: Option<String>,
}

/// Paging for `Contacts::list_messages`. A field left `None` is not sent.
#[derive(Clone, Debug, Default)]
pub struct ListMessages {
    /// How many messages to return, 1 to 100. The API's default is 20.
    pub limit: Option<u32>,
    /// The `id` of the last message on the previous page.
    pub after: Option<String>,
}

/// An uploaded file, ready to send by its `id`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Media {
    pub id: String,
    pub channel: String,
    pub mime_type: String,
    pub size: u64,
    pub expires_at: String,
}

/// A contact's consent state after granting or withdrawing it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Consent {
    pub phone: String,
    pub contact_id: String,
    pub channel: String,
    pub granted: bool,
    pub recorded_at: String,
}

/// The customer message a test call wrote.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct InboundMessage {
    pub id: String,
    pub contact_id: String,
    /// Empty for a WhatsApp customer whose number Meta does not show: answer them by `user_id`.
    #[serde(deserialize_with = "null_as_default")]
    pub from: String,
    /// A WhatsApp customer's user ID from Meta, which `to` takes in place of a number. `None` on other channels and when
    /// Meta sent none.
    pub user_id: Option<String>,
    /// The customer's username without the @, `None` when they have none.
    pub username: Option<String>,
    #[serde(deserialize_with = "null_as_default")]
    pub name: String,
    pub channel: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub text: Option<Text>,
    /// A customer's file, as `kind` says: `voice`, `audio`, `image`, `video` or `document`.
    pub voice: Option<InboundMedia>,
    pub audio: Option<InboundMedia>,
    pub image: Option<InboundMedia>,
    pub video: Option<InboundMedia>,
    pub document: Option<InboundMedia>,
    /// A place the customer shared.
    pub location: Option<InboundLocation>,
    /// A tap on your buttons or a template's.
    pub button_reply: Option<ButtonReply>,
    /// A choice in your list.
    pub list_reply: Option<ListReply>,
    pub received_at: String,
    pub free_text_until: Option<String>,
    /// The Instagram story the message answers, `None` when it answers none.
    pub reply_to: Option<ReplyTo>,
    /// When the customer last edited the message, `None` when they never did. `text` then holds the new text.
    pub edited_at: Option<String>,
}

/// What a message answers that is not a message of yours: an Instagram story, with `kind` `story`. The `url` expires
/// and is `None` when Meta sent none, so save what you need from the story when the message arrives.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReplyTo {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: String,
    pub url: Option<String>,
}

/// A customer's reaction to a message, from a `message.reaction` event or a test call. `message_id` is `None` when the
/// message is not one Airbox has. `emoji` is empty when `action` is `removed`. `channel` is `whatsapp`, `instagram` or
/// `simulator`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Reaction {
    pub message_id: Option<String>,
    pub contact_id: String,
    pub from: Option<String>,
    pub user_id: Option<String>,
    pub username: Option<String>,
    pub channel: String,
    pub emoji: String,
    /// `added` or `removed`.
    pub action: String,
    pub reacted_at: String,
}

/// A customer's edit of a message, from a `message.edited` event or a test call. `id` is the edited message's id and
/// `edit_count` counts its edits, this one included.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Edit {
    pub id: String,
    pub contact_id: String,
    pub from: Option<String>,
    pub user_id: Option<String>,
    pub username: Option<String>,
    pub channel: String,
    pub text: String,
    pub edit_count: u32,
    pub edited_at: String,
}

/// A place a customer shared. `name`, `address` and `url` are `None` when WhatsApp gives none.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct InboundLocation {
    pub latitude: f64,
    pub longitude: f64,
    pub name: Option<String>,
    pub address: Option<String>,
    pub url: Option<String>,
}

/// A tap on a button. `reply_to` is the message it answers, `None` when that did not go through Airbox.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ButtonReply {
    pub id: String,
    pub title: String,
    pub reply_to: Option<String>,
}

/// A choice in a list. `reply_to` is the list it answers.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ListReply {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub reply_to: Option<String>,
}

fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

/// A file a customer sent. Download it with `MediaFiles::download` and `media_id` before `expires_at`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct InboundMedia {
    pub media_id: Option<String>,
    pub mime_type: Option<String>,
    pub sha256: Option<String>,
    pub expires_at: Option<String>,
    pub caption: Option<String>,
    /// A document's name as the customer sent it, `None` on Instagram.
    pub filename: Option<String>,
}

/// A message you sent, with its status. The content sits under the field `kind` names.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Message {
    pub id: String,
    pub to: Option<String>,
    /// The customer's WhatsApp user ID from Meta, `None` on other channels and when Meta sent none.
    pub user_id: Option<String>,
    /// The customer's username without the @, `None` when they have none.
    pub username: Option<String>,
    pub contact_id: Option<String>,
    pub channel: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub text: Option<Text>,
    pub template: Option<Template>,
    pub image: Option<Image>,
    pub video: Option<Image>,
    pub audio: Option<Voice>,
    pub voice: Option<Voice>,
    pub document: Option<Document>,
    pub buttons: Option<Buttons>,
    pub list: Option<List>,
    pub location: Option<Location>,
    /// `queued`, `sent`, `delivered`, `read`, `failed` or `refused`.
    pub status: String,
    pub error: Option<MessageError>,
    pub sent_by: String,
    pub created_at: String,
    pub sent_at: Option<String>,
    pub delivered_at: Option<String>,
    pub read_at: Option<String>,
}

/// Why a message failed or was refused.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct MessageError {
    pub code: String,
    pub message: String,
}

/// One of your channels with its status, limits and rules.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Channel {
    pub channel: String,
    /// `connected`, `pending`, `disconnected` or `not_connected`.
    pub status: String,
    /// Why a `disconnected` channel was cut: `client_disconnected`, `phone_inactive`, `phone_changed`,
    /// `number_reregistered`, `account_deleted`, `disabled`, `access_revoked` or `other`. `None` for any other
    /// status. More may come.
    pub disconnect_reason: Option<String>,
    pub sends_to: Option<String>,
    pub account: Option<ChannelAccount>,
    pub quality: Option<String>,
    pub limits: Option<ChannelLimits>,
    /// Meta's verdict on a WhatsApp number, `None` on other channels.
    pub health: Option<ChannelHealth>,
    pub rules: Option<ChannelRules>,
    pub alerts: Vec<serde_json::Value>,
    pub whatsapp: Option<ChannelWhatsApp>,
}

/// The account behind a channel.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChannelAccount {
    pub address: String,
    pub name: Option<String>,
    pub url: Option<String>,
}

/// A channel's sending limits. A limit that is not known yet is `None`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChannelLimits {
    pub new_customers_per_day: Option<u64>,
    pub new_customers_last_24h: Option<u64>,
    pub messages_per_second: Option<u64>,
}

/// Meta's verdict on a WhatsApp number: whether it can send, and why not.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChannelHealth {
    /// `available`, `limited` or `blocked`, `None` until Meta is first asked.
    pub status: Option<String>,
    /// What blocks comes first. Empty when all is well.
    pub reasons: Vec<ChannelHealthReason>,
    pub name_status: Option<String>,
    pub checked_at: Option<String>,
    /// The month's free replies, `None` until Meta has sent the month's figures.
    pub free_replies: Option<ChannelFreeReplies>,
}

/// A WhatsApp number's free replies for the month, as Meta counted them.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChannelFreeReplies {
    /// The replies the number has sent this month, as Meta counted them at `as_of`.
    pub used: u64,
    /// The replies a month Meta lets through free for each number.
    pub limit: u64,
    /// The month counted, `YYYY-MM`.
    pub month: String,
    /// The day (`YYYY-MM-DD`) the free replies run out at the pace of the last 7 full days. `None` when they last the month, are gone already or there is no pace to go by.
    pub runs_out_on: Option<String>,
    /// When Meta's figures were last fetched. Replies since then are not counted.
    pub as_of: Option<String>,
}

/// One reason a number sends with limits or not at all.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChannelHealthReason {
    /// `number`, `account`, `business` or `app`.
    pub part: String,
    /// `limited` or `blocked`.
    pub status: String,
    /// `payment_failed`, `display_name_not_approved` or `business_not_verified` when Airbox knows it. More may come.
    pub cause: Option<String>,
}

/// What a channel allows.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChannelRules {
    pub free_text_window_hours: u64,
    pub templates: bool,
    /// The values of `type` the channel takes. Another gets `type_unsupported`.
    pub types: Vec<String>,
    pub receipts: Vec<String>,
}

/// The WhatsApp-only facts of a channel.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChannelWhatsApp {
    pub shared_with_phone_app: bool,
}

/// A customer of yours, with their channel and consent state.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Contact {
    pub id: String,
    pub name: String,
    /// `None` for a customer known only on Instagram or by a WhatsApp `user_id`.
    pub phone: Option<String>,
    /// Their WhatsApp user ID from Meta, which `to` takes in place of a number. `None` when Meta sent none.
    pub user_id: Option<String>,
    /// Their username without the @, `None` when they have none.
    pub username: Option<String>,
    pub instagram_id: Option<String>,
    /// The channel the customer last wrote on: `whatsapp`, `instagram` or `simulator`.
    pub channel: Option<String>,
    pub free_text_until: Option<String>,
    pub consent: bool,
    pub opted_out: bool,
    pub last_message_at: Option<String>,
    pub created_at: String,
}

/// One page of contacts. `has_more` is true when another page follows, read it with `after`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ContactPage {
    pub data: Vec<Contact>,
    pub has_more: bool,
}

/// One message of a conversation, in either direction. `direction` is `inbound` or `outbound`.
/// An inbound message fills `from`, `name`, `received_at` and `free_text_until`. An outbound one
/// fills `to`, `status`, `error`, `sent_by` and the time stamps. The content sits under the field `kind` names.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ConversationMessage {
    pub direction: String,
    pub id: String,
    pub contact_id: String,
    pub channel: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub text: Option<Text>,
    pub template: Option<Template>,
    pub image: Option<Image>,
    pub video: Option<Image>,
    pub audio: Option<Voice>,
    pub voice: Option<Voice>,
    pub document: Option<Document>,
    pub buttons: Option<Buttons>,
    pub list: Option<List>,
    pub location: Option<InboundLocation>,
    pub button_reply: Option<ButtonReply>,
    pub list_reply: Option<ListReply>,

    #[serde(deserialize_with = "null_as_default")]
    pub from: String,
    pub user_id: Option<String>,
    pub username: Option<String>,
    #[serde(deserialize_with = "null_as_default")]
    pub name: String,
    pub received_at: String,
    pub free_text_until: Option<String>,
    pub reply_to: Option<ReplyTo>,
    pub edited_at: Option<String>,

    #[serde(deserialize_with = "null_as_default")]
    pub to: String,
    pub status: String,
    pub error: Option<serde_json::Value>,
    pub sent_by: String,
    pub created_at: String,
    pub sent_at: Option<String>,
    pub delivered_at: Option<String>,
    pub read_at: Option<String>,
}

/// One page of a conversation, newest first. `has_more` is true when older messages remain.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ConversationPage {
    pub data: Vec<ConversationMessage>,
    pub has_more: bool,
}

/// The new number's profile for a connect link. Meta takes `display_name`, `category` and `description` together, so
/// send all three or none.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ConnectLinkPhone {
    /// The number's name in WhatsApp, up to 75 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// One of `APPAREL`, `AUTO`, `BEAUTY`, `EDU`, `ENTERTAIN`, `EVENT_PLAN`, `FINANCE`, `GOVT`, `GROCERY`, `HEALTH`,
    /// `HOTEL`, `NONPROFIT`, `OTHER`, `PROF_SERVICES`, `RESTAURANT`, `RETAIL` or `TRAVEL`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// What the business does, up to 512 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// The business details Meta's signup fills in for the client.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ConnectLinkBusiness {
    /// The Meta business portfolio's id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The business's name, up to 75 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The business's e-mail, up to 128 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// The business's website, up to 256 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
    /// A country code such as `KZ`, or `auto`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    /// The business's phone, up to 32 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
}

/// The body of `POST /v1/connect_link`. Everything is optional.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ConnectLinkParams {
    /// The page's language, `ru` or `en`. The workspace owner's language when left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<ConnectLinkPhone>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub business: Option<ConnectLinkBusiness>,
}

/// A connect link: the page to send your client to. It works for 7 days, once for each channel.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ConnectLink {
    pub url: String,
    pub expires_at: String,
    /// The channels the client has connected through it so far: `whatsapp` and `instagram`.
    pub connected_channels: Vec<String>,
    pub created_at: String,
}

/// One step to go live.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct GoLiveStep {
    /// One of `claim`, `webhook`, `live_key`, `channel`, `first_message` or `payment`.
    pub step: String,
    /// Who does it: `agent` or `person`.
    pub by: String,
    pub done: bool,
    pub title: String,
    pub description: String,
    /// The page of the docs about it.
    pub page: String,
    /// Where a person does it, `None` when there is no such page.
    pub url: Option<String>,
    /// The API call that does it, `None` when there is none.
    pub endpoint: Option<String>,
}

/// A workspace's id and name.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct WorkspaceRef {
    pub id: String,
    pub name: String,
}

/// The workspace of the key, from `GET /v1/workspace`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct CurrentWorkspace {
    pub workspace: WorkspaceRef,
    /// Who claims the workspace, `None` when nobody has to.
    pub claim_by: Option<String>,
    pub live: bool,
    /// The steps to go live, done or not.
    pub to_go_live: Vec<GoLiveStep>,
}

/// The account behind an account key.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub created_at: String,
    /// How many workspaces the account has.
    pub workspaces: u64,
    pub webhook: AccountWebhook,
    /// The wallet balance. `None` while the wallet is off.
    pub balance: Option<AccountBalance>,
}

/// The wallet balance of an account. `amount` is in the currency's minor units.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct AccountBalance {
    pub amount: i64,
    pub currency: String,
}

/// The account's webhook. `url` is `None` when none is set.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct AccountWebhook {
    pub url: Option<String>,
    pub events: Vec<String>,
}

/// A workspace of the account, with its go-live steps.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct WorkspaceState {
    pub id: String,
    pub name: String,
    pub live: bool,
    pub to_go_live: Vec<GoLiveStep>,
}

/// A workspace of the account with its channels.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct WorkspaceDetail {
    pub id: String,
    pub name: String,
    pub live: bool,
    pub to_go_live: Vec<GoLiveStep>,
    pub channels: Vec<Channel>,
}

/// A key made with a workspace. The secret is in `key`, shown once.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct NewWorkspaceKey {
    pub id: String,
    pub name: String,
    /// `live` or `test`.
    pub mode: String,
    /// The secret, `abx_live_` or `abx_test_`. Save it, the API shows it once.
    pub key: String,
    pub created_at: String,
}

/// The two keys of a new workspace.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct NewWorkspaceKeys {
    pub live: NewWorkspaceKey,
    pub test: NewWorkspaceKey,
}

/// A workspace just made. `keys` holds its live and test key once, in the first answer, and is `None` in an
/// idempotent replay of the call, so save them from the first answer.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct CreatedWorkspace {
    pub id: String,
    pub name: String,
    pub live: bool,
    pub to_go_live: Vec<GoLiveStep>,
    pub keys: Option<NewWorkspaceKeys>,
}
