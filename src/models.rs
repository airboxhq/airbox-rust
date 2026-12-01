//! The bodies the API takes. The rest of a message's fields stay at their defaults and are not sent.

use serde::Serialize;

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

#[derive(Clone, Debug, Default, Serialize)]
pub struct Text {
    pub body: String,
}

impl Text {
    pub fn is_empty(&self) -> bool {
        self.body.is_empty()
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Template {
    pub name: String,
    pub language: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<String>,
}

impl Template {
    pub fn is_empty(&self) -> bool {
        self.name.is_empty()
    }
}

#[derive(Clone, Debug, Default, Serialize)]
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

#[derive(Clone, Debug, Default, Serialize)]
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
