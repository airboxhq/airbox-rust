//! Verify the events Airbox sends to your webhook address, and read them typed.
//!
//! ```no_run
//! use airboxhq::webhooks::{self, WebhookEvent};
//!
//! # fn run(body: &[u8], headers: &reqwest::header::HeaderMap) -> Result<(), webhooks::WebhookError> {
//! let secret = std::env::var("AIRBOX_WEBHOOK_SECRET").ok();
//! match webhooks::verify(body, headers, secret.as_deref())? {
//!     WebhookEvent::MessageReceived(event) => println!("from {}", event.data.from),
//!     other => println!("{}", other.kind()),
//! }
//! # Ok(())
//! # }
//! ```

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use hmac::{Hmac, Mac};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;
use sha2::Sha256;

use crate::models::{Channel, Edit, InboundMessage, Message, Reaction};

/// How far the `webhook-timestamp` may sit from your clock, in either direction.
pub const DEFAULT_TOLERANCE: Duration = Duration::from_secs(300);

/// An event that is not from Airbox or not fresh, or a secret that is not set up right.
#[derive(Debug)]
pub enum WebhookError {
    /// The signing secret is missing or is not a `whsec_` secret. It is your setup, so answer 500.
    Secret(String),
    /// A `webhook-id`, `webhook-timestamp` or `webhook-signature` header is missing or empty.
    MissingHeaders,
    /// The `webhook-timestamp` is not all digits.
    BadTimestamp,
    /// The `webhook-timestamp` is more than the tolerance from now.
    Stale,
    /// No `v1` signature matches the body.
    NoMatchingSignature,
    /// The signature matches but the body is not an Airbox event.
    Body(serde_json::Error),
}

impl WebhookError {
    /// True for every case but a bad secret: answer 400 on it.
    pub fn is_refusal(&self) -> bool {
        !matches!(self, WebhookError::Secret(_))
    }
}

impl std::fmt::Display for WebhookError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WebhookError::Secret(message) => write!(f, "{message}"),
            WebhookError::MissingHeaders => {
                write!(f, "webhook verification failed: missing webhook headers")
            }
            WebhookError::BadTimestamp => {
                write!(
                    f,
                    "webhook verification failed: malformed webhook-timestamp"
                )
            }
            WebhookError::Stale => {
                write!(
                    f,
                    "webhook verification failed: webhook-timestamp is outside the tolerance"
                )
            }
            WebhookError::NoMatchingSignature => {
                write!(f, "webhook verification failed: no signature matches")
            }
            WebhookError::Body(error) => {
                write!(
                    f,
                    "webhook verification failed: the body is not an Airbox event ({error})"
                )
            }
        }
    }
}

impl std::error::Error for WebhookError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            WebhookError::Body(error) => Some(error),
            _ => None,
        }
    }
}

/// The workspace an event belongs to.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Workspace {
    pub id: String,
    pub name: String,
}

/// Whether an event is test or live, so one address can hear both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// From the simulator, or the test event.
    Test,
    /// From a real channel.
    Live,
}

/// The data of a `webhook.test` event.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct WebhookTest {
    pub message: String,
}

/// An event with its envelope: its id, test or live, when it happened, the workspace and the typed `data`. `id` is the
/// `webhook-id` header, the same on every retry, so skip an id you have handled. `mode` is `None` on events sent before
/// 12 December 2026.
#[derive(Clone, Debug)]
pub struct Event<T> {
    pub id: String,
    pub mode: Option<Mode>,
    pub timestamp: String,
    pub workspace: Workspace,
    pub data: T,
}

/// An event of a type this SDK does not know yet, with its raw `data`. A new event never breaks a receiver.
#[derive(Clone, Debug)]
pub struct UnknownEvent {
    pub id: String,
    pub kind: String,
    pub mode: Option<Mode>,
    pub timestamp: String,
    pub workspace: Workspace,
    pub data: Value,
}

/// A verified event, one variant per `type`.
#[derive(Clone, Debug)]
pub enum WebhookEvent {
    /// `message.received`: a customer wrote to you.
    MessageReceived(Event<InboundMessage>),
    /// `message.reaction`: a customer reacted to a message, or took the reaction back.
    MessageReaction(Event<Reaction>),
    /// `message.edited`: a customer edited a message.
    MessageEdited(Event<Edit>),
    /// `message.status`: a message you sent moved on, for example to `delivered`.
    MessageStatus(Event<Message>),
    /// `message.refused`: a message you sent was refused, and `error` says why.
    MessageRefused(Event<Message>),
    /// `channel.updated`: a channel changed, for example it was disconnected.
    ChannelUpdated(Event<Channel>),
    /// `webhook.test`: sent when you test the address.
    WebhookTest(Event<WebhookTest>),
    /// Any other `type`.
    Unknown(UnknownEvent),
}

impl WebhookEvent {
    /// The event's `webhook-id` header, the same on every retry, so skip an id you have handled.
    pub fn id(&self) -> &str {
        match self {
            WebhookEvent::MessageReceived(event) => &event.id,
            WebhookEvent::MessageReaction(event) => &event.id,
            WebhookEvent::MessageEdited(event) => &event.id,
            WebhookEvent::MessageStatus(event) | WebhookEvent::MessageRefused(event) => &event.id,
            WebhookEvent::ChannelUpdated(event) => &event.id,
            WebhookEvent::WebhookTest(event) => &event.id,
            WebhookEvent::Unknown(event) => &event.id,
        }
    }

    /// The event's `type`, such as `message.received`.
    pub fn kind(&self) -> &str {
        match self {
            WebhookEvent::MessageReceived(_) => "message.received",
            WebhookEvent::MessageReaction(_) => "message.reaction",
            WebhookEvent::MessageEdited(_) => "message.edited",
            WebhookEvent::MessageStatus(_) => "message.status",
            WebhookEvent::MessageRefused(_) => "message.refused",
            WebhookEvent::ChannelUpdated(_) => "channel.updated",
            WebhookEvent::WebhookTest(_) => "webhook.test",
            WebhookEvent::Unknown(event) => &event.kind,
        }
    }

    /// Whether the event is test or live.
    pub fn mode(&self) -> Option<Mode> {
        match self {
            WebhookEvent::MessageReceived(event) => event.mode,
            WebhookEvent::MessageReaction(event) => event.mode,
            WebhookEvent::MessageEdited(event) => event.mode,
            WebhookEvent::MessageStatus(event) | WebhookEvent::MessageRefused(event) => event.mode,
            WebhookEvent::ChannelUpdated(event) => event.mode,
            WebhookEvent::WebhookTest(event) => event.mode,
            WebhookEvent::Unknown(event) => event.mode,
        }
    }

    /// The workspace the event belongs to.
    pub fn workspace(&self) -> &Workspace {
        match self {
            WebhookEvent::MessageReceived(event) => &event.workspace,
            WebhookEvent::MessageReaction(event) => &event.workspace,
            WebhookEvent::MessageEdited(event) => &event.workspace,
            WebhookEvent::MessageStatus(event) | WebhookEvent::MessageRefused(event) => {
                &event.workspace
            }
            WebhookEvent::ChannelUpdated(event) => &event.workspace,
            WebhookEvent::WebhookTest(event) => &event.workspace,
            WebhookEvent::Unknown(event) => &event.workspace,
        }
    }
}

/// The client's `webhooks()` accessor.
#[derive(Clone, Copy, Debug)]
pub struct Webhooks;

impl Webhooks {
    /// Checks an event and returns it typed. See `verify`.
    pub fn verify<I, K, V>(
        &self,
        payload: &[u8],
        headers: I,
        secret: Option<&str>,
    ) -> Result<WebhookEvent, WebhookError>
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: AsRef<[u8]>,
    {
        verify(payload, headers, secret)
    }
}

/// Checks the signature and the age of an event and returns it typed, with a tolerance of 5 minutes.
///
/// `payload` is the raw request body exactly as received, never re-encoded JSON. `headers` is any iterator of
/// name and value pairs, such as a `reqwest::header::HeaderMap`, a `&HashMap<String, String>` or an array of
/// `(&str, &str)`. Names are matched without regard to case. `secret` is the signing secret that starts with
/// `whsec_`, and `None` reads `AIRBOX_WEBHOOK_SECRET`.
pub fn verify<I, K, V>(
    payload: &[u8],
    headers: I,
    secret: Option<&str>,
) -> Result<WebhookEvent, WebhookError>
where
    I: IntoIterator<Item = (K, V)>,
    K: AsRef<str>,
    V: AsRef<[u8]>,
{
    verify_with_tolerance(payload, headers, secret, DEFAULT_TOLERANCE)
}

/// Like `verify`, with your own tolerance for the `webhook-timestamp`.
pub fn verify_with_tolerance<I, K, V>(
    payload: &[u8],
    headers: I,
    secret: Option<&str>,
    tolerance: Duration,
) -> Result<WebhookEvent, WebhookError>
where
    I: IntoIterator<Item = (K, V)>,
    K: AsRef<str>,
    V: AsRef<[u8]>,
{
    let key = key(secret)?;

    let mut id = String::new();
    let mut timestamp = String::new();
    let mut signatures = String::new();
    for (name, value) in headers {
        let target = match name.as_ref().to_ascii_lowercase().as_str() {
            "webhook-id" => &mut id,
            "webhook-timestamp" => &mut timestamp,
            "webhook-signature" => &mut signatures,
            _ => continue,
        };
        if !target.is_empty() {
            target.push(' ');
        }
        target.push_str(String::from_utf8_lossy(value.as_ref()).trim());
    }

    if id.is_empty() || timestamp.is_empty() || signatures.is_empty() {
        return Err(WebhookError::MissingHeaders);
    }
    if !timestamp.bytes().all(|b| b.is_ascii_digit()) {
        return Err(WebhookError::BadTimestamp);
    }
    let sent: u64 = timestamp.parse().map_err(|_| WebhookError::BadTimestamp)?;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if now.abs_diff(sent) > tolerance.as_secs() {
        return Err(WebhookError::Stale);
    }

    let mut matched = false;
    for candidate in signatures.split_whitespace() {
        let Some(("v1", encoded)) = candidate.split_once(',') else {
            continue;
        };
        let Ok(signature) = STANDARD.decode(encoded) else {
            continue;
        };
        let mut mac = Hmac::<Sha256>::new_from_slice(&key).expect("HMAC takes a key of any size");
        mac.update(id.as_bytes());
        mac.update(b".");
        mac.update(timestamp.as_bytes());
        mac.update(b".");
        mac.update(payload);
        if mac.verify_slice(&signature).is_ok() {
            matched = true;
        }
    }
    if !matched {
        return Err(WebhookError::NoMatchingSignature);
    }

    parse(id, payload)
}

fn key(secret: Option<&str>) -> Result<Vec<u8>, WebhookError> {
    let secret = secret
        .map(str::to_string)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            std::env::var("AIRBOX_WEBHOOK_SECRET")
                .ok()
                .filter(|s| !s.is_empty())
        })
        .ok_or_else(|| {
            WebhookError::Secret(
                "Pass the signing secret of your webhook or set AIRBOX_WEBHOOK_SECRET, it starts with whsec_."
                    .to_string(),
            )
        })?;

    let encoded = secret.strip_prefix("whsec_").unwrap_or(&secret);

    match STANDARD.decode(encoded) {
        Ok(key) if !key.is_empty() => Ok(key),
        _ => Err(WebhookError::Secret(
            "The webhook secret is not a valid signing secret. Copy it again from the Airbox area, it starts with whsec_."
                .to_string(),
        )),
    }
}

#[derive(Deserialize)]
struct Envelope {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default, deserialize_with = "mode")]
    mode: Option<Mode>,
    #[serde(default)]
    timestamp: String,
    #[serde(default)]
    workspace: Workspace,
    #[serde(default)]
    data: Value,
}

/// A mode this version does not know reads as `None`, so it never refuses an event.
fn mode<'de, D>(deserializer: D) -> Result<Option<Mode>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(match Option::<String>::deserialize(deserializer)?.as_deref() {
        Some("test") => Some(Mode::Test),
        Some("live") => Some(Mode::Live),
        _ => None,
    })
}

fn parse(id: String, payload: &[u8]) -> Result<WebhookEvent, WebhookError> {
    let envelope: Envelope = serde_json::from_slice(payload).map_err(WebhookError::Body)?;
    let Envelope {
        kind,
        mode,
        timestamp,
        workspace,
        data,
    } = envelope;

    fn event<T: DeserializeOwned>(
        id: String,
        mode: Option<Mode>,
        timestamp: String,
        workspace: Workspace,
        data: Value,
    ) -> Result<Event<T>, WebhookError> {
        Ok(Event {
            id,
            mode,
            timestamp,
            workspace,
            data: serde_json::from_value(data).map_err(WebhookError::Body)?,
        })
    }

    Ok(match kind.as_str() {
        "message.received" => {
            WebhookEvent::MessageReceived(event(id, mode, timestamp, workspace, data)?)
        }
        "message.reaction" => {
            WebhookEvent::MessageReaction(event(id, mode, timestamp, workspace, data)?)
        }
        "message.edited" => {
            WebhookEvent::MessageEdited(event(id, mode, timestamp, workspace, data)?)
        }
        "message.status" => {
            WebhookEvent::MessageStatus(event(id, mode, timestamp, workspace, data)?)
        }
        "message.refused" => {
            WebhookEvent::MessageRefused(event(id, mode, timestamp, workspace, data)?)
        }
        "channel.updated" => {
            WebhookEvent::ChannelUpdated(event(id, mode, timestamp, workspace, data)?)
        }
        "webhook.test" => WebhookEvent::WebhookTest(event(id, mode, timestamp, workspace, data)?),
        _ => WebhookEvent::Unknown(UnknownEvent {
            id,
            kind,
            mode,
            timestamp,
            workspace,
            data,
        }),
    })
}
