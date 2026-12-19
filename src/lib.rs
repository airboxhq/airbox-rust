//! Rust SDK for the Airbox API: WhatsApp and Instagram messages through one REST API.
//!
//! ```no_run
//! use airboxhq::Airbox;
//! use airboxhq::models::*;
//!
//! # async fn run() -> Result<(), Box<dyn std::error::Error>> {
//! let client = Airbox::new(std::env::var("AIRBOX_API_KEY")?);
//!
//! let data = client
//!     .messages()
//!     .send_text(SendText {
//!         to: "+77011234567".into(),
//!         body: "Your order is ready".into(),
//!         ..Default::default()
//!     })
//!     .idempotency_key("order-1042")
//!     .await?;
//!
//! println!("{data:#?}");
//! # Ok(())
//! # }
//! ```

use std::future::{Future, IntoFuture};
use std::marker::PhantomData;
use std::pin::Pin;

use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};

pub mod account;
pub mod models;
pub mod webhooks;

pub use account::AirboxAccount;

use models::{
    Buttons, Channel, ConnectLink, ConnectLinkParams, Consent, Contact, ContactPage,
    ConversationPage, CurrentWorkspace, Edit, Inbound, InboundMessage, List, ListContacts,
    ListMessages, Location, Media, Reaction, SendAudio, SendButtons, SendDocument, SendImage,
    SendList, SendLocation, SendMessage, SendTemplate, SendText, SendVideo, SendVoice, Template,
    TestEdit, TestReaction, Upload,
};

/// The production API. `AIRBOX_BASE_URL` in the environment points the client elsewhere.
pub const DEFAULT_BASE_URL: &str = "https://api.airboxhq.dev/v1";

/// The SDK's version, sent in the user agent.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The Airbox API client. Make it with your API key, then call its resources: `client.messages().send_text(...)`.
#[derive(Clone, Debug)]
pub struct Airbox {
    http: reqwest::Client,
    api_key: String,
    base_url: String,
}

enum Payload {
    None,
    Json(Value),
    Multipart(reqwest::multipart::Form),
}

impl Airbox {
    /// A client for your API key. A test key sends to the simulator, a live key to your connected channels.
    ///
    /// # Panics
    ///
    /// Panics when the key is an account key (`abx_acct_`). Use `AirboxAccount` for an account key.
    pub fn new(api_key: impl Into<String>) -> Self {
        let base_url =
            std::env::var("AIRBOX_BASE_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());

        Self::with_base_url(api_key, base_url)
    }

    /// A client for another API address, such as a staging one.
    ///
    /// # Panics
    ///
    /// Panics when the key is an account key (`abx_acct_`). Use `AirboxAccount` for an account key.
    pub fn with_base_url(api_key: impl Into<String>, base_url: impl Into<String>) -> Self {
        Self::with_http_client(api_key, base_url, reqwest::Client::new())
    }

    /// A client on your own `reqwest::Client`, for custom timeouts, proxies or certificates.
    ///
    /// # Panics
    ///
    /// Panics when the key is an account key (`abx_acct_`). Use `AirboxAccount` for an account key.
    pub fn with_http_client(
        api_key: impl Into<String>,
        base_url: impl Into<String>,
        http: reqwest::Client,
    ) -> Self {
        let api_key = api_key.into();

        assert!(
            !api_key.starts_with("abx_acct_"),
            "This is an account key (abx_acct_). Use AirboxAccount for an account key, and Airbox for a workspace key."
        );

        Self::from_parts(api_key, base_url.into(), http)
    }

    pub(crate) fn from_parts(api_key: String, base_url: String, http: reqwest::Client) -> Self {
        Self {
            http,
            api_key,
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }

    /// Messages: send one, or read one back with its status.
    pub fn messages(&self) -> Messages<'_> {
        Messages { client: self }
    }

    /// Templates: list your approved templates and send one.
    pub fn templates(&self) -> Templates<'_> {
        Templates { client: self }
    }

    /// Media: upload a file to send by its id, and download one.
    pub fn media(&self) -> MediaFiles<'_> {
        MediaFiles { client: self }
    }

    /// Contacts: list and read your contacts and their conversations, and record a customer's consent to be written to.
    pub fn contacts(&self) -> Contacts<'_> {
        Contacts { client: self }
    }

    /// Channels: your channels with their status, limits and rules.
    pub fn channels(&self) -> Channels<'_> {
        Channels { client: self }
    }

    /// Test: write to your workspace as a customer. Only a test key may call it.
    pub fn test(&self) -> TestCalls<'_> {
        TestCalls { client: self }
    }

    /// Connect link: the page where a client connects its WhatsApp number and Instagram account. A live key only.
    pub fn connect_link(&self) -> ConnectLinkCalls<'_> {
        ConnectLinkCalls { client: self }
    }

    /// Workspace: the workspace this key belongs to, and what is left to go live.
    pub fn workspace(&self) -> WorkspaceCalls<'_> {
        WorkspaceCalls { client: self }
    }

    /// Webhooks: verify the events Airbox sends to your webhook address. It needs no API key, see `webhooks::verify`.
    pub fn webhooks(&self) -> webhooks::Webhooks {
        webhooks::Webhooks
    }

    /// Sends one request and returns the body of a success. A refusal becomes `Error::Api`.
    async fn execute(
        &self,
        method: reqwest::Method,
        path: &str,
        payload: Payload,
        accept: &str,
        idempotency_key: Option<&str>,
    ) -> Result<Vec<u8>, Error> {
        let mut request = self
            .http
            .request(method, format!("{}{}", self.base_url, path))
            .bearer_auth(&self.api_key)
            .header(reqwest::header::ACCEPT, accept)
            .header(
                reqwest::header::USER_AGENT,
                format!("airbox-rust/{VERSION}"),
            );

        request = match payload {
            Payload::None => request,
            Payload::Json(body) => request.json(&body),
            Payload::Multipart(form) => request.multipart(form),
        };

        if let Some(key) = idempotency_key {
            request = request.header("Idempotency-Key", key);
        }

        let response = request.send().await.map_err(Error::Http)?;
        let status = response.status();
        let raw = response.bytes().await.map_err(Error::Http)?;

        if status.is_success() {
            return Ok(raw.to_vec());
        }

        let data: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
        let error = data.get("error");
        let text = |name: &str| {
            error
                .and_then(|e| e.get(name))
                .and_then(Value::as_str)
                .map(str::to_string)
        };

        Err(Error::Api {
            status: status.as_u16(),
            code: text("code").unwrap_or_else(|| format!("http_{}", status.as_u16())),
            message: text("message").unwrap_or_else(|| "The request failed.".to_string()),
            request_id: text("request_id"),
        })
    }

    pub(crate) async fn request(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
        idempotency_key: Option<&str>,
    ) -> Result<Value, Error> {
        let payload = body.map_or(Payload::None, Payload::Json);
        let raw = self
            .execute(method, path, payload, "application/json", idempotency_key)
            .await?;

        Ok(if raw.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&raw).unwrap_or(Value::Null)
        })
    }

    /// Like `request`, with the answer read into a typed model. Unknown keys are ignored.
    pub(crate) async fn request_as<T: DeserializeOwned + Default>(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<T, Error> {
        self.request_as_keyed(method, path, body, None).await
    }

    /// Like `request_as`, with an idempotency key when one is given.
    pub(crate) async fn request_as_keyed<T: DeserializeOwned + Default>(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
        idempotency_key: Option<&str>,
    ) -> Result<T, Error> {
        let data = self.request(method, path, body, idempotency_key).await?;

        Ok(serde_json::from_value(data).unwrap_or_default())
    }
}

fn or_default(value: Option<String>, fallback: &str) -> String {
    value
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

/// A path segment with everything but unreserved characters escaped, so `+77011234567` becomes `%2B77011234567`.
pub(crate) fn encode_segment(value: &str) -> String {
    let mut out = String::with_capacity(value.len());

    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }

    out
}

/// A query string of the values that are given, escaped, or nothing when none is.
fn query_string(pairs: &[(&str, Option<String>)]) -> String {
    let parts: Vec<String> = pairs
        .iter()
        .filter_map(|(key, value)| {
            value
                .as_ref()
                .filter(|v| !v.is_empty())
                .map(|v| format!("{key}={}", encode_segment(v)))
        })
        .collect();

    if parts.is_empty() {
        String::new()
    } else {
        format!("?{}", parts.join("&"))
    }
}

/// The content of an image, video, audio or voice message: a link or an uploaded file's id.
pub(crate) fn to_value<T: serde::Serialize>(content: &T) -> Value {
    serde_json::to_value(content).unwrap_or(Value::Null)
}

fn media_content(url: Option<String>, media_id: Option<String>, caption: Option<String>) -> Value {
    let mut content = Map::new();

    for (key, value) in [("url", url), ("media_id", media_id), ("caption", caption)] {
        if let Some(value) = value.filter(|v| !v.is_empty()) {
            content.insert(key.to_string(), Value::String(value));
        }
    }

    Value::Object(content)
}

/// Messages: send one to a customer on WhatsApp or Instagram, and read one back with its status.
pub struct Messages<'a> {
    client: &'a Airbox,
}

impl<'a> Messages<'a> {
    fn queue(self, body: Value) -> SendRequest<'a> {
        SendRequest {
            client: self.client,
            body,
            idempotency_key: None,
        }
    }

    fn typed(
        self,
        to: String,
        channel: Option<String>,
        kind: &str,
        content: Value,
    ) -> SendRequest<'a> {
        self.queue(json!({ "to": to, "channel": or_default(channel, "auto"), "type": kind, kind: content }))
    }

    /// Sends any message, the body as the API takes it. Await it, or add an idempotency key first.
    pub fn send(self, message: SendMessage) -> SendRequest<'a> {
        self.queue(serde_json::to_value(&message).unwrap_or(Value::Null))
    }

    /// Sends a text. The channel defaults to `auto`, the one the customer last wrote on.
    pub fn send_text(self, params: SendText) -> SendRequest<'a> {
        self.typed(
            params.to,
            params.channel,
            "text",
            json!({ "body": params.body }),
        )
    }

    /// Sends an image by `url` or `media_id`, with an optional caption.
    pub fn send_image(self, params: SendImage) -> SendRequest<'a> {
        let content = media_content(params.url, params.media_id, params.caption);

        self.typed(params.to, params.channel, "image", content)
    }

    /// Sends a video by `url` or `media_id`, with an optional caption.
    pub fn send_video(self, params: SendVideo) -> SendRequest<'a> {
        let content = media_content(params.url, params.media_id, params.caption);

        self.typed(params.to, params.channel, "video", content)
    }

    /// Sends an audio file by `url` or `media_id`.
    pub fn send_audio(self, params: SendAudio) -> SendRequest<'a> {
        let content = media_content(params.url, params.media_id, None);

        self.typed(params.to, params.channel, "audio", content)
    }

    /// Sends a voice message by `url` or `media_id`.
    pub fn send_voice(self, params: SendVoice) -> SendRequest<'a> {
        let content = media_content(params.url, params.media_id, None);

        self.typed(params.to, params.channel, "voice", content)
    }

    /// Sends a document by `url` or `media_id`, with the `filename` the customer sees and an optional caption.
    pub fn send_document(self, params: SendDocument) -> SendRequest<'a> {
        let mut content = media_content(params.url, params.media_id, None);

        for (key, value) in [("filename", params.filename), ("caption", params.caption)] {
            if let Some(value) = value.filter(|v| !v.is_empty()) {
                content[key] = Value::String(value);
            }
        }

        self.typed(params.to, params.channel, "document", content)
    }

    /// Sends a text with 1 to 3 reply buttons. A tap comes back in `message.received` as `button_reply`.
    pub fn send_buttons(self, params: SendButtons) -> SendRequest<'a> {
        let content = Buttons {
            header: params.header,
            body: params.body,
            footer: params.footer,
            options: params.options,
        };

        self.typed(params.to, params.channel, "buttons", to_value(&content))
    }

    /// Sends a list that opens from its `button`, up to 10 rows in all. A choice comes back as `list_reply`.
    /// WhatsApp only.
    pub fn send_list(self, params: SendList) -> SendRequest<'a> {
        let content = List {
            header: params.header,
            body: params.body,
            footer: params.footer,
            button: params.button,
            sections: params.sections,
        };

        self.typed(params.to, params.channel, "list", to_value(&content))
    }

    /// Sends a point on the map, with an optional name and address. WhatsApp only.
    pub fn send_location(self, params: SendLocation) -> SendRequest<'a> {
        let content = Location {
            latitude: params.latitude,
            longitude: params.longitude,
            name: params.name,
            address: params.address,
        };

        self.typed(params.to, params.channel, "location", to_value(&content))
    }

    /// A message by its id, with its current status.
    pub async fn get(&self, id: &str) -> Result<Value, Error> {
        let path = format!("/messages/{}", id.replace('/', "%2F"));

        self.client
            .request(reqwest::Method::GET, &path, None, None)
            .await
    }
}

/// A send waiting to be awaited.
pub struct SendRequest<'a> {
    client: &'a Airbox,
    body: Value,
    idempotency_key: Option<String>,
}

impl<'a> SendRequest<'a> {
    /// The same key never sends twice.
    pub fn idempotency_key(mut self, key: impl Into<String>) -> Self {
        self.idempotency_key = Some(key.into());
        self
    }

    async fn run(self) -> Result<Value, Error> {
        self.client
            .request(
                reqwest::Method::POST,
                "/messages",
                Some(self.body),
                self.idempotency_key.as_deref(),
            )
            .await
    }
}

impl<'a> IntoFuture for SendRequest<'a> {
    type Output = Result<Value, Error>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output> + Send + 'a>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(self.run())
    }
}

/// A call that takes an idempotency key, waiting to be awaited. Add the key first, or await it as it is.
pub struct IdempotentRequest<'a, T> {
    client: &'a Airbox,
    path: String,
    body: Value,
    idempotency_key: Option<String>,
    answer: PhantomData<fn() -> T>,
}

impl<'a, T> IdempotentRequest<'a, T> {
    pub(crate) fn new(client: &'a Airbox, path: String, body: Value) -> Self {
        Self {
            client,
            path,
            body,
            idempotency_key: None,
            answer: PhantomData,
        }
    }

    /// The same key with the same body never makes the call twice.
    pub fn idempotency_key(mut self, key: impl Into<String>) -> Self {
        self.idempotency_key = Some(key.into());
        self
    }
}

impl<'a, T> IntoFuture for IdempotentRequest<'a, T>
where
    T: DeserializeOwned + Default + Send + 'a,
{
    type Output = Result<T, Error>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output> + Send + 'a>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            self.client
                .request_as_keyed::<T>(
                    reqwest::Method::POST,
                    &self.path,
                    Some(self.body),
                    self.idempotency_key.as_deref(),
                )
                .await
        })
    }
}

/// Connect link: one page where your client connects its WhatsApp number and Instagram account, and signs in at
/// Meta, never at Airbox. A live key only.
pub struct ConnectLinkCalls<'a> {
    client: &'a Airbox,
}

impl<'a> ConnectLinkCalls<'a> {
    /// Makes the link and replaces the open one. It works for 7 days, once for each channel, and `channel.updated`
    /// says when a channel connects. A test key gets the `live_key_required` error. Await it, or add an idempotency
    /// key first: the same key with the same body within 24 hours returns the first link.
    pub fn create(self, params: ConnectLinkParams) -> IdempotentRequest<'a, ConnectLink> {
        IdempotentRequest::new(self.client, "/connect_link".to_string(), to_value(&params))
    }

    /// The open link.
    pub async fn get(&self) -> Result<ConnectLink, Error> {
        self.client
            .request_as(reqwest::Method::GET, "/connect_link", None)
            .await
    }

    /// Closes the open link. The API answers with nothing.
    pub async fn revoke(&self) -> Result<(), Error> {
        self.client
            .request(reqwest::Method::DELETE, "/connect_link", None, None)
            .await?;

        Ok(())
    }
}

/// Workspace: the workspace this key belongs to.
pub struct WorkspaceCalls<'a> {
    client: &'a Airbox,
}

impl WorkspaceCalls<'_> {
    /// The workspace's id and name, who claims it, whether it is live, and the steps left to go live.
    pub async fn get(&self) -> Result<CurrentWorkspace, Error> {
        self.client
            .request_as(reqwest::Method::GET, "/workspace", None)
            .await
    }
}

/// Templates: your approved WhatsApp templates.
pub struct Templates<'a> {
    client: &'a Airbox,
}

impl<'a> Templates<'a> {
    /// The approved templates.
    pub async fn list(&self) -> Result<Vec<Template>, Error> {
        let data = self
            .client
            .request(reqwest::Method::GET, "/templates", None, None)
            .await?;

        Ok(
            serde_json::from_value(data.get("data").cloned().unwrap_or(Value::Null))
                .unwrap_or_default(),
        )
    }

    /// Sends the template called `name`. The channel defaults to `whatsapp`.
    pub fn send(self, name: &str, params: SendTemplate) -> SendRequest<'a> {
        let mut template = json!({ "name": name, "language": params.language });

        if let Some(parameters) = params.parameters {
            template["parameters"] = serde_json::to_value(parameters).unwrap_or(Value::Null);
        }

        SendRequest {
            client: self.client,
            body: json!({
                "to": params.to,
                "channel": or_default(params.channel, "whatsapp"),
                "type": "template",
                "template": template,
            }),
            idempotency_key: None,
        }
    }
}

/// Media: files to send by their id.
pub struct MediaFiles<'a> {
    client: &'a Airbox,
}

impl MediaFiles<'_> {
    /// Uploads a file. The channel defaults to `whatsapp`, the filename to `file`,
    /// the content type to `application/octet-stream`.
    pub async fn upload(&self, file: impl Into<Vec<u8>>, params: Upload) -> Result<Media, Error> {
        let content_type = or_default(params.content_type, "application/octet-stream");
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            reqwest::header::CONTENT_TYPE,
            reqwest::header::HeaderValue::from_str(&content_type).unwrap_or_else(|_| {
                reqwest::header::HeaderValue::from_static("application/octet-stream")
            }),
        );
        let part = reqwest::multipart::Part::bytes(file.into())
            .file_name(or_default(params.filename, "file"))
            .headers(headers);
        let form = reqwest::multipart::Form::new()
            .part("file", part)
            .text("channel", or_default(params.channel, "whatsapp"));
        let raw = self
            .client
            .execute(
                reqwest::Method::POST,
                "/media",
                Payload::Multipart(form),
                "application/json",
                None,
            )
            .await?;

        Ok(serde_json::from_slice(&raw).unwrap_or_default())
    }

    /// The bytes of the file with this id.
    pub async fn download(&self, id: &str) -> Result<Vec<u8>, Error> {
        let path = format!("/media/{}", encode_segment(id));

        self.client
            .execute(reqwest::Method::GET, &path, Payload::None, "*/*", None)
            .await
    }
}

/// Contacts: your contacts and their conversations, and whether a customer agreed to be written to.
pub struct Contacts<'a> {
    client: &'a Airbox,
}

impl Contacts<'_> {
    /// A page of contacts, optionally only the one with this `phone` (E.164, the `+` is optional).
    /// Pass the `id` of the last contact as `after` to read the next page.
    pub async fn list(&self, params: ListContacts) -> Result<ContactPage, Error> {
        let query = query_string(&[
            ("phone", params.phone),
            ("limit", params.limit.map(|limit| limit.to_string())),
            ("after", params.after),
        ]);

        self.client
            .request_as(reqwest::Method::GET, &format!("/contacts{query}"), None)
            .await
    }

    /// A contact by its id.
    pub async fn get(&self, id: &str) -> Result<Contact, Error> {
        let path = format!("/contacts/{}", encode_segment(id));

        self.client
            .request_as(reqwest::Method::GET, &path, None)
            .await
    }

    /// A page of the conversation with a contact, newest first.
    /// Pass the `id` of the last message as `after` to read the next page.
    pub async fn list_messages(
        &self,
        id: &str,
        params: ListMessages,
    ) -> Result<ConversationPage, Error> {
        let query = query_string(&[
            ("limit", params.limit.map(|limit| limit.to_string())),
            ("after", params.after),
        ]);
        let path = format!("/contacts/{}/messages{query}", encode_segment(id));

        self.client
            .request_as(reqwest::Method::GET, &path, None)
            .await
    }

    /// Records the customer's consent. `phone` is in E.164, such as `+77011234567`.
    pub async fn grant_consent(&self, phone: &str) -> Result<Consent, Error> {
        self.client
            .request_as(reqwest::Method::POST, &consent_path(phone), None)
            .await
    }

    /// Records that the customer withdrew consent.
    pub async fn withdraw_consent(&self, phone: &str) -> Result<Consent, Error> {
        self.client
            .request_as(reqwest::Method::DELETE, &consent_path(phone), None)
            .await
    }
}

fn consent_path(phone: &str) -> String {
    format!("/contacts/{}/consent", encode_segment(phone))
}

/// Channels: your channels with their status, limits and rules.
pub struct Channels<'a> {
    client: &'a Airbox,
}

impl Channels<'_> {
    /// Every channel of the workspace.
    pub async fn list(&self) -> Result<Vec<Channel>, Error> {
        let data = self
            .client
            .request(reqwest::Method::GET, "/channels", None, None)
            .await?;

        Ok(
            serde_json::from_value(data.get("data").cloned().unwrap_or(Value::Null))
                .unwrap_or_default(),
        )
    }
}

/// Test: write to your workspace as a made-up customer.
pub struct TestCalls<'a> {
    client: &'a Airbox,
}

impl TestCalls<'_> {
    /// Writes a message as a customer. Only a test key may call it, otherwise the API answers `test_key_required`.
    pub async fn inbound(&self, params: Inbound) -> Result<InboundMessage, Error> {
        let mut body = json!({ "from": params.from });

        if !params.text.is_empty() || params.kind.as_deref().unwrap_or_default().is_empty() {
            body["text"] = json!({ "body": params.text });
        }

        for (key, value) in [
            ("name", params.name),
            ("type", params.kind),
            ("caption", params.caption),
        ] {
            if let Some(value) = value.filter(|v| !v.is_empty()) {
                body[key] = Value::String(value);
            }
        }

        if let Some(location) = params.location {
            body["location"] = to_value(&location);
        }
        if let Some(reply) = params.button_reply {
            body["button_reply"] = to_value(&reply);
        }
        if let Some(reply) = params.list_reply {
            body["list_reply"] = to_value(&reply);
        }
        if let Some(reply_to) = params.reply_to {
            body["reply_to"] = to_value(&reply_to);
        }

        self.client
            .request_as(reqwest::Method::POST, "/test/inbound", Some(body))
            .await
    }

    /// Writes a reaction as a customer. Only a test key may call it.
    pub async fn reaction(&self, params: TestReaction) -> Result<Reaction, Error> {
        let mut reaction = json!({ "message_id": params.message_id });

        for (key, value) in [("emoji", params.emoji), ("action", params.action)] {
            if let Some(value) = value.filter(|v| !v.is_empty()) {
                reaction[key] = Value::String(value);
            }
        }

        self.client
            .request_as(
                reqwest::Method::POST,
                "/test/inbound",
                Some(json!({ "from": params.from, "type": "reaction", "reaction": reaction })),
            )
            .await
    }

    /// Writes an edit as a customer of a text they wrote. Only a test key may call it.
    pub async fn edit(&self, params: TestEdit) -> Result<Edit, Error> {
        self.client
            .request_as(
                reqwest::Method::POST,
                "/test/inbound",
                Some(json!({
                    "from": params.from,
                    "type": "edit",
                    "edit": { "message_id": params.message_id, "text": params.text },
                })),
            )
            .await
    }
}

/// A request the API refused, or one that never reached it.
#[derive(Debug)]
pub enum Error {
    /// The API answered with an error: its own `code`, and the `request_id` to quote to support.
    Api {
        status: u16,
        code: String,
        message: String,
        request_id: Option<String>,
    },
    /// The request never got an answer.
    Http(reqwest::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Api {
                code,
                message,
                request_id: Some(id),
                ..
            } => write!(f, "{code}: {message} ({id})"),
            Error::Api { code, message, .. } => write!(f, "{code}: {message}"),
            Error::Http(error) => write!(f, "network_error: {error}"),
        }
    }
}

impl std::error::Error for Error {}
