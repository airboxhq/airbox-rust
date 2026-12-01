//! Rust SDK for the Airbox API: WhatsApp and Instagram messages through one REST API.
//!
//! ```no_run
//! use airboxhq::Airbox;
//! use airboxhq::models::*;
//!
//! # async fn run() -> Result<(), Box<dyn std::error::Error>> {
//! let client = Airbox::new(std::env::var("WHATSAPP_API_KEY")?);
//!
//! let data = client
//!     .messages()
//!     .send(SendMessage {
//!         to: "+77011234567".into(),
//!         channel: "whatsapp".into(),
//!         kind: "text".into(),
//!         text: Text { body: "Your order is ready".into() },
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
use std::pin::Pin;

use serde_json::Value;

pub mod models;

pub use models::SendMessage;

/// The production API. `AIRBOX_BASE_URL` in the environment points the client elsewhere.
pub const DEFAULT_BASE_URL: &str = "https://crm.fintelligence.kz/api/v1";

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The Airbox API client. Make it with your API key, then call its resources: `client.messages().send(...)`.
#[derive(Clone, Debug)]
pub struct Airbox {
    http: reqwest::Client,
    api_key: String,
    base_url: String,
}

impl Airbox {
    /// A client for your API key. A test key sends to the simulator, a live key to your connected channels.
    pub fn new(api_key: impl Into<String>) -> Self {
        let base_url = std::env::var("AIRBOX_BASE_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());

        Self::with_base_url(api_key, base_url)
    }

    /// A client for another API address, such as a staging one.
    pub fn with_base_url(api_key: impl Into<String>, base_url: impl Into<String>) -> Self {
        Self::with_http_client(api_key, base_url, reqwest::Client::new())
    }

    /// A client on your own `reqwest::Client`, for custom timeouts, proxies or certificates.
    pub fn with_http_client(api_key: impl Into<String>, base_url: impl Into<String>, http: reqwest::Client) -> Self {
        Self {
            http,
            api_key: api_key.into(),
            base_url: base_url.into().trim_end_matches('/').to_string(),
        }
    }

    /// Messages: send one, or read one back with its status.
    pub fn messages(&self) -> Messages<'_> {
        Messages { client: self }
    }

    async fn request(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&SendMessage>,
        idempotency_key: Option<&str>,
    ) -> Result<Value, Error> {
        let mut request = self
            .http
            .request(method, format!("{}{}", self.base_url, path))
            .bearer_auth(&self.api_key)
            .header(reqwest::header::ACCEPT, "application/json")
            .header(reqwest::header::USER_AGENT, format!("airbox-rust/{VERSION}"));

        if let Some(body) = body {
            request = request.json(body);
        }

        if let Some(key) = idempotency_key {
            request = request.header("Idempotency-Key", key);
        }

        let response = request.send().await.map_err(Error::Http)?;
        let status = response.status();
        let raw = response.text().await.map_err(Error::Http)?;
        let data: Value = if raw.is_empty() { Value::Null } else { serde_json::from_str(&raw).unwrap_or(Value::Null) };

        if status.is_success() {
            return Ok(data);
        }

        let error = data.get("error");
        let text = |name: &str| error.and_then(|e| e.get(name)).and_then(Value::as_str).map(str::to_string);

        Err(Error::Api {
            status: status.as_u16(),
            code: text("code").unwrap_or_else(|| format!("http_{}", status.as_u16())),
            message: text("message").unwrap_or_else(|| "The request failed.".to_string()),
            request_id: text("request_id"),
        })
    }
}

/// Messages: send one to a customer on WhatsApp or Instagram, and read one back with its status.
pub struct Messages<'a> {
    client: &'a Airbox,
}

impl<'a> Messages<'a> {
    /// Sends a text, a template, an image or a voice message. Await it, or add an idempotency key first.
    pub fn send(self, message: SendMessage) -> SendRequest<'a> {
        SendRequest { client: self.client, message, idempotency_key: None }
    }

    /// A message by its id, with its current status.
    pub async fn get(&self, id: &str) -> Result<Value, Error> {
        let path = format!("/messages/{}", id.replace('/', "%2F"));

        self.client.request(reqwest::Method::GET, &path, None, None).await
    }
}

/// A send waiting to be awaited.
pub struct SendRequest<'a> {
    client: &'a Airbox,
    message: SendMessage,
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
            .request(reqwest::Method::POST, "/messages", Some(&self.message), self.idempotency_key.as_deref())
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

/// A request the API refused, or one that never reached it.
#[derive(Debug)]
pub enum Error {
    /// The API answered with an error: its own `code`, and the `request_id` to quote to support.
    Api { status: u16, code: String, message: String, request_id: Option<String> },
    /// The request never got an answer.
    Http(reqwest::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Api { code, message, request_id: Some(id), .. } => write!(f, "{code}: {message} ({id})"),
            Error::Api { code, message, .. } => write!(f, "{code}: {message}"),
            Error::Http(error) => write!(f, "network_error: {error}"),
        }
    }
}

impl std::error::Error for Error {}
