use serde::Deserialize;
use std::path::Path;

use crate::types::{
    Agent, Conversation, ConversationCategory, ConversationStatus, LastActivity, SidechainStep,
    SidechainStepStatus,
};

// ── Constants (from src/constants.ts) ────────────────────────────────

const MAX_TITLE_LEN: usize = 80;
const MAX_DESC_LEN: usize = 200;
const MAX_LAST_MSG_LEN: usize = 120;
const MAX_MARKUP_STRIP_LEN: usize = 10_000;
const RECENTLY_ACTIVE_MS: u64 = 2 * 60 * 1000; // 2 minutes

// ── JSONL data structures ─────────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonlEntry {
    #[serde(rename = "type")]
    entry_type: String,
    uuid: String,
    #[serde(default)]
    timestamp: Option<String>,
    session_id: Option<String>,
    #[serde(default)]
    parent_uuid: Option<String>,
    #[serde(default)]
    is_sidechain: bool,
    #[serde(default)]
    git_branch: Option<String>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    message: Option<ApiMessage>,
    #[serde(default)]
    tool_use_result: Option<ToolUseResult>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiMessage {
    role: String,
    #[serde(default)]
    content: Vec<ContentBlock>,
    #[serde(default)]
    stop_reason: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ContentBlock {
    #[serde(rename = "type")]
    block_type: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    input: Option<serde_json::Value>,
    #[serde(default)]
    content: Option<serde_json::Value>,
    #[serde(default)]
    tool_use_id: Option<String>,
    #[serde(default)]
    is_error: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct ToolUseResult {
    #[serde(default)]
    interrupted: Option<bool>,
}

// ── Intermediate parsed message ───────────────────────────────────────

#[derive(Debug, Clone)]
struct ParsedMessage {
    role: String,
    text_content: String,
    tool_uses: Vec<ToolUse>,
    timestamp: Option<String>,
    git_branch: Option<String>,
    has_error: bool,
    is_interrupted: bool,
    has_question: bool,
    is_rate_limited: bool,
    rate_limit_reset_display: Option<String>,
    rate_limit_reset_time: Option<String>,
    tool_result_hint: Option<String>,
}

#[derive(Debug, Clone)]
struct ToolUse {
    name: String,
    input: serde_json::Value,
}

// ── Sidechain tracking ────────────────────────────────────────────────

#[derive(Default)]
struct SidechainTracker {
    /// Maps uuid -> root parent uuid for tracing agent chains.
    uuid_to_root: std::collections::HashMap<String, String>,
    /// Latest step status per agent (keyed by root parent uuid).
    agent_status: std::collections::HashMap<String, SidechainStep>,
}

impl SidechainTracker {
    fn collect(&mut self, entry: &JsonlEntry) {
        let msg = match &entry.message {
            Some(m) => m,
            None => return,
        };
        let role = &msg.role;
        let content = &msg.content;

        let tool_use = content
            .iter()
            .find(|b| b.block_type == "tool_use" && b.name.is_some());
        let tool_result = content.iter().find(|b| b.block_type == "tool_result");
        let tool_name = tool_use.and_then(|b| b.name.clone());

        let step = if role == "assistant" && tool_use.is_some() {
            SidechainStep {
                status: SidechainStepStatus::Running,
                tool_name: tool_name.clone(),
            }
        } else if role == "user" && tool_result.is_some() {
            let is_error = tool_result.and_then(|b| b.is_error).unwrap_or(false);
            let result_text = tool_result
                .and_then(|b| b.content.as_ref())
                .and_then(|c| c.as_str())
                .unwrap_or("");
            let failed = is_error || result_text.to_lowercase().contains("error");
            let status = if failed {
                SidechainStepStatus::Failed
            } else {
                SidechainStepStatus::Completed
            };
            SidechainStep {
                status,
                tool_name: tool_name.clone(),
            }
        } else if role == "assistant"
            && content
                .iter()
                .any(|b| b.block_type == "text" && b.text.is_some())
        {
            SidechainStep {
                status: SidechainStepStatus::Completed,
                tool_name: None,
            }
        } else {
            return;
        };

        let parent_uuid = entry.parent_uuid.as_deref().unwrap_or("");
        let root_parent = if let Some(root) = self.uuid_to_root.get(parent_uuid) {
            root.to_string()
        } else {
            parent_uuid.to_string()
        };

        self.uuid_to_root
            .insert(entry.uuid.clone(), root_parent.clone());

        let existing = self.agent_status.get(&root_parent);
        let merged_tool_name = step
            .tool_name
            .clone()
            .or_else(|| existing.and_then(|e| e.tool_name.clone()));
        self.agent_status.insert(
            root_parent,
            SidechainStep {
                tool_name: merged_tool_name,
                ..step
            },
        );
    }

    fn steps(&self) -> Vec<SidechainStep> {
        self.agent_status.values().cloned().collect()
    }
}

// ── Workspace path encoding (mirrors ClaudeCodeWatcher.encodeWorkspacePath) ───

pub fn decode_project_dir_name(encoded: &str) -> String {
    format!("/{}", encoded.trim_start_matches('-').replace('-', "/"))
}

pub fn is_excluded_project_dir(encoded: &str) -> Option<String> {
    let decoded = decode_project_dir_name(encoded);
    let patterns = [
        ("/var/folders/", "macOS temp"),
        ("/tmp/", "Unix tmp"),
        ("\\Temp\\", "Windows Temp"),
        ("/.Trash/", "macOS Trash"),
    ];
    for (pat, reason) in &patterns {
        if decoded.contains(pat) {
            return Some(reason.to_string());
        }
    }
    None
}

// ── Text helpers ──────────────────────────────────────────────────────

/// Strip XML-like tags and their content. Mirrors ConversationParser.stripMarkupTags.
fn strip_markup_tags(text: &str) -> String {
    let capped = if text.len() > MAX_MARKUP_STRIP_LEN {
        &text[..text.floor_char_boundary(MAX_MARKUP_STRIP_LEN)]
    } else {
        text
    };
    // Simple iterative tag stripper (avoids regex dependency for now).
    // search_from tracks where to resume scanning so non-tag '<' (e.g. `< 5`)
    // don't stop the loop -- we skip past them and keep looking for real tags.
    let mut result = capped.to_string();
    let mut search_from = 0;
    loop {
        let Some(rel_start) = result[search_from..].find('<') else { break };
        let start = search_from + rel_start;
        let rest = &result[start + 1..];
        let tag_end = rest.find(['>', ' ', '\n']);
        if let Some(te) = tag_end {
            let tag_name = &rest[..te];
            if tag_name.chars().next().is_some_and(|c| c.is_alphabetic()) {
                let close_tag = format!("</{}>", tag_name);
                if let Some(close_pos) = result[start..].find(&close_tag) {
                    let end = start + close_pos + close_tag.len();
                    result.replace_range(start..end, "");
                    // search_from stays at `start` -- re-scan from same position
                    // after the removed content shifts everything left.
                    continue;
                }
            }
        }
        // Not a valid/matched tag -- advance past this '<' and keep scanning.
        search_from = start + 1;
    }
    result.trim().to_string()
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        let boundary = s.floor_char_boundary(max.saturating_sub(3));
        format!("{}...", &s[..boundary])
    }
}

fn extract_title(messages: &[ParsedMessage]) -> String {
    let first_user = messages
        .iter()
        .find(|m| m.role == "user" && !m.text_content.trim().is_empty());
    let Some(msg) = first_user else {
        return "Untitled Conversation".into();
    };
    let stripped = strip_markup_tags(msg.text_content.trim());
    if stripped.is_empty() {
        return "Untitled Conversation".into();
    }
    let first_line = stripped.lines().next().unwrap_or("").trim();
    truncate(first_line, MAX_TITLE_LEN)
}

fn extract_description(messages: &[ParsedMessage]) -> String {
    let first_assistant = messages
        .iter()
        .find(|m| m.role == "assistant" && !m.text_content.trim().is_empty());
    let Some(msg) = first_assistant else {
        return String::new();
    };
    let stripped = strip_markup_tags(msg.text_content.trim());
    if stripped.is_empty() {
        return String::new();
    }
    let first_para = stripped.split("\n\n").next().unwrap_or("").trim();
    truncate(first_para, MAX_DESC_LEN)
}

fn extract_last_message(messages: &[ParsedMessage]) -> String {
    let last_assistant = messages
        .iter()
        .rev()
        .find(|m| m.role == "assistant" && !m.text_content.trim().is_empty());
    let Some(msg) = last_assistant else {
        return String::new();
    };
    let stripped = strip_markup_tags(msg.text_content.trim());
    if stripped.is_empty() {
        return String::new();
    }
    let lines: Vec<&str> = stripped.lines().filter(|l| !l.trim().is_empty()).collect();
    let last_two = lines
        .iter()
        .rev()
        .take(2)
        .rev()
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    if last_two.len() > MAX_LAST_MSG_LEN {
        let start = last_two.len().saturating_sub(MAX_LAST_MSG_LEN - 6);
        let safe_start = last_two.floor_char_boundary(start);
        format!("[...] {}", &last_two[safe_start..])
    } else {
        last_two
    }
}

fn has_real_user_content(messages: &[ParsedMessage]) -> bool {
    messages
        .iter()
        .filter(|m| m.role == "user" && !m.text_content.trim().is_empty())
        .any(|m| !strip_markup_tags(m.text_content.trim()).is_empty())
}

fn extract_session_id(file_path: &Path) -> String {
    file_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string()
}

fn is_recently_active(messages: &[ParsedMessage]) -> bool {
    let Some(last) = messages.last() else {
        return false;
    };
    let Some(ts) = &last.timestamp else {
        return false;
    };
    if let Ok(t) = ts.parse::<chrono::DateTime<chrono::Utc>>() {
        let age = chrono::Utc::now().signed_duration_since(t);
        return age.num_milliseconds() >= 0 && age.num_milliseconds() < RECENTLY_ACTIVE_MS as i64;
    }
    false
}

// ── Rate limit detection ──────────────────────────────────────────────

fn detect_rate_limit(text: &str) -> Option<(String, String)> {
    // Pattern: "You've hit your limit...resets 10am (Europe/Zurich)"
    // Simplified Rust version without regex crate (add regex crate in Cargo.toml if needed)
    if !text.to_lowercase().contains("hit your limit") {
        return None;
    }
    // Find "resets HH:MMam/pm (TZ)"
    let lower = text.to_lowercase();
    let reset_pos = lower.find("resets")?;
    let after_resets = text[reset_pos + 6..].trim();
    // Extract time token (e.g. "10am" or "2:30pm")
    let time_end = after_resets.find(|c: char| c == '(')?;
    let time_str = after_resets[..time_end].trim();
    // Extract timezone
    let tz_start = after_resets.find('(')?;
    let tz_end = after_resets.find(')')?;
    let tz = after_resets[tz_start + 1..tz_end].trim();
    Some((time_str.to_string(), tz.to_string()))
}

// ── Status detection ──────────────────────────────────────────────────

fn detect_status(
    messages: &[ParsedMessage],
    sidechain_steps: &[SidechainStep],
) -> ConversationStatus {
    if messages.is_empty() {
        return ConversationStatus::Todo;
    }
    if !messages.iter().any(|m| m.role == "assistant") {
        return ConversationStatus::Todo;
    }

    let recent = &messages[messages.len().saturating_sub(3)..];

    if recent.iter().any(|m| m.has_error) {
        return ConversationStatus::NeedsInput;
    }

    // Active rate limit check
    if recent.iter().any(|m| m.is_rate_limited) {
        return ConversationStatus::NeedsInput;
    }

    let last_assistant = messages.iter().rev().find(|m| m.role == "assistant");
    if let Some(la) = last_assistant {
        let content = la.text_content.to_lowercase();
        if la
            .tool_uses
            .iter()
            .any(|t| t.name == "AskUserQuestion" || t.name == "ExitPlanMode")
        {
            return ConversationStatus::NeedsInput;
        }
        let question_patterns = [
            "would you like",
            "do you want",
            "shall i",
            "should i",
            "please confirm",
            "please approve",
        ];
        let last_msg = messages
            .last()
            .expect("messages is non-empty, checked at function entry");
        if question_patterns.iter().any(|p| content.contains(p)) && std::ptr::eq(la, last_msg) {
            return ConversationStatus::NeedsInput;
        }

        let has_running_agents = sidechain_steps
            .iter()
            .any(|s| matches!(s.status, SidechainStepStatus::Running));

        let done_patterns = [
            "all done",
            "all set",
            "completed",
            "finished",
            "successfully",
            "here's a summary",
        ];
        if !has_running_agents && done_patterns.iter().any(|p| content.contains(p)) {
            return ConversationStatus::InReview;
        }
        if has_running_agents {
            return ConversationStatus::InProgress;
        }
    }

    let last_msg = messages
        .last()
        .expect("messages is non-empty, checked at function entry");
    if last_msg.role == "user" {
        return ConversationStatus::InProgress;
    }
    if last_msg.role == "assistant" && !last_msg.tool_uses.is_empty() {
        return ConversationStatus::InProgress;
    }

    ConversationStatus::InReview
}

// ── Main parse function ───────────────────────────────────────────────

pub fn parse_file(file_path: &Path) -> Option<Conversation> {
    let content = std::fs::read_to_string(file_path).ok()?;
    if content.trim().is_empty() {
        return None;
    }

    let mut messages: Vec<ParsedMessage> = Vec::new();
    let mut sidechain_tracker = SidechainTracker::default();
    let mut first_timestamp: Option<String> = None;
    let mut last_timestamp: Option<String> = None;
    let mut git_branch: Option<String> = None;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let Ok(entry) = serde_json::from_str::<JsonlEntry>(trimmed) else {
            continue;
        };

        if let Some(ts) = &entry.timestamp {
            if first_timestamp.is_none() {
                first_timestamp = Some(ts.clone());
            }
            last_timestamp = Some(ts.clone());
        }
        if let Some(gb) = &entry.git_branch {
            if gb != "HEAD" {
                git_branch = Some(gb.clone());
            }
        }

        if entry.entry_type != "user" && entry.entry_type != "assistant" {
            continue;
        }
        let Some(msg) = &entry.message else { continue };

        if entry.is_sidechain {
            sidechain_tracker.collect(&entry);
            continue;
        }

        let parsed = parse_message(&entry, msg);
        if let Some(p) = parsed {
            messages.push(p);
        }
    }

    if messages.is_empty() {
        return None;
    }

    let title = extract_title(&messages);
    if title == "Untitled Conversation" && !has_real_user_content(&messages) {
        return None;
    }

    let description = extract_description(&messages);
    let last_message = extract_last_message(&messages);
    let sidechain_steps = sidechain_tracker.steps();
    let status = detect_status(&messages, &sidechain_steps);
    let has_error = has_recent_error(&messages);
    let is_interrupted = has_recent_interruption(&messages);
    let has_question = has_recent_question(&messages);
    let is_rate_limited = has_recent_rate_limit(&messages);
    let agents = detect_agents(&messages);
    let last_activity = extract_last_activity(&messages);
    let last_status_text = extract_last_status_text(&messages);
    let git_branch = git_branch.or_else(|| detect_git_branch_from_messages(&messages));
    let workspace_path = extract_workspace_path(file_path);

    Some(Conversation {
        id: extract_session_id(file_path),
        title,
        description,
        category: ConversationCategory::Task, // basic classifier: always Task for MVP
        status,
        previous_status: None,
        last_message,
        agents,
        git_branch,
        has_error,
        error_message: if has_error {
            Some(extract_error_message(&messages))
        } else {
            None
        },
        is_interrupted,
        has_question,
        is_rate_limited,
        rate_limit_reset_display: extract_rate_limit_display(&messages),
        rate_limit_reset_time: None, // TODO phase 2: parse reset time
        sidechain_steps: if sidechain_steps.is_empty() {
            None
        } else {
            Some(sidechain_steps)
        },
        last_activity,
        last_status_text,
        created_at: first_timestamp.unwrap_or_else(|| chrono::Utc::now().to_rfc3339()),
        updated_at: last_timestamp.unwrap_or_else(|| chrono::Utc::now().to_rfc3339()),
        file_path: file_path.to_str().map(String::from),
        workspace_path,
        worktree_name: None,
        provider: "claude-code".into(),
        manually_moved: false,
    })
}

fn parse_message(entry: &JsonlEntry, msg: &ApiMessage) -> Option<ParsedMessage> {
    if msg.role != "user" && msg.role != "assistant" {
        return None;
    }
    let mut text_parts: Vec<String> = Vec::new();
    let mut tool_uses: Vec<ToolUse> = Vec::new();
    let mut has_error = false;
    let mut is_interrupted = false;
    let mut has_question = false;
    let mut is_rate_limited = false;
    let mut rate_limit_reset_display: Option<String> = None;
    let mut tool_result_hint: Option<String> = None;

    for block in &msg.content {
        match block.block_type.as_str() {
            "text" => {
                if let Some(t) = &block.text {
                    if let Some((time_str, tz)) = detect_rate_limit(t) {
                        is_rate_limited = true;
                        rate_limit_reset_display = Some(format!("{} ({})", time_str, tz));
                    }
                    text_parts.push(t.clone());
                }
            }
            "tool_use" => {
                if let Some(name) = &block.name {
                    if name == "AskUserQuestion" || name == "ExitPlanMode" {
                        has_question = true;
                    }
                    tool_uses.push(ToolUse {
                        name: name.clone(),
                        input: block.input.clone().unwrap_or(serde_json::Value::Null),
                    });
                }
            }
            "tool_result" => {
                let result_text = match &block.content {
                    Some(serde_json::Value::String(s)) => s.clone(),
                    Some(serde_json::Value::Array(arr)) => arr
                        .iter()
                        .filter_map(|v| v.get("text").and_then(|t| t.as_str()).map(String::from))
                        .collect::<Vec<_>>()
                        .join("\n"),
                    _ => String::new(),
                };
                if result_text.to_lowercase().contains("tool interrupted") {
                    is_interrupted = true;
                }
                if result_text.to_lowercase().contains("api error:") {
                    has_error = true;
                }
                if !result_text.is_empty() {
                    let lines: Vec<&str> = result_text
                        .lines()
                        .filter(|l| !l.trim().is_empty())
                        .collect();
                    tool_result_hint = Some(if lines.len() > 3 {
                        format!("{} lines of output", lines.len())
                    } else {
                        let trimmed = result_text.trim();
                        let brief_len = trimmed.floor_char_boundary(100);
                        let brief = &trimmed[..brief_len];
                        brief.to_string()
                    });
                }
            }
            _ => {}
        }
    }

    if let Some(tur) = &entry.tool_use_result {
        if tur.interrupted.unwrap_or(false) {
            is_interrupted = true;
        }
    }

    Some(ParsedMessage {
        role: msg.role.clone(),
        text_content: text_parts.join("\n"),
        tool_uses,
        timestamp: entry.timestamp.clone(),
        git_branch: entry.git_branch.clone(),
        has_error,
        is_interrupted,
        has_question,
        is_rate_limited,
        rate_limit_reset_display,
        rate_limit_reset_time: None,
        tool_result_hint,
    })
}

fn has_recent_error(messages: &[ParsedMessage]) -> bool {
    let last_user_idx = messages.iter().rposition(|m| m.role == "user");
    let Some(idx) = last_user_idx else {
        return false;
    };
    messages[idx..].iter().any(|m| m.has_error)
}

fn has_recent_interruption(messages: &[ParsedMessage]) -> bool {
    let last_user_idx = messages.iter().rposition(|m| m.role == "user");
    if let Some(idx) = last_user_idx {
        if messages[idx..].iter().any(|m| m.is_interrupted) {
            return true;
        }
    }
    let Some(last) = messages.last() else {
        return false;
    };
    if last.role == "user" {
        let lower = last.text_content.to_lowercase();
        if lower.contains("interrupted by user") || lower.contains("request interrupted") {
            return true;
        }
    }
    if last.role == "assistant" && !last.tool_uses.is_empty() && !last.has_question {
        return !is_recently_active(messages);
    }
    false
}

fn has_recent_question(messages: &[ParsedMessage]) -> bool {
    if has_recent_interruption(messages) {
        return false;
    }
    let Some(last_assistant) = messages.iter().rev().find(|m| m.role == "assistant") else {
        return false;
    };
    if last_assistant.has_question {
        return true;
    }
    let trimmed = last_assistant.text_content.trim_end();
    let Some(last_line) = trimmed.lines().filter(|l| !l.trim().is_empty()).last() else {
        return false;
    };
    last_line.trim_end().ends_with('?')
}

fn has_recent_rate_limit(messages: &[ParsedMessage]) -> bool {
    let last_user_idx = messages.iter().rposition(|m| m.role == "user");
    let Some(idx) = last_user_idx else {
        return false;
    };
    messages[idx..].iter().any(|m| m.is_rate_limited)
}

fn extract_rate_limit_display(messages: &[ParsedMessage]) -> Option<String> {
    messages
        .iter()
        .rev()
        .find(|m| m.is_rate_limited)?
        .rate_limit_reset_display
        .clone()
}

fn detect_agents(messages: &[ParsedMessage]) -> Vec<Agent> {
    let is_active = is_recently_active(messages);
    let mut agents = vec![Agent {
        id: "claude-main".into(),
        name: "Claude".into(),
        avatar: String::new(),
        is_active,
    }];
    let mut seen = std::collections::HashSet::new();
    for msg in messages {
        for tool in &msg.tool_uses {
            if tool.name == "Task" {
                let subtype = tool
                    .input
                    .get("subagent_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if !subtype.is_empty() && seen.insert(subtype.to_string()) {
                    let desc = tool
                        .input
                        .get("description")
                        .and_then(|v| v.as_str())
                        .unwrap_or(subtype);
                    agents.push(Agent {
                        id: format!("agent-{}", subtype),
                        name: desc.into(),
                        avatar: String::new(),
                        is_active: false,
                    });
                }
            }
        }
    }
    agents
}

const DISPLAY_TOOLS: &[&str] = &[
    "Read",
    "Write",
    "Edit",
    "Grep",
    "Glob",
    "Bash",
    "Task",
    "WebSearch",
    "WebFetch",
    "AskUserQuestion",
    "NotebookEdit",
];

fn extract_last_activity(messages: &[ParsedMessage]) -> Option<LastActivity> {
    for (i, msg) in messages.iter().enumerate().rev() {
        if msg.role != "assistant" || msg.tool_uses.is_empty() {
            continue;
        }
        let display_tool = msg
            .tool_uses
            .iter()
            .rev()
            .find(|t| DISPLAY_TOOLS.contains(&t.name.as_str()))?;
        let summary = format_tool_summary(&display_tool.name, &display_tool.input);
        let next = messages.get(i + 1);
        let (status, output_hint) = if let Some(next_msg) = next {
            if next_msg.has_error || next_msg.is_interrupted {
                ("failed".to_string(), next_msg.tool_result_hint.clone())
            } else {
                ("completed".to_string(), next_msg.tool_result_hint.clone())
            }
        } else {
            ("running".to_string(), None)
        };
        return Some(LastActivity {
            tool_name: display_tool.name.clone(),
            summary,
            output_hint,
            status,
        });
    }
    None
}

fn format_tool_summary(tool_name: &str, input: &serde_json::Value) -> Option<String> {
    match tool_name {
        "Grep" => {
            let p = input.get("pattern").and_then(|v| v.as_str())?;
            let path = input.get("path").and_then(|v| v.as_str()).map(shorten_path);
            Some(if let Some(path) = path {
                format!("\"{}\" (in {})", p, path)
            } else {
                format!("\"{}\"", p)
            })
        }
        "Glob" => input
            .get("pattern")
            .and_then(|v| v.as_str())
            .map(|p| format!("\"{}\"", p)),
        "Read" | "Write" | "Edit" => input
            .get("file_path")
            .and_then(|v| v.as_str())
            .map(shorten_path),
        "Bash" => input.get("command").and_then(|v| v.as_str()).map(|c| {
            if c.len() > 80 {
                let b = c.floor_char_boundary(77);
                format!("{}...", &c[..b])
            } else {
                c.to_string()
            }
        }),
        "Task" => input
            .get("subagent_type")
            .and_then(|v| v.as_str())
            .map(String::from),
        "WebSearch" => input
            .get("query")
            .and_then(|v| v.as_str())
            .map(|q| format!("\"{}\"", q)),
        _ => None,
    }
}

fn shorten_path(p: &str) -> String {
    let parts: Vec<&str> = p.split('/').filter(|s| !s.is_empty()).collect();
    if parts.len() <= 2 {
        p.to_string()
    } else {
        format!(".../{}", parts[parts.len() - 2..].join("/"))
    }
}

fn extract_last_status_text(messages: &[ParsedMessage]) -> Option<String> {
    let start = messages.len().saturating_sub(4);
    for msg in &messages[start..] {
        if msg.is_interrupted {
            return Some("Tool interrupted".into());
        }
    }
    let last = messages.last()?;
    if last.role == "user" {
        let lower = last.text_content.to_lowercase();
        if lower.contains("interrupted by user") || lower.contains("request interrupted") {
            return Some("Interrupted".into());
        }
    }
    if last.role == "assistant" && !last.tool_uses.is_empty() && !last.has_question {
        if !is_recently_active(messages) {
            return Some("Interrupted".into());
        }
    }
    None
}

fn extract_error_message(messages: &[ParsedMessage]) -> String {
    for msg in messages.iter().rev().take(5) {
        if msg.has_error {
            let lower = msg.text_content.to_lowercase();
            if let Some(pos) = lower.find("api error:") {
                let snippet = &msg.text_content[pos..msg.text_content.len().min(pos + 100)];
                return snippet.to_string();
            }
            return "Tool interrupted".into();
        }
    }
    "An error occurred".into()
}

fn detect_git_branch_from_messages(messages: &[ParsedMessage]) -> Option<String> {
    for msg in messages.iter().rev() {
        if let Some(gb) = &msg.git_branch {
            if gb != "HEAD" {
                return Some(gb.clone());
            }
        }
    }
    None
}

/// Derive the workspace path from the encoded project directory name.
/// e.g. ~/.claude/projects/-Users-alice-myproject/session.jsonl -> /Users/alice/myproject
fn extract_workspace_path(file_path: &Path) -> Option<String> {
    let components: Vec<_> = file_path.components().collect();
    let projects_idx = components
        .iter()
        .position(|c| c.as_os_str() == "projects")?;
    let encoded = components.get(projects_idx + 1)?.as_os_str().to_str()?;
    Some(decode_project_dir_name(encoded))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_project_dir_name_basic() {
        assert_eq!(
            decode_project_dir_name("-Users-alice-myproject"),
            "/Users/alice/myproject"
        );
    }

    #[test]
    fn strip_markup_tags_removes_tags() {
        let input = "Hello <ide_opened_file>secret</ide_opened_file> world";
        let result = strip_markup_tags(input);
        assert_eq!(result, "Hello  world");
    }

    #[test]
    fn strip_markup_tags_continues_past_comparison_operator() {
        // A bare `<` that is not a tag (e.g. `< 5`) must not stop stripping
        // of real tags that appear later in the string.
        let input = "data < 5 and <secret>hidden</secret> end";
        let result = strip_markup_tags(input);
        assert!(!result.contains("hidden"), "tag content should be stripped");
        assert!(result.contains("< 5"), "comparison operator must be preserved");
    }

    #[test]
    fn strip_markup_tags_removes_multiple_tags() {
        let input = "<a>one</a> middle <b>two</b>";
        let result = strip_markup_tags(input);
        assert!(!result.contains("one"));
        assert!(!result.contains("two"));
        assert!(result.contains("middle"));
    }

    #[test]
    fn extract_title_uses_first_user_message() {
        let msgs = vec![ParsedMessage {
            role: "user".into(),
            text_content: "Fix the authentication bug".into(),
            tool_uses: vec![],
            timestamp: None,
            git_branch: None,
            has_error: false,
            is_interrupted: false,
            has_question: false,
            is_rate_limited: false,
            rate_limit_reset_display: None,
            rate_limit_reset_time: None,
            tool_result_hint: None,
        }];
        assert_eq!(extract_title(&msgs), "Fix the authentication bug");
    }

    #[test]
    fn detect_status_todo_when_no_assistant() {
        let msgs = vec![ParsedMessage {
            role: "user".into(),
            text_content: "Hello".into(),
            tool_uses: vec![],
            timestamp: None,
            git_branch: None,
            has_error: false,
            is_interrupted: false,
            has_question: false,
            is_rate_limited: false,
            rate_limit_reset_display: None,
            rate_limit_reset_time: None,
            tool_result_hint: None,
        }];
        assert!(matches!(
            detect_status(&msgs, &[]),
            ConversationStatus::Todo
        ));
    }

    #[test]
    fn is_excluded_detects_temp_dirs() {
        assert!(is_excluded_project_dir("-private-var-folders-abc").is_some()); // /var/folders/
        assert!(is_excluded_project_dir("-tmp-mysession").is_some()); // /tmp/
        assert!(is_excluded_project_dir("-Users-alice-.Trash-file").is_some()); // /.Trash/
        assert!(is_excluded_project_dir("-Users-alice-myproject").is_none());
    }

    /// BUG-T3: truncate must not panic on multi-byte UTF-8 input
    #[test]
    fn truncate_multibyte_does_not_panic() {
        // Emoji are 4 bytes each; slicing at byte 77 would land mid-codepoint
        let emoji_string: String = std::iter::repeat('🦀').take(30).collect(); // 120 bytes
        let result = truncate(&emoji_string, 80);
        assert!(result.ends_with("..."));
        assert!(result.is_ascii() || result.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '🦀'));
    }

    #[test]
    fn truncate_ascii_unchanged_when_short() {
        let s = "hello";
        assert_eq!(truncate(s, 80), "hello");
    }

    #[test]
    fn truncate_ascii_truncated_with_ellipsis() {
        let s = "a".repeat(100);
        let result = truncate(&s, 80);
        assert!(result.ends_with("..."));
        assert!(result.len() <= 80);
    }
}
