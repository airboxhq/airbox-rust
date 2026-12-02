use airboxhq::models::*;
use airboxhq::Airbox;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Airbox::new(std::env::var("AIRBOX_API_KEY")?);

    let data = client
        .messages()
        .send(SendMessage {
            to: "+77011234567".into(),
            channel: "whatsapp".into(),
            kind: "text".into(),
            text: Text {
                body: "Your order is ready".into(),
            },
            ..Default::default()
        })
        .idempotency_key("order-1042")
        .await?;

    println!("{data:#?}");

    let message = client
        .messages()
        .get(data["id"].as_str().unwrap_or_default())
        .await?;
    println!("{}", message["status"]);

    Ok(())
}
