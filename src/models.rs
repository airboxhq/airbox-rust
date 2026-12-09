//! The bodies the API takes and the typed answers it gives. Unknown keys in an answer are ignored.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The body of `POST /v1/messages`: who, on which channel, and one kind of content.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SendMessage {
    pub to: String,
    pub channel: String,
    /// The message's type: `text`, `template`, `image` or `voice`. Rust reserves `type`.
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
    pub from: String,
    pub text: String,
    pub name: Option<String>,
    /// `text`, `voice`, `audio`, `image` or `video`. Rust reserves `type`.
    pub kind: Option<String>,
    pub caption: Option<String>,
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
    #[serde(deserialize_with = "null_as_default")]
    pub from: String,
    #[serde(deserialize_with = "null_as_default")]
    pub name: String,
    pub channel: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub text: Option<Text>,
    /// A customer's file, as `kind` says: `voice`, `audio`, `image` or `video`.
    pub voice: Option<InboundMedia>,
    pub audio: Option<InboundMedia>,
    pub image: Option<InboundMedia>,
    pub video: Option<InboundMedia>,
    pub received_at: String,
    pub free_text_until: Option<String>,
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
}

/// A message you sent, with its status. The content sits under `text`, `template`, `image`, `video`, `audio`
/// or `voice`, as `kind` says.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Message {
    pub id: String,
    pub to: Option<String>,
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
}

/// One reason a number sends with limits or not at all.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChannelHealthReason {
    /// `number`, `account`, `business` or `app`.
    pub part: String,
    /// `limited` or `blocked`.
    pub status: String,
    /// `payment_failed` or `display_name_not_approved` when Airbox knows it. More may come.
    pub cause: Option<String>,
}

/// What a channel allows.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChannelRules {
    pub free_text_window_hours: u64,
    pub templates: bool,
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
    pub phone: Option<String>,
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
/// fills `to`, `status`, `error`, `sent_by` and the time stamps. The content sits under `text`,
/// `template`, `image`, `video`, `audio` or `voice`, as `kind` says.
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

    pub from: String,
    pub name: String,
    pub received_at: String,
    pub free_text_until: Option<String>,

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
