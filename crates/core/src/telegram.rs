//! Local-only, explicit Telegram test. Credentials never enter runtime requests.
use crate::{Error, ErrorKind, Result};

fn valid_token(token: &str) -> bool {
    token.split_once(':').is_some_and(|(id, secret)| {
        !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit())
            && !secret.is_empty() && secret.len() <= 128
            && secret.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    })
}

fn valid_chat(chat: &str) -> bool {
    chat.parse::<i64>().is_ok_and(|id| id != 0)
}

/// Read only the environment of the local app; don't store or log the credentials.
pub fn test_message() -> Result<()> {
    notify(Notice::Test)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    Test,
    PluginReady,
    PluginFailed,
    PluginCancelled,
}

impl Notice {
    fn message(self) -> &'static str {
        match self {
            Self::Test => "Colab Playground: notification test",
            Self::PluginReady => "Colab Playground: plugin reported ready",
            Self::PluginFailed => "Colab Playground: plugin failed",
            Self::PluginCancelled => "Colab Playground: plugin cancelled",
        }
    }
}

pub fn notify(notice: Notice) -> Result<()> {
    let token = std::env::var("CPG_TELEGRAM_BOT_TOKEN").unwrap_or_default();
    let chat = std::env::var("CPG_TELEGRAM_CHAT_ID").unwrap_or_default();
    if !valid_token(&token) || !valid_chat(&chat) {
        return Err(Error::invalid("telegram", "set valid CPG_TELEGRAM_BOT_TOKEN and CPG_TELEGRAM_CHAT_ID"));
    }
    send(&token, &chat, notice.message())
}

#[cfg(feature = "http")]
fn send(token: &str, chat: &str, message: &str) -> Result<()> {
    use std::time::Duration;
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .max_redirects(0)
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let url = format!("https://api.telegram.org/bot{token}/sendMessage");
    let body = serde_json::json!({"chat_id": chat, "text": message});
    // Never propagate an HTTP error containing the token in the request URL.
    let failure = || Error::new(ErrorKind::Http).detail("Telegram notification request failed");
    let mut response = agent.post(&url)
        .header("Content-Type", "application/json")
        .send(body.to_string().as_bytes())
        .map_err(|_| failure())?;
    if !response.status().is_success() {
        return Err(failure());
    }
    let bytes = response.body_mut().with_config().limit(65536).read_to_vec()
        .map_err(|_| failure())?;
    let result: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| failure())?;
    if result.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
        return Err(failure());
    }
    Ok(())
}

#[cfg(not(feature = "http"))]
fn send(_: &str, _: &str, _: &str) -> Result<()> {
    Err(Error::new(ErrorKind::HttpUnavailable))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_are_strict_and_never_include_url_delimiters() {
        assert!(valid_token("123:AbC_-1"));
        assert!(!valid_token("123:abc/other"));
        assert!(!valid_token("123:abc?token"));
        assert!(!valid_token("x:abc"));
        assert!(valid_chat("-100123"));
        assert!(!valid_chat("0"));
        assert!(!valid_chat("123&text=x"));
    }
}
