use serde::{Deserialize, Serialize};
use std::path::PathBuf;

fn default_claude_code_path() -> String { "~/.claude".into() }
fn default_true() -> bool { true }
fn default_none_str() -> String { "none".into() }
fn default_auto_theme() -> String { "auto".into() }
fn default_monitored_workspace() -> MonitoredWorkspace { MonitoredWorkspace::Auto }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum MonitoredWorkspace {
    Auto,
    Single { path: String },
    Multi  { paths: Vec<String> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    #[serde(default = "default_claude_code_path")]
    pub claude_code_path: String,
    #[serde(default = "default_true")]
    pub show_task_description: bool,
    #[serde(default = "default_true")]
    pub show_task_latest: bool,
    #[serde(default = "default_true")]
    pub show_task_git_branch: bool,
    #[serde(default)]
    pub enable_summarization: bool,
    #[serde(default = "default_none_str")]
    pub image_generation_api: String,
    #[serde(default)]
    pub auto_restart_after_rate_limit: bool,
    #[serde(default = "default_monitored_workspace")]
    pub monitored_workspace: MonitoredWorkspace,
    #[serde(default = "default_auto_theme")]
    pub theme: String,
}

impl Default for Config {
    fn default() -> Self {
        serde_json::from_str("{}").unwrap()
    }
}

pub fn config_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".van-claude")
        .join("config.json")
}

pub fn load() -> Config {
    let path = config_path();
    if !path.exists() {
        return Config::default();
    }
    match std::fs::read_to_string(&path) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
        Err(_) => Config::default(),
    }
}

pub fn save(config: &Config) -> std::io::Result<()> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    std::fs::write(path, json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_has_expected_values() {
        let c = Config::default();
        assert_eq!(c.claude_code_path, "~/.claude");
        assert!(c.show_task_description);
        assert!(c.show_task_latest);
        assert_eq!(c.image_generation_api, "none");
        assert_eq!(c.theme, "auto");
    }

    #[test]
    fn partial_json_gets_defaults() {
        let c: Config = serde_json::from_str(r#"{"theme":"dark"}"#).unwrap();
        assert_eq!(c.theme, "dark");
        assert_eq!(c.claude_code_path, "~/.claude");
    }
}
