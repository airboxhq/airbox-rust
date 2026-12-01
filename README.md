# Airbox Rust SDK

WhatsApp and Instagram messages through one REST API, from Rust.

> Early release (0.1.0): sending and reading messages. Media, templates, consent and channels come next.

## Install

```bash
cargo add airboxhq tokio --features tokio/full
```

## Send a message

```rust
use airboxhq::models::*;
use airboxhq::Airbox;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Airbox::new(std::env::var("WHATSAPP_API_KEY")?);

    let data = client
        .messages()
        .send(SendMessage {
            to: "+77011234567".into(),
            channel: "whatsapp".into(),
            kind: "text".into(),
            text: Text { body: "Your order is ready".into() },
            ..Default::default()
        })
        .idempotency_key("order-1042")
        .await?;

    println!("{data:#?}");
    Ok(())
}
```

A test key sends to the simulator, so you can try every call before connecting a number.

## Read a message back

```rust
let message = client.messages().get("0199c5e2-7b3a-7c51-9f0e-3a1d2b4c5e6f").await?;
```

## Errors

A refused request returns `airboxhq::Error::Api` with the API's own `code` and the `request_id` to quote to support.

## License

MIT
