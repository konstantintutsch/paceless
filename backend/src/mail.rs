use lettre::message::header::ContentType;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::config;
use crate::error::ApiResult;

pub async fn send(to: &str, subject: &str, body: String) -> ApiResult<()> {
    let config = config::get();
    let message = Message::builder()
        .from(config.mail_from.parse().expect("Failed to parse MAIL_FROM"))
        .to(to.parse().expect("Failed to parse a stored email address"))
        .subject(subject)
        .header(ContentType::TEXT_PLAIN)
        .body(body)?;

    AsyncSmtpTransport::<Tokio1Executor>::from_url(&config.smtp_url)?
        .build()
        .send(message)
        .await?;

    Ok(())
}
