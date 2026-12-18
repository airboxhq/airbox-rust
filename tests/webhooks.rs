use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use airboxhq::webhooks::{self, Mode, WebhookError, WebhookEvent};
use airboxhq::Airbox;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;

const SECRET: &str = "whsec_YWlyYm94LXNkay10ZXN0LXNlY3JldC0zMi1ieXRlcyE=";
const VECTOR_BODY: &str = r#"{"type":"webhook.test","timestamp":"2026-10-09T09:30:00+00:00","workspace":{"id":"0199c5e2-0d4b-7e21-a3f6-8c2b1e7d9a40","name":"Smile Clinic"},"data":{"message":"Checking the webhook address. If this event arrived, everything is set up."}}"#;
const VECTOR_SIGNATURE: &str = "v1,6olGQmjZo1MmlZQTg8z4rjCca/jJazwp8JlQuAUA1ww=";

fn key() -> Vec<u8> {
    STANDARD
        .decode(SECRET.strip_prefix("whsec_").unwrap())
        .unwrap()
}

fn sign(id: &str, timestamp: &str, body: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(&key()).unwrap();
    mac.update(format!("{id}.{timestamp}.{body}").as_bytes());

    format!("v1,{}", STANDARD.encode(mac.finalize().into_bytes()))
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

fn headers_at(body: &str, offset: i64) -> HashMap<String, String> {
    let timestamp = (now() + offset).to_string();

    HashMap::from([
        ("webhook-id".to_string(), "msg_1".to_string()),
        (
            "webhook-signature".to_string(),
            sign("msg_1", &timestamp, body),
        ),
        ("webhook-timestamp".to_string(), timestamp),
    ])
}

fn headers(body: &str) -> HashMap<String, String> {
    headers_at(body, 0)
}

fn envelope(kind: &str, data: Value) -> String {
    json!({
        "type": kind,
        "mode": "live",
        "timestamp": "2026-10-09T09:30:00+00:00",
        "workspace": { "id": "ws_1", "name": "Smile Clinic" },
        "data": data,
    })
    .to_string()
}

fn test_body() -> String {
    envelope("webhook.test", json!({ "message": "Hello" }))
}

fn assert_refused(result: Result<WebhookEvent, WebhookError>) {
    let error = result.expect_err("the event must be refused");
    assert!(error.is_refusal(), "{error:?}");
}

#[test]
fn the_fixed_vector_verifies() {
    let headers = [
        ("webhook-id", "msg_test_1"),
        ("webhook-timestamp", "1760002200"),
        ("webhook-signature", VECTOR_SIGNATURE),
    ];

    let event = webhooks::verify_with_tolerance(
        VECTOR_BODY.as_bytes(),
        headers,
        Some(SECRET),
        Duration::from_secs(100 * 365 * 24 * 3600),
    )
    .unwrap();

    match event {
        WebhookEvent::WebhookTest(event) => {
            assert!(!event.data.message.is_empty());
            assert_eq!(event.workspace.name, "Smile Clinic");
            assert_eq!(event.mode, None);
            assert_eq!(event.id, "msg_test_1");
        }
        other => panic!("unexpected {other:?}"),
    }

    assert_refused(webhooks::verify(
        VECTOR_BODY.as_bytes(),
        headers,
        Some(SECRET),
    ));
}

#[test]
fn each_event_parses_to_its_type() {
    let message = json!({
        "id": "m1", "to": "+77011234567", "contact_id": "c1", "channel": "whatsapp", "type": "text",
        "text": { "body": "Hi" }, "status": "refused",
        "error": { "code": "no_consent", "message": "No." }, "sent_by": "api",
        "created_at": "2026-10-09T09:30:00+00:00", "sent_at": null, "delivered_at": null, "read_at": null,
    });

    let body = envelope(
        "message.received",
        json!({
            "id": "m1", "contact_id": "c1", "from": null, "name": null, "channel": "whatsapp",
            "type": "voice",
            "voice": { "media_id": "med_1", "mime_type": "audio/ogg", "sha256": null, "expires_at": null },
            "received_at": "2026-10-09T09:30:00+00:00", "free_text_until": null,
        }),
    );
    match webhooks::verify(body.as_bytes(), &headers(&body), Some(SECRET)).unwrap() {
        WebhookEvent::MessageReceived(event) => {
            assert_eq!(event.id, "msg_1");
            assert_eq!(event.timestamp, "2026-10-09T09:30:00+00:00");
            assert_eq!(event.mode, Some(Mode::Live));
            assert_eq!(event.workspace.id, "ws_1");
            assert_eq!(event.data.kind, "voice");
            assert_eq!(event.data.from, "");
            let voice = event.data.voice.unwrap();
            assert_eq!(voice.media_id.as_deref(), Some("med_1"));
            assert_eq!(voice.sha256, None);
        }
        other => panic!("unexpected {other:?}"),
    }

    let body = envelope(
        "message.reaction",
        json!({
            "message_id": null, "contact_id": "c1", "from": "+77011234567", "user_id": null,
            "username": null, "channel": "whatsapp", "emoji": "x", "action": "added",
            "reacted_at": "2026-10-09T09:30:00+00:00",
        }),
    );
    let event = webhooks::verify(body.as_bytes(), &headers(&body), Some(SECRET)).unwrap();
    assert_eq!(event.kind(), "message.reaction");
    assert_eq!(event.id(), "msg_1");
    assert_eq!(event.mode(), Some(Mode::Live));
    assert_eq!(event.workspace().id, "ws_1");
    match event {
        WebhookEvent::MessageReaction(event) => {
            assert_eq!(event.data.message_id, None);
            assert_eq!(event.data.emoji, "x");
            assert_eq!(event.data.action, "added");
            assert_eq!(event.data.from.as_deref(), Some("+77011234567"));
        }
        other => panic!("unexpected {other:?}"),
    }

    let body = envelope(
        "message.edited",
        json!({
            "id": "m1", "contact_id": "c1", "from": null, "user_id": null, "username": null,
            "channel": "instagram", "text": "New", "edit_count": 1,
            "edited_at": "2026-10-09T09:30:00+00:00",
        }),
    );
    let event = webhooks::verify(body.as_bytes(), &headers(&body), Some(SECRET)).unwrap();
    assert_eq!(event.kind(), "message.edited");
    assert_eq!(event.id(), "msg_1");
    assert_eq!(event.mode(), Some(Mode::Live));
    assert_eq!(event.workspace().id, "ws_1");
    match event {
        WebhookEvent::MessageEdited(event) => {
            assert_eq!(event.data.id, "m1");
            assert_eq!(event.data.text, "New");
            assert_eq!(event.data.edit_count, 1);
            assert_eq!(event.data.from, None);
        }
        other => panic!("unexpected {other:?}"),
    }

    let body = envelope("message.status", message.clone());
    match webhooks::verify(body.as_bytes(), &headers(&body), Some(SECRET)).unwrap() {
        WebhookEvent::MessageStatus(event) => {
            assert_eq!(event.data.status, "refused");
            assert_eq!(event.data.error.unwrap().code, "no_consent");
            assert_eq!(event.data.text.unwrap().body, "Hi");
        }
        other => panic!("unexpected {other:?}"),
    }

    let body = envelope("message.refused", message);
    match webhooks::verify(body.as_bytes(), &headers(&body), Some(SECRET)).unwrap() {
        WebhookEvent::MessageRefused(event) => assert_eq!(event.data.id, "m1"),
        other => panic!("unexpected {other:?}"),
    }

    let body = envelope(
        "channel.updated",
        json!({
            "channel": "whatsapp", "status": "connected", "disconnect_reason": null, "sends_to": "whatsapp",
            "account": { "address": "+7 727 355 00 00", "name": null, "url": null }, "quality": "high",
            "limits": { "new_customers_per_day": 2000, "new_customers_last_24h": 140, "messages_per_second": 80 },
            "rules": { "free_text_window_hours": 24, "templates": true, "receipts": ["delivered"] },
            "alerts": [],
        }),
    );
    match webhooks::verify(body.as_bytes(), &headers(&body), Some(SECRET)).unwrap() {
        WebhookEvent::ChannelUpdated(event) => {
            assert_eq!(event.data.channel, "whatsapp");
            assert_eq!(event.data.limits.unwrap().messages_per_second, Some(80));
        }
        other => panic!("unexpected {other:?}"),
    }

    let body = test_body();
    let event = webhooks::verify(body.as_bytes(), &headers(&body), Some(SECRET)).unwrap();
    assert_eq!(event.kind(), "webhook.test");
    assert_eq!(event.id(), "msg_1");
    assert_eq!(event.mode(), Some(Mode::Live));
    assert_eq!(event.workspace().name, "Smile Clinic");
    assert!(matches!(event, WebhookEvent::WebhookTest(e) if e.data.message == "Hello"));
}

#[test]
fn an_unknown_type_gives_the_generic_event() {
    let body = envelope("template.approved", json!({ "name": "order_ready" }));

    match webhooks::verify(body.as_bytes(), &headers(&body), Some(SECRET)).unwrap() {
        WebhookEvent::Unknown(event) => {
            assert_eq!(event.kind, "template.approved");
            assert_eq!(event.id, "msg_1");
            assert_eq!(event.mode, Some(Mode::Live));
            assert_eq!(event.data, json!({ "name": "order_ready" }));
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn a_changed_body_a_wrong_secret_and_a_non_json_body_are_refused() {
    let body = test_body();
    let changed = body.replace("Hello", "Hellp");
    assert_refused(webhooks::verify(
        changed.as_bytes(),
        &headers(&body),
        Some(SECRET),
    ));

    assert_refused(webhooks::verify(
        body.as_bytes(),
        &headers(&body),
        Some("whsec_b3RoZXItc2VjcmV0"),
    ));

    let not_json = "not json";
    let error =
        webhooks::verify(not_json.as_bytes(), &headers(not_json), Some(SECRET)).unwrap_err();
    assert!(matches!(error, WebhookError::Body(_)));
}

#[test]
fn the_timestamp_must_be_within_300_seconds_either_way() {
    let body = test_body();

    for offset in [-301, 301] {
        let result = webhooks::verify(body.as_bytes(), &headers_at(&body, offset), Some(SECRET));
        assert!(matches!(result, Err(WebhookError::Stale)), "{offset}");
    }

    assert!(webhooks::verify(body.as_bytes(), &headers_at(&body, -290), Some(SECRET)).is_ok());
    assert!(webhooks::verify_with_tolerance(
        body.as_bytes(),
        &headers_at(&body, -600),
        Some(SECRET),
        Duration::from_secs(3600),
    )
    .is_ok());
}

#[test]
fn missing_headers_are_refused() {
    let body = test_body();

    for name in ["webhook-id", "webhook-timestamp", "webhook-signature"] {
        let mut headers = headers(&body);
        headers.remove(name);
        let result = webhooks::verify(body.as_bytes(), &headers, Some(SECRET));
        assert!(
            matches!(result, Err(WebhookError::MissingHeaders)),
            "{name}"
        );
    }

    let none: [(&str, &str); 0] = [];
    assert_refused(webhooks::verify(body.as_bytes(), none, Some(SECRET)));
}

#[test]
fn a_timestamp_that_is_not_digits_is_refused() {
    let body = test_body();

    for timestamp in ["17600x2200", "-1760002200", "1760002200.5"] {
        let mut headers = headers(&body);
        headers.insert("webhook-timestamp".into(), timestamp.into());
        headers.insert("webhook-signature".into(), sign("msg_1", timestamp, &body));
        let result = webhooks::verify(body.as_bytes(), &headers, Some(SECRET));
        assert!(
            matches!(result, Err(WebhookError::BadTimestamp)),
            "{timestamp}"
        );
    }
}

#[test]
fn only_v1_signatures_count() {
    let body = test_body();
    let good = headers(&body);
    let signature = good["webhook-signature"].clone();

    let mut v2 = good.clone();
    v2.insert(
        "webhook-signature".into(),
        signature.replacen("v1,", "v2,", 1),
    );
    assert!(matches!(
        webhooks::verify(body.as_bytes(), &v2, Some(SECRET)),
        Err(WebhookError::NoMatchingSignature)
    ));

    let mut list = good.clone();
    list.insert("webhook-signature".into(), format!("v1,wrong {signature}"));
    assert!(webhooks::verify(body.as_bytes(), &list, Some(SECRET)).is_ok());

    let mut mixed = good;
    mixed.insert(
        "webhook-signature".into(),
        format!("v2,other {signature} v1,AAAA"),
    );
    assert!(webhooks::verify(body.as_bytes(), &mixed, Some(SECRET)).is_ok());
}

#[test]
fn header_names_are_case_insensitive_and_a_header_map_works() {
    let body = test_body();
    let plain = headers(&body);

    let shouting: Vec<(String, String)> = plain
        .iter()
        .map(|(k, v)| (k.to_uppercase(), v.clone()))
        .collect();
    assert!(webhooks::verify(body.as_bytes(), shouting, Some(SECRET)).is_ok());

    let mut map = reqwest::header::HeaderMap::new();
    for (name, value) in &plain {
        map.insert(
            reqwest::header::HeaderName::from_bytes(name.as_bytes()).unwrap(),
            reqwest::header::HeaderValue::from_str(value).unwrap(),
        );
    }
    assert!(webhooks::verify(body.as_bytes(), &map, Some(SECRET)).is_ok());
}

#[test]
fn a_secret_without_the_prefix_works() {
    let body = test_body();
    let bare = SECRET.strip_prefix("whsec_").unwrap();

    assert!(webhooks::verify(body.as_bytes(), &headers(&body), Some(bare)).is_ok());
}

#[test]
fn a_bad_or_missing_secret_is_a_configuration_error() {
    let body = test_body();

    for secret in [Some("whsec_"), Some("whsec_!!not base64!!")] {
        let error = webhooks::verify(body.as_bytes(), &headers(&body), secret).unwrap_err();
        assert!(matches!(error, WebhookError::Secret(_)), "{secret:?}");
        assert!(!error.is_refusal());
    }

    if std::env::var("AIRBOX_WEBHOOK_SECRET").is_err() {
        let error = webhooks::verify(body.as_bytes(), &headers(&body), None).unwrap_err();
        assert!(matches!(error, WebhookError::Secret(_)));
    }
}

#[test]
fn the_client_verifies_without_a_key() {
    let body = test_body();
    let client = Airbox::new("");

    let event = client
        .webhooks()
        .verify(body.as_bytes(), &headers(&body), Some(SECRET))
        .unwrap();

    assert_eq!(event.kind(), "webhook.test");
}
