use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread::JoinHandle;

use airboxhq::models::*;
use airboxhq::{Airbox, AirboxAccount, Error};
use serde_json::{json, Value};

struct Captured {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

impl Captured {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(String::as_str)
    }

    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).expect("a JSON body")
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Serves one request with the given answer and returns what it received.
fn serve(status: u16, content_type: &str, body: Vec<u8>) -> (String, JoinHandle<Captured>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    let content_type = content_type.to_string();

    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buffer = Vec::new();
        let mut chunk = [0u8; 4096];

        let head_end = loop {
            if let Some(i) = find(&buffer, b"\r\n\r\n") {
                break i;
            }
            let n = stream.read(&mut chunk).unwrap();
            assert!(n > 0, "the client closed early");
            buffer.extend_from_slice(&chunk[..n]);
        };

        let head = String::from_utf8_lossy(&buffer[..head_end]).to_string();
        let mut lines = head.split("\r\n");
        let mut first = lines.next().unwrap().split(' ');
        let method = first.next().unwrap().to_string();
        let path = first.next().unwrap().to_string();
        let headers: HashMap<String, String> = lines
            .filter_map(|l| l.split_once(':'))
            .map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string()))
            .collect();

        let length: usize = headers
            .get("content-length")
            .map_or(0, |v| v.parse().unwrap());
        let mut body_bytes = buffer[head_end + 4..].to_vec();
        while body_bytes.len() < length {
            let n = stream.read(&mut chunk).unwrap();
            assert!(n > 0, "the client closed early");
            body_bytes.extend_from_slice(&chunk[..n]);
        }

        let reply = format!(
            "HTTP/1.1 {status} X\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(reply.as_bytes()).unwrap();
        stream.write_all(&body).unwrap();
        stream.flush().unwrap();

        Captured {
            method,
            path,
            headers,
            body: body_bytes,
        }
    });

    (base, handle)
}

fn serve_json(status: u16, body: Value) -> (Airbox, JoinHandle<Captured>) {
    let (base, handle) = serve(status, "application/json", body.to_string().into_bytes());

    (Airbox::with_base_url("ak_test_123", base), handle)
}

fn assert_common(request: &Captured) {
    assert_eq!(request.header("authorization"), Some("Bearer ak_test_123"));
    assert_eq!(request.header("user-agent"), Some("airbox-rust/0.12.0"));
}

#[tokio::test]
async fn messages_send_keeps_working() {
    let (client, server) = serve_json(201, json!({ "id": "m1", "status": "queued" }));

    let data = client
        .messages()
        .send(SendMessage {
            to: "+77011234567".into(),
            channel: "whatsapp".into(),
            kind: "text".into(),
            text: Text { body: "Hi".into() },
            ..Default::default()
        })
        .idempotency_key("order-1042")
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("POST", "/v1/messages")
    );
    assert_common(&request);
    assert_eq!(request.header("idempotency-key"), Some("order-1042"));
    assert_eq!(request.header("content-type"), Some("application/json"));
    assert_eq!(request.header("accept"), Some("application/json"));
    assert_eq!(
        request.json(),
        json!({ "to": "+77011234567", "channel": "whatsapp", "type": "text", "text": { "body": "Hi" } })
    );
    assert_eq!(data["id"], "m1");
}

#[tokio::test]
async fn messages_get() {
    let (client, server) = serve_json(200, json!({ "id": "m1", "status": "read" }));

    let data = client.messages().get("m1").await.unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("GET", "/v1/messages/m1")
    );
    assert_common(&request);
    assert!(request.body.is_empty());
    assert_eq!(data["status"], "read");
}

#[tokio::test]
async fn send_text_defaults_to_auto() {
    let (client, server) = serve_json(201, json!({ "id": "m2" }));

    let data = client
        .messages()
        .send_text(SendText {
            to: "+77011234567".into(),
            body: "Ready".into(),
            channel: None,
        })
        .idempotency_key("k1")
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("POST", "/v1/messages")
    );
    assert_common(&request);
    assert_eq!(request.header("idempotency-key"), Some("k1"));
    assert_eq!(request.header("content-type"), Some("application/json"));
    assert_eq!(
        request.json(),
        json!({ "to": "+77011234567", "channel": "auto", "type": "text", "text": { "body": "Ready" } })
    );
    assert_eq!(data["id"], "m2");
}

#[tokio::test]
async fn send_text_keeps_a_given_channel() {
    let (client, server) = serve_json(201, json!({ "id": "m2" }));

    client
        .messages()
        .send_text(SendText {
            to: "u1".into(),
            body: "Hi".into(),
            channel: Some("instagram".into()),
        })
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(request.json()["channel"], "instagram");
    assert_eq!(request.header("idempotency-key"), None);
}

#[tokio::test]
async fn send_image_by_url_with_caption() {
    let (client, server) = serve_json(201, json!({ "id": "m3" }));

    client
        .messages()
        .send_image(SendImage {
            to: "+77011234567".into(),
            url: Some("https://example.com/a.jpg".into()),
            caption: Some("Look".into()),
            ..Default::default()
        })
        .idempotency_key("k2")
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(request.header("idempotency-key"), Some("k2"));
    assert_eq!(
        request.json(),
        json!({
            "to": "+77011234567", "channel": "auto", "type": "image",
            "image": { "url": "https://example.com/a.jpg", "caption": "Look" }
        })
    );
}

#[tokio::test]
async fn send_video_by_media_id_has_no_null_caption() {
    let (client, server) = serve_json(201, json!({ "id": "m4" }));

    client
        .messages()
        .send_video(SendVideo {
            to: "+77011234567".into(),
            media_id: Some("med_1".into()),
            ..Default::default()
        })
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        request.json(),
        json!({ "to": "+77011234567", "channel": "auto", "type": "video", "video": { "media_id": "med_1" } })
    );
}

#[tokio::test]
async fn send_audio() {
    let (client, server) = serve_json(201, json!({ "id": "m5" }));

    client
        .messages()
        .send_audio(SendAudio {
            to: "+77011234567".into(),
            url: Some("https://example.com/a.mp3".into()),
            ..Default::default()
        })
        .idempotency_key("k3")
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(request.header("idempotency-key"), Some("k3"));
    assert_eq!(
        request.json(),
        json!({ "to": "+77011234567", "channel": "auto", "type": "audio", "audio": { "url": "https://example.com/a.mp3" } })
    );
}

#[tokio::test]
async fn send_document_buttons_list_and_location() {
    let options = vec![ButtonOption {
        id: "pickup-today".into(),
        title: "Today".into(),
    }];
    let sections = vec![ListSection {
        title: "Today".into(),
        rows: vec![ListRow {
            id: "today-18".into(),
            title: "18:00".into(),
            description: None,
        }],
    }];
    let sends: Vec<(Value, Value)> = vec![
        (
            json!({ "url": "https://example.com/1042.pdf", "filename": "invoice-1042.pdf" }),
            json!("document"),
        ),
        (
            json!({ "body": "When?", "options": [{ "id": "pickup-today", "title": "Today" }] }),
            json!("buttons"),
        ),
        (
            json!({ "body": "When?", "button": "Pick", "sections": [{ "title": "Today", "rows": [{ "id": "today-18", "title": "18:00" }] }] }),
            json!("list"),
        ),
        (
            json!({ "latitude": 43.238949, "longitude": 76.889709, "name": "Pickup point" }),
            json!("location"),
        ),
    ];

    for (index, (content, kind)) in sends.into_iter().enumerate() {
        let (client, server) = serve_json(201, json!({ "id": "m7" }));
        let messages = client.messages();
        let request = match index {
            0 => messages.send_document(SendDocument {
                to: "+77011234567".into(),
                url: Some("https://example.com/1042.pdf".into()),
                filename: Some("invoice-1042.pdf".into()),
                ..Default::default()
            }),
            1 => messages.send_buttons(SendButtons {
                to: "+77011234567".into(),
                body: "When?".into(),
                options: options.clone(),
                ..Default::default()
            }),
            2 => messages.send_list(SendList {
                to: "+77011234567".into(),
                body: "When?".into(),
                button: "Pick".into(),
                sections: sections.clone(),
                ..Default::default()
            }),
            _ => messages.send_location(SendLocation {
                to: "+77011234567".into(),
                latitude: 43.238949,
                longitude: 76.889709,
                name: Some("Pickup point".into()),
                ..Default::default()
            }),
        };
        request.await.unwrap();

        let kind = kind.as_str().unwrap().to_string();
        let mut want = json!({ "to": "+77011234567", "channel": "auto", "type": kind });
        want[kind.as_str()] = content;
        assert_eq!(server.join().unwrap().json(), want);
    }
}

#[tokio::test]
async fn test_inbound_tap() {
    let (client, server) = serve_json(
        201,
        json!({ "id": "i2", "type": "button_reply", "button_reply": { "id": "today", "title": "Today", "reply_to": "m1" } }),
    );

    let message = client
        .test()
        .inbound(Inbound {
            from: "+77011234567".into(),
            kind: Some("button_reply".into()),
            button_reply: Some(ButtonOption {
                id: "today".into(),
                title: "Today".into(),
            }),
            ..Default::default()
        })
        .await
        .unwrap();

    assert_eq!(
        server.join().unwrap().json(),
        json!({ "from": "+77011234567", "type": "button_reply", "button_reply": { "id": "today", "title": "Today" } })
    );
    assert_eq!(
        message.button_reply.unwrap().reply_to.as_deref(),
        Some("m1")
    );
}

#[tokio::test]
async fn test_inbound_story_reply_and_edited_message() {
    let (client, server) = serve_json(
        201,
        json!({
            "id": "i3", "type": "text", "text": { "body": "Nice" },
            "reply_to": { "type": "story", "id": "st1", "url": null }, "edited_at": null
        }),
    );

    let message = client
        .test()
        .inbound(Inbound {
            from: "+77011234567".into(),
            text: "Nice".into(),
            reply_to: Some(ReplyTo {
                kind: "story".into(),
                id: "st1".into(),
                url: None,
            }),
            ..Default::default()
        })
        .await
        .unwrap();

    assert_eq!(
        server.join().unwrap().json(),
        json!({
            "from": "+77011234567", "text": { "body": "Nice" },
            "reply_to": { "type": "story", "id": "st1", "url": null }
        })
    );
    let story = message.reply_to.unwrap();
    assert_eq!((story.kind.as_str(), story.id.as_str(), story.url), ("story", "st1", None));
    assert_eq!(message.edited_at, None);
}

#[tokio::test]
async fn a_conversation_message_carries_reply_to_and_edited_at() {
    let (client, server) = serve_json(
        200,
        json!({
            "data": [{
                "direction": "inbound", "id": "m1", "contact_id": "c1", "from": "ig1", "name": null,
                "channel": "instagram", "type": "text", "text": { "body": "New" },
                "reply_to": { "type": "story", "id": "st1", "url": "https://example.com/s" },
                "edited_at": "2026-10-09T09:31:00+00:00",
                "received_at": "2026-10-09T09:28:00+00:00", "free_text_until": null
            }],
            "has_more": false
        }),
    );

    let page = client
        .contacts()
        .list_messages("c1", ListMessages::default())
        .await
        .unwrap();
    server.join().unwrap();

    let message = &page.data[0];
    assert_eq!(message.reply_to.as_ref().unwrap().id, "st1");
    assert_eq!(
        message.edited_at.as_deref(),
        Some("2026-10-09T09:31:00+00:00")
    );
}

#[tokio::test]
async fn test_reaction() {
    let (client, server) = serve_json(
        201,
        json!({
            "message_id": "m1", "contact_id": "c1", "from": "+77011234567", "user_id": null,
            "username": null, "channel": "simulator", "emoji": "x", "action": "added",
            "reacted_at": "2026-10-09T09:30:00+00:00"
        }),
    );

    let reaction = client
        .test()
        .reaction(TestReaction {
            from: "+77011234567".into(),
            message_id: "m1".into(),
            emoji: Some("x".into()),
            ..Default::default()
        })
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("POST", "/v1/test/inbound")
    );
    assert_common(&request);
    assert_eq!(
        request.json(),
        json!({ "from": "+77011234567", "type": "reaction", "reaction": { "message_id": "m1", "emoji": "x" } })
    );
    assert_eq!(reaction.message_id.as_deref(), Some("m1"));
    assert_eq!((reaction.action.as_str(), reaction.channel.as_str()), ("added", "simulator"));

    let (client, server) = serve_json(
        201,
        json!({
            "message_id": null, "contact_id": "c1", "from": "+77011234567", "user_id": null,
            "username": null, "channel": "simulator", "emoji": "", "action": "removed",
            "reacted_at": "2026-10-09T09:30:00+00:00"
        }),
    );
    let reaction = client
        .test()
        .reaction(TestReaction {
            from: "+77011234567".into(),
            message_id: "m1".into(),
            action: Some("removed".into()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(
        server.join().unwrap().json(),
        json!({ "from": "+77011234567", "type": "reaction", "reaction": { "message_id": "m1", "action": "removed" } })
    );
    assert_eq!(reaction.message_id, None);
    assert_eq!((reaction.action.as_str(), reaction.emoji.as_str()), ("removed", ""));
}

#[tokio::test]
async fn test_edit() {
    let (client, server) = serve_json(
        201,
        json!({
            "id": "m1", "contact_id": "c1", "from": "+77011234567", "user_id": null, "username": null,
            "channel": "simulator", "text": "New", "edit_count": 2, "edited_at": "2026-10-09T09:30:00+00:00"
        }),
    );

    let edit = client
        .test()
        .edit(TestEdit {
            from: "+77011234567".into(),
            message_id: "m1".into(),
            text: "New".into(),
        })
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(request.path, "/v1/test/inbound");
    assert_common(&request);
    assert_eq!(
        request.json(),
        json!({ "from": "+77011234567", "type": "edit", "edit": { "message_id": "m1", "text": "New" } })
    );
    assert_eq!((edit.id.as_str(), edit.text.as_str(), edit.edit_count), ("m1", "New", 2));
    assert_eq!(edit.edited_at, "2026-10-09T09:30:00+00:00");
}

#[tokio::test]
async fn send_voice() {
    let (client, server) = serve_json(201, json!({ "id": "m6" }));

    client
        .messages()
        .send_voice(SendVoice {
            to: "+77011234567".into(),
            media_id: Some("med_2".into()),
            ..Default::default()
        })
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        request.json(),
        json!({ "to": "+77011234567", "channel": "auto", "type": "voice", "voice": { "media_id": "med_2" } })
    );
}

#[tokio::test]
async fn templates_list_returns_the_data_array() {
    let (client, server) = serve_json(
        200,
        json!({ "data": [{
            "name": "order_ready", "language": "ru", "category": "utility",
            "parameters": ["1", "2"], "body": "Hello, {{1}}!", "extra": true
        }] }),
    );

    let templates = client.templates().list().await.unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("GET", "/v1/templates")
    );
    assert_common(&request);
    assert_eq!(templates.len(), 1);
    assert_eq!(templates[0].name, "order_ready");
    assert_eq!(templates[0].language, "ru");
    assert_eq!(templates[0].category.as_deref(), Some("utility"));
    assert_eq!(templates[0].parameters, vec!["1", "2"]);
    assert_eq!(templates[0].body.as_deref(), Some("Hello, {{1}}!"));
}

#[tokio::test]
async fn templates_send_with_a_list() {
    let (client, server) = serve_json(201, json!({ "id": "m7" }));

    client
        .templates()
        .send(
            "order_ready",
            SendTemplate {
                to: "+77011234567".into(),
                language: "ru".into(),
                parameters: Some(vec!["Asel", "1042"].into()),
                channel: None,
            },
        )
        .idempotency_key("k4")
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("POST", "/v1/messages")
    );
    assert_eq!(request.header("idempotency-key"), Some("k4"));
    assert_eq!(request.header("content-type"), Some("application/json"));
    assert_eq!(
        request.json(),
        json!({
            "to": "+77011234567", "channel": "whatsapp", "type": "template",
            "template": { "name": "order_ready", "language": "ru", "parameters": ["Asel", "1042"] }
        })
    );
}

#[tokio::test]
async fn templates_send_with_a_map_and_no_parameters() {
    let (client, server) = serve_json(201, json!({ "id": "m8" }));
    let mut map = BTreeMap::new();
    map.insert("name".to_string(), "Asel".to_string());

    client
        .templates()
        .send(
            "hello",
            SendTemplate {
                to: "+77011234567".into(),
                language: "en".into(),
                parameters: Some(map.into()),
                channel: None,
            },
        )
        .await
        .unwrap();
    let request = server.join().unwrap();
    assert_eq!(
        request.json()["template"]["parameters"],
        json!({ "name": "Asel" })
    );

    let (client, server) = serve_json(201, json!({ "id": "m9" }));
    client
        .templates()
        .send(
            "hello",
            SendTemplate {
                to: "+77011234567".into(),
                language: "en".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let request = server.join().unwrap();
    assert_eq!(
        request.json()["template"],
        json!({ "name": "hello", "language": "en" })
    );
}

#[tokio::test]
async fn media_upload_sends_multipart() {
    let (client, server) = serve_json(
        201,
        json!({ "id": "med_1", "channel": "whatsapp", "mime_type": "audio/ogg", "size": 5, "expires_at": "2026-11-08T09:30:00+00:00" }),
    );

    let media = client
        .media()
        .upload(
            b"OggS\x00\x01".to_vec(),
            Upload {
                filename: Some("voice.ogg".into()),
                content_type: Some("audio/ogg".into()),
                channel: None,
            },
        )
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("POST", "/v1/media")
    );
    assert_common(&request);
    assert_eq!(request.header("accept"), Some("application/json"));
    assert!(request
        .header("content-type")
        .unwrap()
        .starts_with("multipart/form-data; boundary="));
    assert!(find(&request.body, b"name=\"file\"; filename=\"voice.ogg\"").is_some());
    assert!(find(&request.body, b"content-type: audio/ogg").is_some());
    assert!(find(&request.body, b"OggS\x00\x01").is_some());
    assert!(find(&request.body, b"name=\"channel\"\r\n\r\nwhatsapp").is_some());
    assert_eq!(media.id, "med_1");
    assert_eq!(media.mime_type, "audio/ogg");
    assert_eq!(media.size, 5);
    assert_eq!(media.expires_at, "2026-11-08T09:30:00+00:00");
}

#[tokio::test]
async fn media_upload_defaults() {
    let (client, server) = serve_json(201, json!({ "id": "med_2" }));

    client
        .media()
        .upload(vec![1u8, 2, 3], Upload::default())
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert!(find(&request.body, b"filename=\"file\"").is_some());
    assert!(find(&request.body, b"content-type: application/octet-stream").is_some());
}

#[tokio::test]
async fn media_download_returns_the_bytes() {
    let bytes = vec![0u8, 255, 1, 254, 10, 13, 0];
    let (base, server) = serve(200, "audio/ogg", bytes.clone());
    let client = Airbox::with_base_url("ak_test_123", base);

    let data = client.media().download("med_1").await.unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("GET", "/v1/media/med_1")
    );
    assert_common(&request);
    assert_eq!(request.header("accept"), Some("*/*"));
    assert_eq!(data, bytes);
}

#[tokio::test]
async fn media_download_error_is_decoded() {
    let (client, server) = serve_json(
        404,
        json!({ "error": { "code": "media_not_found", "message": "No such file.", "request_id": "req_9" } }),
    );

    let error = client.media().download("nope").await.unwrap_err();

    server.join().unwrap();
    match error {
        Error::Api {
            status,
            code,
            request_id,
            ..
        } => {
            assert_eq!(
                (status, code.as_str(), request_id.as_deref()),
                (404, "media_not_found", Some("req_9"))
            );
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[tokio::test]
async fn contacts_grant_consent_encodes_the_plus() {
    let (client, server) = serve_json(
        201,
        json!({ "phone": "+77011234567", "contact_id": "c1", "channel": "whatsapp", "granted": true, "recorded_at": "2026-10-09T09:30:00+00:00" }),
    );

    let consent = client
        .contacts()
        .grant_consent("+77011234567")
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("POST", "/v1/contacts/%2B77011234567/consent")
    );
    assert_common(&request);
    assert!(request.body.is_empty());
    assert!(consent.granted);
    assert_eq!(consent.phone, "+77011234567");
    assert_eq!(consent.contact_id, "c1");
}

#[tokio::test]
async fn contacts_withdraw_consent() {
    let (client, server) = serve_json(
        200,
        json!({ "phone": "+77011234567", "contact_id": "c1", "channel": "whatsapp", "granted": false, "recorded_at": "2026-10-09T09:30:00+00:00" }),
    );

    let consent = client
        .contacts()
        .withdraw_consent("+77011234567")
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("DELETE", "/v1/contacts/%2B77011234567/consent")
    );
    assert!(request.body.is_empty());
    assert!(!consent.granted);
    assert_eq!(consent.recorded_at, "2026-10-09T09:30:00+00:00");
}

fn contact_json() -> Value {
    json!({
        "id": "0199c5e2-1f0a-7a42-8d1e-5b7c9a2e4f10",
        "name": "Асель",
        "phone": "+77011234567",
        "instagram_id": null,
        "channel": "whatsapp",
        "free_text_until": "2026-10-10T09:28:00+00:00",
        "consent": true,
        "opted_out": false,
        "last_message_at": "2026-10-09T09:30:00+00:00",
        "created_at": "2026-09-14T11:05:00+00:00"
    })
}

#[tokio::test]
async fn contacts_list_by_phone_encodes_the_plus() {
    let (client, server) = serve_json(200, json!({ "data": [contact_json()], "has_more": false }));

    let page = client
        .contacts()
        .list(ListContacts {
            phone: Some("+77011234567".into()),
            ..Default::default()
        })
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("GET", "/v1/contacts?phone=%2B77011234567")
    );
    assert_common(&request);
    assert!(!page.has_more);
    assert_eq!(page.data.len(), 1);
    let contact = &page.data[0];
    assert_eq!(contact.id, "0199c5e2-1f0a-7a42-8d1e-5b7c9a2e4f10");
    assert_eq!(contact.name, "Асель");
    assert_eq!(contact.phone.as_deref(), Some("+77011234567"));
    assert_eq!(contact.instagram_id, None);
    assert_eq!(contact.channel.as_deref(), Some("whatsapp"));
    assert!(contact.consent && !contact.opted_out);
    assert_eq!(
        contact.last_message_at.as_deref(),
        Some("2026-10-09T09:30:00+00:00")
    );
}

#[tokio::test]
async fn contacts_list_leaves_out_what_is_not_given() {
    let (client, server) = serve_json(200, json!({ "data": [], "has_more": true }));
    let page = client
        .contacts()
        .list(ListContacts::default())
        .await
        .unwrap();
    assert_eq!(server.join().unwrap().path, "/v1/contacts");
    assert!(page.data.is_empty() && page.has_more);

    let (client, server) = serve_json(200, json!({ "data": [], "has_more": false }));
    client
        .contacts()
        .list(ListContacts {
            limit: Some(50),
            after: Some("abc".into()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(
        server.join().unwrap().path,
        "/v1/contacts?limit=50&after=abc"
    );
}

#[tokio::test]
async fn contacts_get() {
    let (client, server) = serve_json(200, contact_json());

    let contact = client
        .contacts()
        .get("0199c5e2-1f0a-7a42-8d1e-5b7c9a2e4f10")
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("GET", "/v1/contacts/0199c5e2-1f0a-7a42-8d1e-5b7c9a2e4f10")
    );
    assert_common(&request);
    assert_eq!(contact.name, "Асель");
    assert!(contact.free_text_until.is_some());
}

#[tokio::test]
async fn contacts_get_not_found() {
    let (client, server) = serve_json(
        404,
        json!({ "error": { "code": "not_found", "message": "No such contact.", "request_id": "req_1" } }),
    );

    let error = client.contacts().get("nope").await.unwrap_err();

    server.join().unwrap();
    match error {
        Error::Api {
            status,
            code,
            request_id,
            ..
        } => {
            assert_eq!(status, 404);
            assert_eq!(code, "not_found");
            assert_eq!(request_id.as_deref(), Some("req_1"));
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_conversation_page_reads_nulls_of_a_customer_with_no_number() {
    let (client, server) = serve_json(
        200,
        json!({
            "data": [
                {
                    "direction": "outbound", "id": "m2", "to": null, "user_id": "KZ.13491208655302741918",
                    "username": null, "contact_id": "c1", "channel": "whatsapp", "type": "text",
                    "text": { "body": "Готов" }, "status": "sent", "error": null, "sent_by": "api",
                    "created_at": "2026-10-09T09:30:00+00:00", "sent_at": "2026-10-09T09:30:00+00:00",
                    "delivered_at": null, "read_at": null
                },
                {
                    "direction": "inbound", "id": "m1", "contact_id": "c1", "from": null,
                    "user_id": "KZ.13491208655302741918", "username": "asel.smile", "name": null,
                    "channel": "whatsapp", "type": "text", "text": { "body": "Когда?" },
                    "received_at": "2026-10-09T09:28:00+00:00", "free_text_until": null
                }
            ],
            "has_more": false
        }),
    );

    let page = client
        .contacts()
        .list_messages("c1", ListMessages::default())
        .await
        .unwrap();
    server.join().unwrap();

    let (out, inc) = (&page.data[0], &page.data[1]);
    assert_eq!(out.to, "");
    assert_eq!(out.user_id.as_deref(), Some("KZ.13491208655302741918"));
    assert_eq!((inc.from.as_str(), inc.name.as_str()), ("", ""));
    assert_eq!(inc.user_id.as_deref(), Some("KZ.13491208655302741918"));
    assert_eq!(inc.username.as_deref(), Some("asel.smile"));
}

#[tokio::test]
async fn contacts_list_messages() {
    let (client, server) = serve_json(
        200,
        json!({
            "data": [
                {
                    "direction": "outbound", "id": "m2", "to": "+77011234567", "contact_id": "c1",
                    "channel": "whatsapp", "type": "text", "text": { "body": "Готов" },
                    "status": "read", "error": null, "sent_by": "api",
                    "created_at": "2026-10-09T09:30:00+00:00", "sent_at": "2026-10-09T09:30:00+00:00",
                    "delivered_at": "2026-10-09T09:30:02+00:00", "read_at": "2026-10-09T09:31:15+00:00"
                },
                {
                    "direction": "inbound", "id": "m1", "contact_id": "c1", "from": "+77011234567",
                    "name": "Асель", "channel": "whatsapp", "type": "text", "text": { "body": "Когда?" },
                    "received_at": "2026-10-09T09:28:00+00:00", "free_text_until": "2026-10-10T09:28:00+00:00"
                }
            ],
            "has_more": true
        }),
    );

    let page = client
        .contacts()
        .list_messages(
            "c1",
            ListMessages {
                limit: Some(50),
                ..Default::default()
            },
        )
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("GET", "/v1/contacts/c1/messages?limit=50")
    );
    assert_common(&request);
    assert!(page.has_more);
    assert_eq!(page.data.len(), 2);
    let (out, inc) = (&page.data[0], &page.data[1]);
    assert_eq!(out.direction, "outbound");
    assert_eq!(out.to, "+77011234567");
    assert_eq!(out.status, "read");
    assert_eq!(out.text.as_ref().unwrap().body, "Готов");
    assert_eq!(out.sent_by, "api");
    assert_eq!(out.read_at.as_deref(), Some("2026-10-09T09:31:15+00:00"));
    assert_eq!(inc.direction, "inbound");
    assert_eq!(inc.from, "+77011234567");
    assert_eq!(inc.name, "Асель");
    assert_eq!(inc.received_at, "2026-10-09T09:28:00+00:00");
    assert_eq!(
        inc.free_text_until.as_deref(),
        Some("2026-10-10T09:28:00+00:00")
    );
}

#[tokio::test]
async fn contacts_list_messages_after_and_no_params() {
    let (client, server) = serve_json(200, json!({ "data": [], "has_more": false }));
    client
        .contacts()
        .list_messages("c1", ListMessages::default())
        .await
        .unwrap();
    assert_eq!(server.join().unwrap().path, "/v1/contacts/c1/messages");

    let (client, server) = serve_json(200, json!({ "data": [], "has_more": false }));
    client
        .contacts()
        .list_messages(
            "c1",
            ListMessages {
                after: Some("m1".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(
        server.join().unwrap().path,
        "/v1/contacts/c1/messages?after=m1"
    );
}

#[tokio::test]
async fn channels_list_health_has_no_free_replies_until_meta_sends_them() {
    let (client, server) = serve_json(
        200,
        json!({ "data": [
            { "channel": "whatsapp", "status": "connected", "health": { "status": "limited", "reasons": [{ "part": "business", "status": "limited", "cause": "business_not_verified" }], "name_status": "approved", "checked_at": "2026-12-08T10:00:00+05:00", "free_replies": null } },
            { "channel": "whatsapp", "status": "connected", "health": { "status": "available", "reasons": [] } }
        ] }),
    );

    let channels = client.channels().list().await.unwrap();
    server.join().unwrap();

    let first = channels[0].health.as_ref().unwrap();
    assert!(first.free_replies.is_none());
    assert_eq!(first.reasons[0].cause.as_deref(), Some("business_not_verified"));
    assert!(channels[1].health.as_ref().unwrap().free_replies.is_none());
}

#[tokio::test]
async fn channels_list() {
    let (client, server) = serve_json(
        200,
        json!({ "data": [
            {
                "channel": "whatsapp", "status": "connected", "disconnect_reason": null, "sends_to": "whatsapp",
                "account": { "address": "+7 727 355 00 00", "name": "Zerno Coffee", "url": "https://wa.me/77273550000" },
                "quality": "high",
                "limits": { "new_customers_per_day": 2000, "new_customers_last_24h": 12, "messages_per_second": 80 },
                "health": {
                    "status": "blocked",
                    "reasons": [
                        { "part": "account", "status": "blocked", "cause": "payment_failed" },
                        { "part": "business", "status": "limited", "cause": null }
                    ],
                    "name_status": "approved", "checked_at": "2026-12-08T10:00:00+05:00",
                    "free_replies": { "used": 812, "limit": 1000, "month": "2026-12", "runs_out_on": "2026-12-27", "as_of": "2026-12-21T08:00:00+05:00" }
                },
                "rules": { "free_text_window_hours": 24, "templates": true, "receipts": ["delivered", "read"] },
                "alerts": [], "whatsapp": { "shared_with_phone_app": false }
            },
            {
                "channel": "instagram", "status": "disconnected", "disconnect_reason": "access_revoked", "sends_to": null, "account": null, "quality": null,
                "limits": { "new_customers_per_day": null, "messages_per_second": null },
                "rules": { "free_text_window_hours": 24, "templates": false, "receipts": ["read"] },
                "alerts": [], "instagram": null
            }
        ] }),
    );

    let channels = client.channels().list().await.unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("GET", "/v1/channels")
    );
    assert_common(&request);
    assert_eq!(channels.len(), 2);
    assert_eq!(channels[0].status, "connected");
    assert_eq!(
        channels[0].account.as_ref().unwrap().name.as_deref(),
        Some("Zerno Coffee")
    );
    assert_eq!(
        channels[0].limits.as_ref().unwrap().messages_per_second,
        Some(80)
    );
    assert_eq!(
        channels[0].rules.as_ref().unwrap().receipts,
        vec!["delivered", "read"]
    );
    assert!(!channels[0].whatsapp.as_ref().unwrap().shared_with_phone_app);
    assert_eq!(
        channels[0].limits.as_ref().unwrap().new_customers_last_24h,
        Some(12)
    );
    let health = channels[0].health.as_ref().unwrap();
    assert_eq!(health.status.as_deref(), Some("blocked"));
    assert_eq!(health.reasons.len(), 2);
    assert_eq!(health.reasons[0].part, "account");
    assert_eq!(health.reasons[0].cause.as_deref(), Some("payment_failed"));
    assert_eq!(health.reasons[1].status, "limited");
    assert_eq!(health.reasons[1].cause, None);
    assert_eq!(health.name_status.as_deref(), Some("approved"));
    let free = health.free_replies.as_ref().unwrap();
    assert_eq!((free.used, free.limit), (812, 1000));
    assert_eq!(free.month, "2026-12");
    assert_eq!(free.runs_out_on.as_deref(), Some("2026-12-27"));
    assert_eq!(free.as_of.as_deref(), Some("2026-12-21T08:00:00+05:00"));
    assert!(channels[1].health.is_none());
    assert_eq!(channels[0].disconnect_reason, None);
    assert_eq!(
        channels[1].disconnect_reason.as_deref(),
        Some("access_revoked")
    );
    assert_eq!(channels[1].sends_to, None);
    assert!(channels[1].account.is_none());
    assert_eq!(
        channels[1].limits.as_ref().unwrap().new_customers_per_day,
        None
    );
}

#[tokio::test]
async fn a_customer_with_no_number_is_read_and_answered_by_user_id() {
    let (client, server) = serve_json(
        201,
        json!({
            "id": "i2", "contact_id": "c1", "from": null, "user_id": "KZ.13491208655302741918", "username": null,
            "name": "Asel", "channel": "whatsapp", "type": "text", "text": { "body": "Hello!" },
            "received_at": "2026-10-09T09:30:00+00:00", "free_text_until": null
        }),
    );

    let message = client
        .test()
        .inbound(Inbound {
            from: "KZ.13491208655302741918".into(),
            text: "Hello!".into(),
            ..Default::default()
        })
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        request.json(),
        json!({ "from": "KZ.13491208655302741918", "text": { "body": "Hello!" } })
    );
    assert_eq!(message.from, "");
    assert_eq!(message.user_id.as_deref(), Some("KZ.13491208655302741918"));
    assert_eq!(message.username, None);

    let (client, server) = serve_json(201, json!({ "id": "m3" }));
    client
        .messages()
        .send_text(SendText {
            to: message.user_id.unwrap(),
            body: "Hi".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(
        server.join().unwrap().json(),
        json!({ "to": "KZ.13491208655302741918", "channel": "auto", "type": "text", "text": { "body": "Hi" } })
    );
}

#[tokio::test]
async fn test_inbound_text() {
    let (client, server) = serve_json(
        201,
        json!({
            "id": "i1", "contact_id": "c1", "from": "+77011234567", "name": "Asel", "channel": "simulator",
            "type": "text", "text": { "body": "Hello!" }, "received_at": "2026-10-09T09:30:00+00:00",
            "free_text_until": "2026-10-10T09:30:00+00:00"
        }),
    );

    let message = client
        .test()
        .inbound(Inbound {
            from: "+77011234567".into(),
            text: "Hello!".into(),
            name: Some("Asel".into()),
            ..Default::default()
        })
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("POST", "/v1/test/inbound")
    );
    assert_common(&request);
    assert_eq!(request.header("content-type"), Some("application/json"));
    assert_eq!(
        request.json(),
        json!({ "from": "+77011234567", "text": { "body": "Hello!" }, "name": "Asel" })
    );
    assert_eq!(message.id, "i1");
    assert_eq!(message.kind, "text");
    assert_eq!(message.text.unwrap().body, "Hello!");
    assert_eq!(
        message.free_text_until.as_deref(),
        Some("2026-10-10T09:30:00+00:00")
    );
}

#[tokio::test]
async fn test_inbound_with_a_type_and_caption() {
    let (client, server) = serve_json(
        201,
        json!({ "id": "i2", "type": "image", "free_text_until": null }),
    );

    let message = client
        .test()
        .inbound(Inbound {
            from: "+77011234567".into(),
            kind: Some("image".into()),
            caption: Some("My order".into()),
            ..Default::default()
        })
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        request.json(),
        json!({ "from": "+77011234567", "type": "image", "caption": "My order" })
    );
    assert_eq!(message.kind, "image");
    assert!(message.text.is_none());
    assert!(message.free_text_until.is_none());
}

#[tokio::test]
async fn an_error_answer_becomes_an_api_error() {
    let (client, server) = serve_json(
        403,
        json!({ "error": { "code": "test_key_required", "message": "Use a test key.", "request_id": "req_42" } }),
    );

    let error = client
        .test()
        .inbound(Inbound {
            from: "+77011234567".into(),
            text: "Hi".into(),
            ..Default::default()
        })
        .await
        .unwrap_err();

    server.join().unwrap();
    match &error {
        Error::Api {
            status,
            code,
            message,
            request_id,
        } => {
            assert_eq!(*status, 403);
            assert_eq!(code, "test_key_required");
            assert_eq!(message, "Use a test key.");
            assert_eq!(request_id.as_deref(), Some("req_42"));
        }
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(
        error.to_string(),
        "test_key_required: Use a test key. (req_42)"
    );
}

#[tokio::test]
async fn an_error_on_send_carries_its_code() {
    let (client, server) = serve_json(
        422,
        json!({ "error": { "code": "outside_window", "message": "Use a template.", "request_id": "req_7", "message_id": "m1" } }),
    );

    let error = client
        .messages()
        .send_text(SendText {
            to: "+77011234567".into(),
            body: "Hi".into(),
            channel: None,
        })
        .await
        .unwrap_err();

    server.join().unwrap();
    assert!(matches!(error, Error::Api { status: 422, ref code, .. } if code == "outside_window"));
}

fn serve_account(status: u16, body: Value) -> (AirboxAccount, JoinHandle<Captured>) {
    let (base, handle) = serve(status, "application/json", body.to_string().into_bytes());

    (AirboxAccount::with_base_url("abx_acct_123", base), handle)
}

fn link_json() -> Value {
    json!({
        "url": "https://airboxhq.dev/connect/abc",
        "expires_at": "2026-12-26T10:00:00Z",
        "connected_channels": ["whatsapp"],
        "created_at": "2026-12-19T10:00:00Z"
    })
}

fn step_json() -> Value {
    json!({
        "step": "claim", "by": "person", "done": false, "title": "Claim the workspace",
        "description": "A person claims it.", "page": "/area/claim", "url": null, "endpoint": null
    })
}

#[tokio::test]
async fn connect_link_create_sends_the_body_as_given_and_the_idempotency_key() {
    let (client, server) = serve_json(201, link_json());

    let link = client
        .connect_link()
        .create(ConnectLinkParams {
            language: Some("en".into()),
            phone: Some(ConnectLinkPhone {
                display_name: Some("Takhet".into()),
                category: Some("RETAIL".into()),
                description: Some("Shop".into()),
            }),
            business: Some(ConnectLinkBusiness {
                id: Some("123".into()),
                country: Some("KZ".into()),
                ..Default::default()
            }),
        })
        .idempotency_key("client-1042")
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("POST", "/v1/connect_link")
    );
    assert_common(&request);
    assert_eq!(request.header("idempotency-key"), Some("client-1042"));
    assert_eq!(request.header("content-type"), Some("application/json"));
    assert_eq!(
        request.json(),
        json!({
            "language": "en",
            "phone": { "display_name": "Takhet", "category": "RETAIL", "description": "Shop" },
            "business": { "id": "123", "country": "KZ" }
        })
    );
    assert_eq!(link.url, "https://airboxhq.dev/connect/abc");
    assert_eq!(link.expires_at, "2026-12-26T10:00:00Z");
    assert_eq!(link.connected_channels, vec!["whatsapp".to_string()]);
    assert_eq!(link.created_at, "2026-12-19T10:00:00Z");
}

#[tokio::test]
async fn connect_link_create_with_no_params_sends_an_empty_object_and_no_key() {
    let (client, server) = serve_json(201, link_json());

    client
        .connect_link()
        .create(ConnectLinkParams::default())
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(request.json(), json!({}));
    assert_eq!(request.header("idempotency-key"), None);
}

#[tokio::test]
async fn connect_link_get() {
    let (client, server) = serve_json(200, link_json());

    let link = client.connect_link().get().await.unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("GET", "/v1/connect_link")
    );
    assert!(request.body.is_empty());
    assert_eq!(link.url, "https://airboxhq.dev/connect/abc");
}

#[tokio::test]
async fn connect_link_revoke_answers_with_nothing() {
    let (base, server) = serve(204, "application/json", Vec::new());
    let client = Airbox::with_base_url("ak_test_123", base);

    client.connect_link().revoke().await.unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("DELETE", "/v1/connect_link")
    );
    assert_common(&request);
}

#[tokio::test]
async fn workspace_get_reads_the_current_workspace() {
    let (client, server) = serve_json(
        200,
        json!({
            "workspace": { "id": "ws_1", "name": "Takhet" },
            "claim_by": null,
            "live": false,
            "to_go_live": [step_json()]
        }),
    );

    let workspace = client.workspace().get().await.unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("GET", "/v1/workspace")
    );
    assert_eq!(workspace.workspace.id, "ws_1");
    assert_eq!(workspace.workspace.name, "Takhet");
    assert_eq!(workspace.claim_by, None);
    assert!(!workspace.live);
    assert_eq!(workspace.to_go_live[0].step, "claim");
    assert_eq!(workspace.to_go_live[0].by, "person");
    assert!(!workspace.to_go_live[0].done);
    assert_eq!(workspace.to_go_live[0].url, None);
}

#[test]
#[should_panic(expected = "Use AirboxAccount for an account key")]
fn the_workspace_client_refuses_an_account_key() {
    let _ = Airbox::new("abx_acct_secret");
}

#[tokio::test]
async fn a_workspace_key_required_error_carries_its_code() {
    let (client, server) = serve_json(
        403,
        json!({ "error": { "code": "workspace_key_required", "message": "Use a workspace key.", "request_id": "req_w" } }),
    );

    let error = client.workspace().get().await.unwrap_err();

    server.join().unwrap();
    assert!(
        matches!(error, Error::Api { status: 403, ref code, .. } if code == "workspace_key_required")
    );
}

#[tokio::test]
async fn account_get() {
    let (account, server) = serve_account(
        200,
        json!({
            "id": "acc_1", "name": "Agency", "created_at": "2026-12-01T10:00:00Z", "workspaces": 2,
            "webhook": { "url": null, "events": ["message.received"] }
        }),
    );

    let info = account.get().await.unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("GET", "/v1/account")
    );
    assert_eq!(
        request.header("authorization"),
        Some("Bearer abx_acct_123")
    );
    assert_eq!(request.header("user-agent"), Some("airbox-rust/0.12.0"));
    assert_eq!(info.name, "Agency");
    assert_eq!(info.workspaces, 2);
    assert_eq!(info.webhook.url, None);
    assert_eq!(info.webhook.events, vec!["message.received".to_string()]);
    assert!(info.balance.is_none());
}

#[tokio::test]
async fn account_get_reads_the_balance_when_there_is_one() {
    let (account, server) = serve_account(
        200,
        json!({
            "id": "acc_1", "name": "Agency", "created_at": "2026-12-01T10:00:00Z", "workspaces": 2,
            "webhook": { "url": null, "events": [] },
            "balance": { "amount": 1250000, "currency": "KZT" }
        }),
    );

    let info = account.get().await.unwrap();

    server.join().unwrap();
    let balance = info.balance.unwrap();
    assert_eq!(balance.amount, 1250000);
    assert_eq!(balance.currency, "KZT");
}

#[tokio::test]
async fn account_workspaces_list_reads_the_data_array() {
    let (account, server) = serve_account(
        200,
        json!({ "data": [{ "id": "ws_1", "name": "Takhet", "live": false, "to_go_live": [step_json()] }] }),
    );

    let workspaces = account.workspaces().list().await.unwrap();

    let request = server.join().unwrap();
    assert_eq!(request.path, "/v1/account/workspaces");
    assert_eq!(workspaces.len(), 1);
    assert_eq!(workspaces[0].id, "ws_1");
    assert_eq!(workspaces[0].to_go_live[0].step, "claim");
}

#[tokio::test]
async fn account_workspaces_get_reads_the_channels() {
    let (account, server) = serve_account(
        200,
        json!({
            "id": "ws_1", "name": "Takhet", "live": false, "to_go_live": [],
            "channels": [{ "channel": "whatsapp", "status": "connected" }]
        }),
    );

    let workspace = account.workspaces().get("ws_1").await.unwrap();

    let request = server.join().unwrap();
    assert_eq!(request.path, "/v1/account/workspaces/ws_1");
    assert_eq!(workspace.channels[0].channel, "whatsapp");
    assert_eq!(workspace.channels[0].status, "connected");
}

#[tokio::test]
async fn account_workspaces_create_returns_the_keys_once() {
    let (account, server) = serve_account(
        201,
        json!({
            "id": "ws_2", "name": "Client", "live": false, "to_go_live": [],
            "keys": {
                "live": { "id": "k1", "name": "live", "mode": "live", "key": "abx_live_secret", "created_at": "2026-12-19T10:00:00Z" },
                "test": { "id": "k2", "name": "test", "mode": "test", "key": "abx_test_secret", "created_at": "2026-12-19T10:00:00Z" }
            }
        }),
    );

    let workspace = account
        .workspaces()
        .create("Client")
        .idempotency_key("client-1")
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("POST", "/v1/account/workspaces")
    );
    assert_eq!(request.json(), json!({ "name": "Client" }));
    assert_eq!(request.header("idempotency-key"), Some("client-1"));
    assert_eq!(
        request.header("authorization"),
        Some("Bearer abx_acct_123")
    );
    let keys = workspace.keys.unwrap();
    assert_eq!(keys.live.key, "abx_live_secret");
    assert_eq!(keys.test.mode, "test");
}

#[tokio::test]
async fn account_workspaces_create_replay_has_no_keys() {
    let (account, server) = serve_account(
        201,
        json!({ "id": "ws_2", "name": "Client", "live": false, "to_go_live": [] }),
    );

    let workspace = account
        .workspaces()
        .create("Client")
        .idempotency_key("client-1")
        .await
        .unwrap();

    server.join().unwrap();
    assert_eq!(workspace.id, "ws_2");
    assert!(workspace.keys.is_none());
}

#[tokio::test]
async fn account_connect_link_create() {
    let (account, server) = serve_account(201, link_json());

    let link = account
        .connect_link()
        .create(
            "ws_1",
            ConnectLinkParams {
                language: Some("ru".into()),
                ..Default::default()
            },
        )
        .idempotency_key("k1")
        .await
        .unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("POST", "/v1/account/workspaces/ws_1/connect_link")
    );
    assert_eq!(request.json(), json!({ "language": "ru" }));
    assert_eq!(request.header("idempotency-key"), Some("k1"));
    assert_eq!(link.url, "https://airboxhq.dev/connect/abc");
}

#[tokio::test]
async fn account_connect_link_get() {
    let (account, server) = serve_account(200, link_json());

    let link = account.connect_link().get("ws_1").await.unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("GET", "/v1/account/workspaces/ws_1/connect_link")
    );
    assert_eq!(link.connected_channels, vec!["whatsapp".to_string()]);
}

#[tokio::test]
async fn account_connect_link_revoke_answers_with_nothing() {
    let (base, server) = serve(204, "application/json", Vec::new());
    let account = AirboxAccount::with_base_url("abx_acct_123", base);

    account.connect_link().revoke("ws_1").await.unwrap();

    let request = server.join().unwrap();
    assert_eq!(
        (request.method.as_str(), request.path.as_str()),
        ("DELETE", "/v1/account/workspaces/ws_1/connect_link")
    );
}

#[tokio::test]
async fn an_account_key_required_error_carries_its_code() {
    let (account, server) = serve_account(
        403,
        json!({ "error": { "code": "account_key_required", "message": "Use an account key.", "request_id": "req_a" } }),
    );

    let error = account.get().await.unwrap_err();

    server.join().unwrap();
    assert!(
        matches!(error, Error::Api { status: 403, ref code, .. } if code == "account_key_required")
    );
}

#[test]
#[should_panic(expected = "Use Airbox for a workspace key")]
fn the_account_client_refuses_a_live_key() {
    let _ = AirboxAccount::new("abx_live_secret");
}

#[test]
#[should_panic(expected = "Use Airbox for a workspace key")]
fn the_account_client_refuses_a_test_key() {
    let _ = AirboxAccount::new("abx_test_secret");
}

#[test]
#[should_panic(expected = "An account key is required.")]
fn the_account_client_refuses_a_missing_key() {
    let _ = AirboxAccount::new("");
}
