use super::{Duration, Job, Message, setting};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Tokio1Executor,
    transport::smtp::authentication::Credentials,
};
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf};

pub(super) enum Outcome {
    Sent(Option<String>),
    Transient,
    Permanent(&'static str),
}

pub(super) async fn send(job: &Job, message: &Message) -> Outcome {
    match job.transport.as_str() {
        "file" => match file(&job.id, message) {
            Ok(()) => Outcome::Sent(None),
            Err(_) => Outcome::Transient,
        },
        "resend" => resend(&job.id, message).await,
        "smtp" => tokio::time::timeout(Duration::from_secs(25), smtp(&job.id, message))
            .await
            .unwrap_or(Outcome::Transient),
        _ => Outcome::Permanent("Unknown transport"),
    }
}

fn file(id: &str, m: &Message) -> std::io::Result<()> {
    let folder = PathBuf::from(setting("SUITEMOD_MAIL_DIR").ok_or(std::io::ErrorKind::NotFound)?);
    let target = folder.join(format!("{id}.eml"));
    if target.try_exists()? {
        return Ok(());
    }
    let path = folder.join(super::random_token());
    let mut out = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    writeln!(
        out,
        "To: {}\nSubject: {}\n\n{}",
        m.recipient, m.subject, m.body
    )?;
    out.sync_all()?;
    fs::rename(path, target)
}

async fn resend(id: &str, m: &Message) -> Outcome {
    let Ok(client) = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .build()
    else {
        return Outcome::Transient;
    };
    let Some(key) = setting("RESEND_KEY") else {
        return Outcome::Permanent("Missing Resend key");
    };
    let Ok(result) = request(&client, id, m, &key).send().await else {
        return Outcome::Transient;
    };
    match result.status().as_u16() {
        200..=299 => match result
            .json::<serde_json::Value>()
            .await
            .ok()
            .and_then(|v| v["id"].as_str().map(String::from))
        {
            Some(remote) => Outcome::Sent(Some(remote)),
            None => Outcome::Transient,
        },
        408 | 409 | 429 | 500..=599 => Outcome::Transient,
        _ => Outcome::Permanent("Provider declined message"),
    }
}

async fn smtp(id: &str, m: &Message) -> Outcome {
    let (Some(host), Some(name), Some(password)) = (
        setting("MAIL_HOST"),
        setting("MAIL_USERNAME"),
        setting("MAIL_PASSWORD"),
    ) else {
        return Outcome::Permanent("Missing SMTP settings");
    };
    let port = setting("MAIL_PORT")
        .and_then(|p| p.parse().ok())
        .unwrap_or(587);
    type Relay = AsyncSmtpTransport<Tokio1Executor>;
    let builder = if port == 465 {
        Relay::relay(&host)
    } else {
        Relay::starttls_relay(&host)
    };
    let Ok(builder) = builder else {
        return Outcome::Permanent("Invalid relay");
    };
    let relay = builder
        .port(port)
        .credentials(Credentials::new(name, password))
        .build();
    let (Ok(from), Ok(to)) = (m.from.parse(), m.recipient.parse()) else {
        return Outcome::Permanent("Invalid address");
    };
    let Ok(message) = lettre::Message::builder()
        .from(from)
        .to(to)
        .message_id(Some(format!("<{id}@suitemod.local>")))
        .subject(&m.subject)
        .body(m.body.clone())
    else {
        return Outcome::Permanent("Invalid message");
    };
    match relay.send(message).await {
        Ok(_) => Outcome::Sent(None),
        Err(e) if e.is_permanent() => Outcome::Permanent("Relay declined message"),
        Err(_) => Outcome::Transient,
    }
}

fn request(client: &reqwest::Client, id: &str, m: &Message, key: &str) -> reqwest::RequestBuilder {
    client.post("https://api.resend.com/emails").bearer_auth(key)
        .header("Idempotency-Key",id)
        .json(&serde_json::json!({"from":m.from,"to":[m.recipient],"subject":m.subject,"text":m.body}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_after_uncertain_acceptance_preserves_provider_request() {
        let client = reqwest::Client::new();
        let message = Message {
            recipient: "recipient@example.test".into(),
            subject: "Test".into(),
            body: "Test".into(),
            from: "mail@example.test".into(),
        };
        let build = || {
            request(&client, "unique-delivery", &message, "test")
                .build()
                .unwrap()
        };
        let first = build();
        let retry = build();
        assert_eq!(first.headers()["Idempotency-Key"], "unique-delivery");
        assert_eq!(first.headers(), retry.headers());
        assert_eq!(
            first.body().unwrap().as_bytes(),
            retry.body().unwrap().as_bytes()
        );
    }
}
