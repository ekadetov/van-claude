use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::types::{Conversation, ConversationStatus};

/// Persisted overrides: manually-moved statuses that survive restarts.
#[derive(serde::Serialize, serde::Deserialize, Default, Debug)]
pub(crate) struct PersistedOverrides {
    /// Maps session ID -> status string for manually-moved conversations.
    moves: HashMap<String, String>,
}

fn state_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".van-claude")
        .join("state.json")
}

#[derive(Debug, Default)]
pub struct AppState {
    conversations: HashMap<String, Conversation>,
}

impl AppState {
    /// Insert or update a conversation. Never overwrites status of manually-moved entries.
    pub fn upsert(&mut self, conv: Conversation) {
        if let Some(existing) = self.conversations.get(&conv.id) {
            if existing.manually_moved {
                // Preserve manual status; update everything else.
                let mut updated = conv;
                updated.status = existing.status.clone();
                updated.manually_moved = true;
                self.conversations.insert(updated.id.clone(), updated);
                return;
            }
        }
        self.conversations.insert(conv.id.clone(), conv);
    }

    pub fn remove(&mut self, id: &str) {
        self.conversations.remove(id);
    }

    pub fn move_conversation(&mut self, id: &str, new_status: ConversationStatus) {
        if let Some(conv) = self.conversations.get_mut(id) {
            conv.previous_status = Some(conv.status.clone());
            conv.status = new_status;
            conv.manually_moved = true;
        }
    }

    /// All conversations sorted by updated_at descending.
    pub fn get_all(&self) -> Vec<Conversation> {
        let mut v: Vec<Conversation> = self.conversations.values().cloned().collect();
        v.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        v
    }

    pub fn get(&self, id: &str) -> Option<&Conversation> {
        self.conversations.get(id)
    }

    /// Search conversations by query (case-insensitive title/description/last_message).
    pub fn search(&self, query: &str) -> Vec<String> {
        let q = query.to_lowercase();
        self.conversations
            .values()
            .filter(|c| {
                c.title.to_lowercase().contains(&q)
                    || c.description.to_lowercase().contains(&q)
                    || c.last_message.to_lowercase().contains(&q)
            })
            .map(|c| c.id.clone())
            .collect()
    }

    /// Persist manually-moved overrides to disk.
    pub fn flush(&self) -> std::io::Result<()> {
        let path = state_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let moves: HashMap<String, String> = self
            .conversations
            .values()
            .filter(|c| c.manually_moved)
            .map(|c| {
                (
                    c.id.clone(),
                    serde_json::to_string(&c.status).unwrap_or_default(),
                )
            })
            .collect();
        let overrides = PersistedOverrides { moves };
        let json = serde_json::to_string_pretty(&overrides).map_err(std::io::Error::other)?;
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, &path)
    }

    /// Restore persisted overrides and apply them to the given conversations.
    pub(crate) fn load_overrides(&self) -> PersistedOverrides {
        let path = state_path();
        if !path.exists() {
            return PersistedOverrides::default();
        }
        match std::fs::read_to_string(&path) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => PersistedOverrides::default(),
        }
    }

    /// Apply persisted overrides to a freshly-scanned conversation list.
    pub(crate) fn apply_overrides(&mut self, overrides: &PersistedOverrides) {
        for (id, status_str) in &overrides.moves {
            if let Some(conv) = self.conversations.get_mut(id) {
                match serde_json::from_str(status_str) {
                    Ok(status) => {
                        conv.status = status;
                        conv.manually_moved = true;
                    }
                    Err(e) => {
                        eprintln!(
                            "[van-claude] Failed to restore override for {id}: {e} (stored: {status_str})"
                        );
                    }
                }
            }
        }
    }
}

/// Thread-safe wrapper.
pub type SharedState = Arc<Mutex<AppState>>;

pub fn new_shared() -> SharedState {
    Arc::new(Mutex::new(AppState::default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ConversationCategory, ConversationStatus};

    fn make_conv(id: &str, status: ConversationStatus) -> Conversation {
        Conversation {
            id: id.into(),
            title: id.into(),
            description: "".into(),
            category: ConversationCategory::Task,
            status,
            previous_status: None,
            last_message: "".into(),
            agents: vec![],
            git_branch: None,
            has_error: false,
            error_message: None,
            is_interrupted: false,
            has_question: false,
            is_rate_limited: false,
            rate_limit_reset_display: None,
            rate_limit_reset_time: None,
            sidechain_steps: None,
            last_activity: None,
            last_status_text: None,
            created_at: "2024-01-01T00:00:00Z".into(),
            updated_at: "2024-01-01T00:00:00Z".into(),
            file_path: None,
            workspace_path: None,
            worktree_name: None,
            provider: "claude-code".into(),
            manually_moved: false,
        }
    }

    #[test]
    fn upsert_and_get_all() {
        let mut state = AppState::default();
        state.upsert(make_conv("a", ConversationStatus::Todo));
        state.upsert(make_conv("b", ConversationStatus::InProgress));
        assert_eq!(state.get_all().len(), 2);
    }

    #[test]
    fn move_conversation_sets_manually_moved() {
        let mut state = AppState::default();
        state.upsert(make_conv("a", ConversationStatus::Todo));
        state.move_conversation("a", ConversationStatus::Done);
        let conv = state.get("a").unwrap();
        assert!(matches!(conv.status, ConversationStatus::Done));
        assert!(conv.manually_moved);
    }

    #[test]
    fn upsert_does_not_overwrite_manually_moved_status() {
        let mut state = AppState::default();
        state.upsert(make_conv("a", ConversationStatus::Todo));
        state.move_conversation("a", ConversationStatus::Done);
        // File watcher update arrives with InProgress
        state.upsert(make_conv("a", ConversationStatus::InProgress));
        // Status should remain Done (manually moved)
        assert!(matches!(
            state.get("a").unwrap().status,
            ConversationStatus::Done
        ));
    }

    #[test]
    fn remove_deletes_conversation() {
        let mut state = AppState::default();
        state.upsert(make_conv("a", ConversationStatus::Todo));
        state.remove("a");
        assert!(state.get("a").is_none());
    }

    #[test]
    fn search_matches_title_case_insensitive() {
        let mut state = AppState::default();
        let mut c = make_conv("x", ConversationStatus::Todo);
        c.title = "Fix authentication bug".into();
        state.upsert(c);
        let ids = state.search("authentication");
        assert!(ids.contains(&"x".to_string()));
        let ids2 = state.search("AUTHENTICATION");
        assert!(ids2.contains(&"x".to_string()));
        let ids3 = state.search("unrelated");
        assert!(ids3.is_empty());
    }
}
