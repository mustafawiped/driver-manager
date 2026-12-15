//! The assistant (ARCHITECTURE.md 25, D45): a chat with Claude through the Anthropic
//! Messages API that explains this PC's devices, drivers, search results, history and
//! logs, and can research on the web. It is read-only: it can show the user a suggestion
//! to install or check candidates, which opens the normal plan and confirmation flow;
//! it never plans, installs or changes anything itself.
//!
//! The API key lives in the user's Windows credential store ([`crate::platform::SecretStore`]),
//! never in `settings.json`, never in a log line, and never goes back to the webview.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    error::AppError,
    ids::{CandidateId, DeviceId},
};

/// The model every assistant request uses.
pub const ASSISTANT_MODEL: &str = "claude-opus-5-5";

/// The credential-store name of the API key.
pub const API_KEY_SECRET: &str = "DriverManager/AnthropicApiKey";

/// Longest message the user can send, in characters.
pub const MAX_MESSAGE_CHARS: usize = 8_000;

/// Assistant preferences, part of [`crate::settings::Settings`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssistantSettings {
    /// The user turned the assistant on after reading what it sends (D45). Off by default;
    /// `assistant_send` refuses with `InvalidInput` until it is on and a key is stored.
    pub enabled: bool,
    /// Let the assistant search and read web pages (Anthropic's server-side web search
    /// and web fetch tools). Applies from the next conversation.
    pub web_research: bool,
}

impl Default for AssistantSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            web_research: true,
        }
    }
}

/// What the UI may know about the assistant. The key itself never leaves the backend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssistantStatus {
    pub key_configured: bool,
    pub enabled: bool,
    pub web_research: bool,
    /// [`ASSISTANT_MODEL`].
    pub model: String,
    /// A reply is being written now.
    pub busy: bool,
    /// Messages in the current conversation (user and assistant turns), 0 for a new one.
    pub turns: u32,
}

/// One user message. `device_id` names the device the user is looking at, if any; the
/// assistant is told about it without its instance ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssistantRequest {
    pub message: String,
    pub device_id: Option<DeviceId>,
}

/// A web page the assistant read or cited.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WebSource {
    pub title: String,
    pub url: String,
}

/// What a suggestion asks the user to review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SuggestionKind {
    /// Plan an install of the candidates (the user still confirms it, then UAC).
    Install,
    /// Plan a dry run: download, verify and let Windows rank, without installing.
    Check,
}

/// A button the assistant asks the UI to show. Every candidate was installable (or, for
/// `Check`, checkable) in the latest search when the suggestion was made; the plan
/// checks again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssistantSuggestion {
    pub kind: SuggestionKind,
    pub candidate_ids: Vec<CandidateId>,
    /// One line from the assistant: why.
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AssistantStop {
    /// The reply is complete.
    Done,
    /// The model declined (`stop_reason: refusal`, after any fallback model also did).
    Refused,
    /// The reply hit the output limit and was cut off.
    TooLong,
    /// The reply used the most tool rounds one message may use.
    ToolLimit,
    /// The user stopped it.
    Cancelled,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssistantUsage {
    #[ts(type = "number")]
    pub input_tokens: u64,
    #[ts(type = "number")]
    pub output_tokens: u64,
    #[ts(type = "number")]
    pub cache_read_tokens: u64,
    #[ts(type = "number")]
    pub cache_write_tokens: u64,
    /// API requests this reply made (tool rounds and resumes included).
    pub requests: u32,
}

/// Streamed over a Tauri `Channel<AssistantEvent>` while one reply is written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", content = "data", rename_all = "camelCase")]
#[ts(export)]
pub enum AssistantEvent {
    /// Always first.
    Started,
    /// More reply text, to append.
    Text(String),
    /// A short progress note the model wrote between steps (shown apart from the reply).
    Progress(String),
    /// The assistant read something on this PC; `detail` says what, in words.
    ToolUsed { tool: String, detail: String },
    /// The assistant searched the web.
    WebSearch { query: String },
    /// Pages the assistant found or read.
    Sources(Vec<WebSource>),
    /// A button to show under the reply.
    Suggestion(AssistantSuggestion),
    /// A declined part was continued by another model (server-side fallback).
    ModelSwitched { from: String, to: String },
    /// Always last on success.
    Finished {
        stop: AssistantStop,
        usage: AssistantUsage,
    },
    /// Always last on failure; the conversation is left as it was before the message.
    Failed(AppError),
}
