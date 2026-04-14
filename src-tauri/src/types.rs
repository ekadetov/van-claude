use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ConversationStatus {
    Todo,
    NeedsInput,
    InProgress,
    InReview,
    Done,
    Cancelled,
    Archived,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ConversationCategory {
    UserStory,
    Bug,
    Feature,
    Improvement,
    Task,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum SidechainStepStatus {
    Running,
    Completed,
    Failed,
    Idle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SidechainStep {
    pub status: SidechainStepStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastActivity {
    pub tool_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_hint: Option<String>,
    pub status: String, // "running" | "completed" | "failed"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub avatar: String,
    pub is_active: bool,
}

/// A single kanban card. `manually_moved` is internal only -- not sent to frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub description: String,
    pub category: ConversationCategory,
    pub status: ConversationStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_status: Option<ConversationStatus>,
    pub last_message: String,
    pub agents: Vec<Agent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git_branch: Option<String>,
    pub has_error: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    pub is_interrupted: bool,
    pub has_question: bool,
    pub is_rate_limited: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_limit_reset_display: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_limit_reset_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sidechain_steps: Option<Vec<SidechainStep>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_activity: Option<LastActivity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_status_text: Option<String>,
    pub created_at: String, // ISO 8601
    pub updated_at: String, // ISO 8601
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worktree_name: Option<String>,
    pub provider: String,
    /// Internal flag. Not serialized to frontend.
    #[serde(skip)]
    pub manually_moved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectManifest {
    pub encoded_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decoded_path: Option<String>,
    pub name: String,
    pub file_count: usize,
    pub enabled: bool,
    pub auto_excluded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclude_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexingProgress {
    pub phase: String, // "discovery" | "scanning" | "complete"
    pub total_projects: usize,
    pub scanned_projects: usize,
    pub total_files: usize,
    pub scanned_files: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_project: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversation_status_roundtrips_json() {
        let s = ConversationStatus::NeedsInput;
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(json, "\"needs-input\"");
        let back: ConversationStatus = serde_json::from_str(&json).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn conversation_serializes_camel_case() {
        let c = Conversation {
            id: "abc".into(),
            title: "Test".into(),
            description: "".into(),
            category: ConversationCategory::Task,
            status: ConversationStatus::InProgress,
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
        };
        let json = serde_json::to_value(&c).unwrap();
        assert!(
            json.get("hasError").is_some(),
            "expected camelCase hasError"
        );
        assert!(json.get("has_error").is_none(), "expected no snake_case");
        assert!(
            json.get("manually_moved").is_none(),
            "manually_moved must be skipped"
        );
    }
}
