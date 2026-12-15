//! Declared configuration: two TOML files in the app config directory
//! are the source of truth for the settings this fork manages.
//!
//! - `config.toml` holds every non-private setting (shortcuts,
//!   microphone priority, word replacements, media auto-pause, the
//!   agent command shortcut, model and language defaults). It is
//!   meant to be version controlled, so a new machine gets the same
//!   setup by deploying the same file.
//! - `config-private.toml` holds private values only (the agent
//!   endpoint URL and its auth token). It is meant to be committed
//!   encrypted with git-crypt, never in plaintext.
//!
//! The config directory is the Tauri app config directory, unless
//! the `HECATONCHEIRES_CONFIG_DIR` environment variable points
//! somewhere else (for example at a checkout a deployment manages).
//!
//! Migration: when no `config.toml` exists, the existing
//! tauri-plugin-store settings load exactly as before. Where both
//! set a value, `config.toml` wins.

use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const DECLARED_CONFIG_FILE: &str = "config.toml";
pub const PRIVATE_CONFIG_FILE: &str = "config-private.toml";
pub const CONFIG_DIR_ENV: &str = "HECATONCHEIRES_CONFIG_DIR";

/// One deterministic word replacement rule: any of `variants`, matched
/// as a whole word case-insensitively, is replaced by `correct`
/// verbatim. See the replacements module for the matching semantics.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Type)]
pub struct ReplacementRule {
    pub correct: String,
    #[serde(default)]
    pub variants: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct MicrophoneConfig {
    /// Ordered microphone name patterns, highest priority first.
    /// A pattern matches a device when the device name contains it,
    /// case-insensitively (substring match).
    #[serde(default)]
    pub priority: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct MediaConfig {
    /// Pause playing media while a recording runs, and resume it
    /// afterwards, when true.
    #[serde(default)]
    pub auto_pause: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct DeclaredConfig {
    /// Default transcription model id, where the app has one.
    #[serde(default)]
    pub model: Option<String>,
    /// Default dictation language code.
    #[serde(default)]
    pub language: Option<String>,
    /// Shortcut id -> binding string, overlaid on the stored
    /// shortcut bindings (for example the agent command shortcut).
    #[serde(default)]
    pub shortcuts: HashMap<String, String>,
    #[serde(default)]
    pub microphones: MicrophoneConfig,
    #[serde(default)]
    pub media: MediaConfig,
    #[serde(default, rename = "replacements")]
    pub replacements: Vec<ReplacementRule>,
}

/// Private values, from `config-private.toml` only.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct PrivateConfig {
    #[serde(default)]
    pub agent: AgentPrivate,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct AgentPrivate {
    /// Endpoint the agent command text is POSTed to.
    #[serde(default)]
    pub endpoint_url: Option<String>,
    /// Bearer token for the endpoint, when it needs one.
    #[serde(default)]
    pub auth_token: Option<String>,
}

/// The directory the declared config files are read from and written
/// to: the env override when set, else the given app config dir.
pub fn config_dir(app_config_dir: &Path) -> PathBuf {
    match std::env::var(CONFIG_DIR_ENV) {
        Ok(dir) if !dir.trim().is_empty() => PathBuf::from(dir),
        _ => app_config_dir.to_path_buf(),
    }
}

/// Load `config.toml` from `dir`. A missing file is `Ok(None)`, which
/// is the migration path: stored settings then load unchanged.
pub fn load_declared(dir: &Path) -> Result<Option<DeclaredConfig>, String> {
    let path = dir.join(DECLARED_CONFIG_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let parsed: DeclaredConfig = toml::from_str(&text)
        .map_err(|e| format!("Failed to parse {}: {e}", path.display()))?;
    Ok(Some(parsed))
}

/// Load `config-private.toml` from `dir`. A missing file is
/// `Ok(None)`; private features then stay unconfigured.
pub fn load_private(dir: &Path) -> Result<Option<PrivateConfig>, String> {
    let path = dir.join(PRIVATE_CONFIG_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let parsed: PrivateConfig = toml::from_str(&text)
        .map_err(|e| format!("Failed to parse {}: {e}", path.display()))?;
    Ok(Some(parsed))
}

/// Write the private config back to `config-private.toml` in `dir`
/// (the Settings UI edits the agent endpoint through this).
pub fn write_private(dir: &Path, private: &PrivateConfig) -> Result<(), String> {
    let text = toml::to_string_pretty(private)
        .map_err(|e| format!("Failed to serialize private config: {e}"))?;
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("Failed to create {}: {e}", dir.display()))?;
    std::fs::write(dir.join(PRIVATE_CONFIG_FILE), text)
        .map_err(|e| format!("Failed to write private config: {e}"))
}

/// Serialize the declared subset of the app settings back to
/// `config.toml` in `dir`, so edits made in the Settings UI are
/// reflected in the version-controlled file.
pub fn write_declared_from_settings(
    dir: &Path,
    settings: &crate::settings::AppSettings,
) -> Result<(), String> {
    let declared = DeclaredConfig {
        model: Some(settings.selected_model.clone()),
        language: Some(settings.selected_language.clone()),
        shortcuts: settings
            .bindings
            .iter()
            .map(|(id, b)| (id.clone(), b.current_binding.clone()))
            .collect(),
        microphones: MicrophoneConfig {
            priority: settings.microphone_priority.clone(),
        },
        media: MediaConfig {
            auto_pause: settings.media_auto_pause,
        },
        replacements: settings.word_replacements.clone(),
    };
    let text = toml::to_string_pretty(&declared)
        .map_err(|e| format!("Failed to serialize declared config: {e}"))?;
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("Failed to create {}: {e}", dir.display()))?;
    std::fs::write(dir.join(DECLARED_CONFIG_FILE), text)
        .map_err(|e| format!("Failed to write declared config: {e}"))
}

/// Overlay a declared config onto loaded settings. Declared values
/// win where both set a value.
pub fn apply_declared(declared: &DeclaredConfig, settings: &mut crate::settings::AppSettings) {
    if let Some(model) = &declared.model {
        if !model.is_empty() {
            settings.selected_model = model.clone();
        }
    }
    if let Some(language) = &declared.language {
        if !language.is_empty() {
            settings.selected_language = language.clone();
        }
    }
    for (id, binding) in &declared.shortcuts {
        if let Some(existing) = settings.bindings.get_mut(id) {
            existing.current_binding = binding.clone();
        }
    }
    settings.microphone_priority = declared.microphones.priority.clone();
    settings.media_auto_pause = declared.media.auto_pause;
    settings.word_replacements = declared.replacements.clone();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_declared_config() {
        let text = r#"
model = "whisper-large"
language = "en"

[shortcuts]
agent_command = "ctrl+shift+a"

[microphones]
priority = ["Bluetooth", "Built-in"]

[media]
auto_pause = true

[[replacements]]
correct = "Verkada"
variants = ["verkata", "ricotta"]
"#;
        let parsed: DeclaredConfig = toml::from_str(text).unwrap();
        assert_eq!(parsed.model.as_deref(), Some("whisper-large"));
        assert_eq!(parsed.microphones.priority.len(), 2);
        assert!(parsed.media.auto_pause);
        assert_eq!(parsed.replacements[0].correct, "Verkada");
        assert_eq!(
            parsed.shortcuts.get("agent_command").map(|s| s.as_str()),
            Some("ctrl+shift+a")
        );
    }

    #[test]
    fn parses_private_config() {
        let text = r#"
[agent]
endpoint_url = "https://example.invalid/agent"
auth_token = "placeholder-token"
"#;
        let parsed: PrivateConfig = toml::from_str(text).unwrap();
        assert_eq!(
            parsed.agent.endpoint_url.as_deref(),
            Some("https://example.invalid/agent")
        );
        assert_eq!(parsed.agent.auth_token.as_deref(), Some("placeholder-token"));
    }

    #[test]
    fn missing_files_load_as_none() {
        let dir = std::env::temp_dir().join("hecatoncheires-no-such-config-dir");
        assert!(load_declared(&dir).unwrap().is_none());
        assert!(load_private(&dir).unwrap().is_none());
    }

    #[test]
    fn committed_repo_config_parses() {
        // The reference deployment file shipped in the repo root.
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../config.toml");
        let text = std::fs::read_to_string(&path).expect("repo config.toml must exist");
        let parsed: DeclaredConfig = toml::from_str(&text).expect("repo config.toml must parse");
        assert!(parsed.media.auto_pause, "committed config sets auto_pause");
        assert!(!parsed.replacements.is_empty());
    }

    #[test]
    fn example_private_config_parses() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../config-private.example.toml");
        let text = std::fs::read_to_string(&path).expect("example private config must exist");
        let parsed: PrivateConfig =
            toml::from_str(&text).expect("example private config must parse");
        assert!(parsed.agent.endpoint_url.is_some());
    }
}
