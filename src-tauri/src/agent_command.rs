//! Agent voice command delivery.
//!
//! A recording started with the agent command shortcut is
//! transcribed locally, deterministic word replacements are applied
//! (in the shared output pipeline), and the resulting text is sent
//! to a configured agent endpoint instead of being pasted. The
//! endpoint URL and its auth token come from the private declared
//! config (`config-private.toml`); nothing about a specific agent
//! product is baked into the code.
//!
//! The request is an HTTP POST of JSON
//! `{"text": "...", "source": "agent-voice-command"}` with the
//! token sent as a bearer token when one is set.

use crate::declared_config::PrivateConfig;

/// The `source` value sent with every agent command.
pub const AGENT_COMMAND_SOURCE: &str = "agent-voice-command";

/// Build the JSON payload for a finished agent command transcript.
pub fn build_payload(text: &str) -> serde_json::Value {
    serde_json::json!({
        "text": text,
        "source": AGENT_COMMAND_SOURCE,
    })
}

/// Why an agent command could not be delivered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentCommandError {
    /// No endpoint URL in the private config.
    NotConfigured,
    /// The request failed or the endpoint answered non-2xx.
    SendFailed(String),
}

impl std::fmt::Display for AgentCommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotConfigured => {
                write!(f, "No agent endpoint is configured in config-private.toml")
            }
            Self::SendFailed(e) => write!(f, "Agent command delivery failed: {e}"),
        }
    }
}

/// Send `text` to the configured agent endpoint. The caller keeps
/// the transcript in history either way; an `Err` here is surfaced
/// to the user through the notice system.
pub async fn send_agent_command(
    private: &PrivateConfig,
    text: &str,
) -> Result<(), AgentCommandError> {
    let endpoint = private
        .agent
        .endpoint_url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty())
        .ok_or(AgentCommandError::NotConfigured)?;

    let client = reqwest::Client::new();
    let mut request = client.post(endpoint).json(&build_payload(text));
    if let Some(token) = private
        .agent
        .auth_token
        .as_deref()
        .map(str::trim)
        .filter(|token| !token.is_empty())
    {
        request = request.bearer_auth(token);
    }
    let response = request
        .send()
        .await
        .map_err(|e| AgentCommandError::SendFailed(e.to_string()))?;
    if !response.status().is_success() {
        return Err(AgentCommandError::SendFailed(format!(
            "endpoint answered {}",
            response.status()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_shape() {
        let payload = build_payload("turn on the lights");
        assert_eq!(payload["text"], "turn on the lights");
        assert_eq!(payload["source"], "agent-voice-command");
    }

    #[tokio::test]
    async fn missing_endpoint_is_not_configured() {
        let private = PrivateConfig::default();
        let err = send_agent_command(&private, "hello").await.unwrap_err();
        assert_eq!(err, AgentCommandError::NotConfigured);
    }
}
