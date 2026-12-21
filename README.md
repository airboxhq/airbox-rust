# Airbox Rust SDK

Send WhatsApp and Instagram messages with [Airbox](https://airboxhq.dev) from Rust: one REST API for both.

The [docs](https://airboxhq.dev/docs) cover the API, [this SDK's page](https://airboxhq.dev/docs/sdks/rust) shows every call in it with its endpoint, and [llms-full.txt](https://airboxhq.dev/llms-full.txt) gives a coding agent the whole API in one file.

## Install

```bash
cargo add airboxhq tokio --features tokio/full
```

## Make the client

```rust
use airboxhq::Airbox;

let client = Airbox::new(std::env::var("AIRBOX_API_KEY")?);
```

A test key sends to the simulator, so you can try every call before connecting a number. Set `AIRBOX_BASE_URL` or use `Airbox::with_base_url` to point at another API address. `Airbox::with_http_client` takes your own `reqwest::Client`.

Every call is async and returns `Result<_, airboxhq::Error>`.

## Messages

`to` takes a phone in E.164, a WhatsApp `user_id` such as `KZ.13491208655302741918` or an Instagram id. A WhatsApp customer who shares no number has an empty `from` on their message and a `user_id` to answer by. A `user_id` that has not written yet gets `recipient_unknown`, and a message that needs a phone, such as an authentication template, gets `phone_required`.

```rust
use airboxhq::models::*;

let data = client
    .messages()
    .send_text(SendText {
        to: "+77011234567".into(),
        body: "Your order is ready".into(),
        ..Default::default()
    })
    .idempotency_key("order-1042")
    .await?;

let message = client.messages().get(data["id"].as_str().unwrap_or_default()).await?;
```

Without a channel, a message goes out on the channel the customer last wrote on (`auto`). Set `channel: Some("whatsapp".into())` to choose one.

`send_image` and `send_video` take a `url` or a `media_id`, and an optional `caption`. `send_audio` and `send_voice` take a `url` or a `media_id`. `send_document` takes the same and a `filename`. `send_buttons`, `send_list` and `send_location` send reply buttons, a list to choose from and a point on the map. A tap comes back in `message.received` as `button_reply`, with the message it answers in `reply_to`, and a choice in a list as `list_reply`. Lists and locations go on WhatsApp only.

```rust
client
    .messages()
    .send_image(SendImage {
        to: "+77011234567".into(),
        url: Some("https://example.com/order.jpg".into()),
        caption: Some("Your order".into()),
        ..Default::default()
    })
    .await?;
```

Every send accepts `.idempotency_key(...)` before the `.await`. The same key within 24 hours never sends twice. `messages().send(SendMessage { .. })` still takes a full body as in 0.1.0.

## Templates

```rust
let templates = client.templates().list().await?;

client
    .templates()
    .send(
        "order_ready",
        SendTemplate {
            to: "+77011234567".into(),
            language: "ru".into(),
            parameters: Some(vec!["Asel", "1042"].into()),
            ..Default::default()
        },
    )
    .idempotency_key("order-1042-template")
    .await?;
```

`parameters` is a list for positional placeholders or a `BTreeMap<String, String>` for named ones. The channel defaults to `whatsapp`.

## Media

```rust
let media = client
    .media()
    .upload(
        std::fs::read("voice.ogg")?,
        Upload { filename: Some("voice.ogg".into()), content_type: Some("audio/ogg".into()), ..Default::default() },
    )
    .await?;

client
    .messages()
    .send_voice(SendVoice { to: "+77011234567".into(), media_id: Some(media.id.clone()), ..Default::default() })
    .await?;

let bytes: Vec<u8> = client.media().download(&media.id).await?;
```

The channel defaults to `whatsapp`, the filename to `file` and the content type to `application/octet-stream`.

## Contacts

List contacts, find one by phone, read one and read its conversation, newest first. A list answers a page with `data` and `has_more`. Pass the last `id` as `after` for the next page. A field left `None` is not sent.

```rust
let page = client
    .contacts()
    .list(ListContacts { phone: Some("+77011234567".into()), ..Default::default() })
    .await?;

let contact = client.contacts().get("0199c5e2-1f0a-7a42-8d1e-5b7c9a2e4f10").await?;

let messages = client
    .contacts()
    .list_messages(&contact.id, ListMessages { limit: Some(50), ..Default::default() })
    .await?;
```

Each conversation message has a `direction`, `inbound` or `outbound`.

Consent:

```rust
let consent = client.contacts().grant_consent("+77011234567").await?;
let consent = client.contacts().withdraw_consent("+77011234567").await?;
```

Record consent only when the customer really gave it.

## Channels

On a WhatsApp number, `health.free_replies` holds the month's free replies: `used`, `limit`, `month`, `runs_out_on` and `as_of`. It is `None` until Meta has sent the month's figures.

```rust
for channel in client.channels().list().await? {
    println!("{} is {}", channel.channel, channel.status);
}
```

## Workspace

```rust
let workspace = client.workspace().get().await?;
println!("{} live: {}", workspace.workspace.name, workspace.live);

for step in &workspace.to_go_live {
    println!("{} by {}: {}", step.step, step.by, if step.done { "done" } else { "open" });
}
```

`get` returns `workspace` (`id` and `name`), `claim_by`, `live` and `to_go_live`, the steps left to go live.

## Connect link

One page where your client connects its WhatsApp number and Instagram account, and signs in at Meta, never at Airbox.

```rust
let link = client
    .connect_link()
    .create(ConnectLinkParams {
        language: Some("en".into()),
        phone: Some(ConnectLinkPhone {
            display_name: Some("Takhet".into()),
            category: Some("RETAIL".into()),
            description: Some("Home goods".into()),
        }),
        ..Default::default()
    })
    .idempotency_key("client-1042")
    .await?;

println!("{} until {}", link.url, link.expires_at);

let link = client.connect_link().get().await?;
println!("{:?}", link.connected_channels);

client.connect_link().revoke().await?;
```

`create` takes the body of `POST /v1/connect_link` and replaces the open link. It needs a live key, a test key gets the `live_key_required` error. The link works for 7 days, once for each channel, and `channel.updated` tells you when a channel connects. `phone` takes `display_name`, `category` and `description` together. The same idempotency key with the same body within 24 hours returns the first link. `revoke` answers with nothing.

## Account key

An account key (`abx_acct_`) works on the account's workspaces instead of on one workspace. Use `AirboxAccount` for it. `Airbox` panics on an account key, and `AirboxAccount` panics on a workspace key or an empty key, so a wrong key stops at start-up with a message that names the right client.

```rust
use airboxhq::AirboxAccount;

let account = AirboxAccount::new(std::env::var("AIRBOX_ACCOUNT_KEY")?);

let info = account.get().await?;
println!("{}: {} workspaces", info.name, info.workspaces);
if let Some(balance) = &info.balance {
    println!("{} {}", balance.amount, balance.currency);
}

let workspace = account
    .workspaces()
    .create("Takhet")
    .idempotency_key("client-1042")
    .await?;
if let Some(keys) = &workspace.keys {
    println!("{} {}", keys.live.key, keys.test.key);
}

for item in account.workspaces().list().await? {
    println!("{} {}", item.id, item.name);
}

let detail = account.workspaces().get(&workspace.id).await?;
println!("{}", detail.channels.len());

let link = account
    .connect_link()
    .create(&workspace.id, ConnectLinkParams::default())
    .await?;
account.connect_link().get(&workspace.id).await?;
account.connect_link().revoke(&workspace.id).await?;
```

`workspaces().create` returns `keys`, a `live` and a `test` key, and only once. `keys` is `None` in an idempotent replay of the same call, so save the keys from the first answer. `list` returns the workspaces, each with `id`, `name`, `live` and `to_go_live`, and `get` adds its `channels`. The connect link calls take the workspace id first and are otherwise the ones above. `AirboxAccount::with_base_url` and `with_http_client` work as they do for `Airbox`, and `AIRBOX_BASE_URL` points it at another API address.

`balance` is the wallet balance, `amount` in the currency's minor units and `currency` such as `"KZT"`. It is `None` while the wallet is off.

A call made with the wrong kind of key gets a 403 with the code `account_key_required` or `workspace_key_required`, in `Error::Api { code, .. }`.

## Test

```rust
let message = client
    .test()
    .inbound(Inbound {
        from: "+77011234567".into(),
        text: "When will my order be ready?".into(),
        name: Some("Asel".into()),
        ..Default::default()
    })
    .await?;
```

Only a test key may call it. A live key gets `test_key_required`.

`reply_to: Some(ReplyTo { kind: "story".into(), id: "st1".into(), url: None })` on a text makes it an answer to an Instagram story. `client.test().reaction(TestReaction { from, message_id, emoji: Some("👍".into()), ..Default::default() })` writes a reaction and returns a `Reaction`, and `client.test().edit(TestEdit { from, message_id, text })` writes an edit of a text and returns an `Edit`.

## Webhooks

Airbox signs every event it sends to your webhook address. `airboxhq::webhooks::verify` checks the signature and the age, then returns the event typed. It needs no API key and no `Airbox` client, so a receiver can use it alone. Pass the raw body exactly as received, never re-encoded JSON.

```rust
use airboxhq::webhooks::{self, WebhookEvent};

let secret = std::env::var("AIRBOX_WEBHOOK_SECRET").ok();

match webhooks::verify(&body, &headers, secret.as_deref()) {
    Ok(WebhookEvent::MessageReceived(event)) => println!("from {}", event.data.from),
    Ok(WebhookEvent::MessageStatus(event)) => println!("{}", event.data.status),
    Ok(other) => println!("{}", other.kind()),
    Err(error) if error.is_refusal() => { /* answer 400 */ }
    Err(error) => { /* a bad secret is your setup, answer 500 */ }
}
```

`body` is a `&[u8]`. `headers` is any iterator of name and value pairs, such as a `reqwest::header::HeaderMap`. Names are matched without regard to case. The secret starts with `whsec_`, and `None` reads `AIRBOX_WEBHOOK_SECRET`. `client.webhooks().verify(...)` does the same. An event more than 5 minutes off your clock is refused, and `webhooks::verify_with_tolerance` changes that.

Each event type is a variant of `WebhookEvent`, holding the `id`, the `mode`, the `timestamp`, the `workspace` and its typed `data`. `id` is the `webhook-id` header, the same on every retry, so skip an id you have handled, and `id()` reads it from any variant. `mode` is `Some(webhooks::Mode::Test)` for the simulator and the test event, `Some(webhooks::Mode::Live)` for real channels, so one address can hear both. It is `None` on events sent before 12 December 2026:

| Type | Variant | Data |
| -- | -- | -- |
| `message.received` | `MessageReceived` | `InboundMessage` |
| `message.reaction` | `MessageReaction` | `Reaction` |
| `message.edited` | `MessageEdited` | `Edit` |
| `message.status` | `MessageStatus` | `Message` |
| `message.refused` | `MessageRefused` | `Message` |
| `channel.updated` | `ChannelUpdated` | `Channel` |
| `webhook.test` | `WebhookTest` | `WebhookTest` |

A message that answers an Instagram story has `reply_to` with the story's `id` and `url`, and one the customer edited has `edited_at` and the new text. Both are `None` otherwise.

A type this version does not know is `WebhookEvent::Unknown` with its `kind` and raw `data`, so a new event never breaks your receiver. Answer 2xx within 5 seconds. The [webhook docs](https://airboxhq.dev/docs/webhooks) list every field.

To try a receiver on your computer, the [Airbox CLI](https://github.com/airboxhq/cli) forwards your workspace's test events to it, signed as Airbox signs them. It takes a test key from `AIRBOX_API_KEY` and saves the listen secret as `AIRBOX_WEBHOOK_SECRET` in `.env`:

```bash
npx -y @airboxhq/cli webhooks listen --forward-to http://localhost:3000/airbox/webhook
```

## Errors

A refused request returns `airboxhq::Error::Api` with the HTTP `status`, the API's own `code`, the `message` and the `request_id` to quote to support. A request that never got an answer returns `airboxhq::Error::Http`.

```rust
match client.messages().get("0199c5e2-7b3a-7c51-9f0e-3a1d2b4c5e6f").await {
    Err(airboxhq::Error::Api { status, code, request_id, .. }) => {
        eprintln!("{status} {code} {request_id:?}");
    }
    Err(error) => eprintln!("{error}"),
    Ok(message) => println!("{}", message["status"]),
}
```

## Docs

- [Quickstart](https://airboxhq.dev/docs/quickstart): a first message in minutes.
- [Test mode](https://airboxhq.dev/docs/test-mode): try everything with a test key, no customer needed.
- [This SDK's page](https://airboxhq.dev/docs/sdks/rust): every Rust call with its endpoint.
- [Sending](https://airboxhq.dev/docs/sending), [templates](https://airboxhq.dev/docs/templates) and [media](https://airboxhq.dev/docs/media).
- [Webhooks](https://airboxhq.dev/docs/webhooks): events, signatures and retries.
- [Connecting a client](https://airboxhq.dev/docs/connecting): connect links and the account key for your clients' workspaces.
- [Workspaces](https://airboxhq.dev/docs/workspaces) and [going live](https://airboxhq.dev/docs/going-live).
- [Errors and retries](https://airboxhq.dev/docs/errors-retries).
- [The whole API in one file](https://airboxhq.dev/llms-full.txt) for a coding agent.

## License

MIT
