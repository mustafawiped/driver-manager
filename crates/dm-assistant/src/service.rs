//! The assistant service: one in-memory conversation and the request loop.
//!
//! History is append-only. Each response's content goes in as the assistant message
//! (after the fallback rule, [`api::history_content`]), followed by one user message with
//! every tool result. Earlier messages, the system prompt and the tool list are never
//! changed within a conversation; the only edit is cutting trailing messages to undo a
//! user message that failed, was refused or was stopped.

use dm_core::ts;
use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::Instant,
};

use dm_core::{
    assistant::{
        ASSISTANT_MODEL, AssistantEvent, AssistantRequest, AssistantSettings, AssistantStatus,
        AssistantStop, AssistantUsage, MAX_MESSAGE_CHARS, WebSource,
    },
    error::{AppError, ErrorCode},
};
use dm_net::CancelSignal;
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::{
    accumulate::{Accumulator, FinalMessage, merge_sources},
    api,
    key::ApiKey,
    prompt::system_prompt,
    sse::SseParser,
    tools::{self, Refs, Scrubber, World},
    transport::{ReplyBody, Transport},
};

/// API requests one user message may make (tool rounds and resumes included).
pub const MAX_REQUESTS: u32 = 12;
/// `pause_turn` resumes one user message may make.
pub const MAX_RESUMES: u32 = 5;

/// The tool result given to tool calls left unrun when the request cap is reached.
const LIMIT_RESULT: &str = "Not run: this reply reached the most tool rounds one message may use. Answer with what you have.";

/// An event sink: the Tauri channel in the app, a vector in tests.
pub type Emit<'a> = &'a mut (dyn FnMut(AssistantEvent) + Send);

/// The current conversation. `system` and `tools` are frozen when it starts.
#[derive(Debug, Clone)]
struct Conversation {
    system: String,
    tools: Vec<Value>,
    messages: Vec<Value>,
    container: Option<String>,
    refs: Refs,
    turns: u32,
}

impl Conversation {
    fn new(web_research: bool) -> Self {
        let mut tools = tools::client_tools();
        if web_research {
            tools.extend(api::server_tools());
        }
        Self {
            system: system_prompt(),
            tools,
            messages: Vec::new(),
            container: None,
            refs: Refs::default(),
            turns: 0,
        }
    }
}

#[derive(Debug, Default)]
struct Inner {
    conversation: Option<Conversation>,
    /// Set while a reply is being written; sending `true` stops it.
    running: Option<watch::Sender<bool>>,
}

pub struct Assistant {
    transport: Arc<dyn Transport>,
    inner: Mutex<Inner>,
}

impl std::fmt::Debug for Assistant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Assistant")
            .field("busy", &self.is_busy())
            .field("turns", &self.turns())
            .finish_non_exhaustive()
    }
}

/// How a reply ended.
enum End {
    Finished(AssistantStop),
    Failed(AppError),
}

/// Puts the conversation back as it was when the reply's future is dropped before it
/// finished, and always clears the busy flag.
struct RunGuard<'a> {
    assistant: &'a Assistant,
    restore: Option<Conversation>,
}

impl Drop for RunGuard<'_> {
    fn drop(&mut self) {
        let mut inner = self.assistant.lock();
        if let Some(conversation) = self.restore.take() {
            inner.conversation = Some(conversation);
        }
        inner.running = None;
    }
}

impl Assistant {
    pub fn new(transport: Arc<dyn Transport>) -> Self {
        Self {
            transport,
            inner: Mutex::new(Inner::default()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // A panic while the lock is held leaves plain data behind; keep using it.
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn is_busy(&self) -> bool {
        self.lock().running.is_some()
    }

    /// Messages in the current conversation (user and assistant turns).
    pub fn turns(&self) -> u32 {
        self.lock().conversation.as_ref().map_or(0, |c| c.turns)
    }

    pub fn status(&self, key_configured: bool, settings: &AssistantSettings) -> AssistantStatus {
        let inner = self.lock();
        AssistantStatus {
            key_configured,
            enabled: settings.enabled,
            web_research: settings.web_research,
            model: ASSISTANT_MODEL.to_owned(),
            busy: inner.running.is_some(),
            turns: inner.conversation.as_ref().map_or(0, |c| c.turns),
        }
    }

    /// Starts a new conversation. `Busy` while a reply is being written.
    pub fn reset(&self) -> Result<(), AppError> {
        let mut inner = self.lock();
        if inner.running.is_some() {
            return Err(busy());
        }
        inner.conversation = None;
        Ok(())
    }

    /// Stops the reply being written, if any. It ends with `Finished { Cancelled }`.
    pub fn cancel(&self) {
        if let Some(tx) = &self.lock().running {
            tx.send_replace(true);
        }
    }

    /// Checks a message before anything is sent: not empty, at most
    /// [`MAX_MESSAGE_CHARS`] characters.
    pub fn check_message(message: &str) -> Result<(), AppError> {
        if message.trim().is_empty() {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                ts!(tr: "Mesaj boş.", en: "The message is empty."),
            )
            .with_detail("the message is empty".to_owned()));
        }
        if message.chars().count() > MAX_MESSAGE_CHARS {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                ts!(tr: "Mesaj çok uzun. En fazla 8000 karakter yazabilirsiniz.", en: "The message is too long. You can write at most 8,000 characters."),
            )
            .with_detail(format!(
                "the message is longer than {MAX_MESSAGE_CHARS} characters"
            )));
        }
        Ok(())
    }

    /// Sends one user message and writes the reply through `emit`: `Started` first, then
    /// exactly one `Finished` or `Failed` last. An invalid message or a reply already
    /// running is refused with `Err` before any event. `web_research` applies when this
    /// message starts a new conversation.
    pub async fn send(
        &self,
        request: AssistantRequest,
        key: &ApiKey,
        web_research: bool,
        world: &dyn World,
        emit: Emit<'_>,
    ) -> Result<(), AppError> {
        Self::check_message(&request.message)?;
        let (cancel, mut conversation) = {
            let mut inner = self.lock();
            if inner.running.is_some() {
                return Err(busy());
            }
            let (tx, rx) = watch::channel(false);
            inner.running = Some(tx);
            let conversation = inner
                .conversation
                .take()
                .unwrap_or_else(|| Conversation::new(web_research));
            (rx, conversation)
        };
        let mut guard = RunGuard {
            assistant: self,
            restore: Some(conversation.clone()),
        };
        let started = Instant::now();
        let before = conversation.messages.len();
        emit(AssistantEvent::Started);

        let mut usage = AssistantUsage::default();
        let mut citations = Vec::new();
        let end = self
            .run(
                &mut conversation,
                &request,
                key,
                world,
                &cancel,
                &mut usage,
                &mut citations,
                emit,
            )
            .await;

        let kept = conversation.messages.len() > before;
        if kept {
            conversation.turns = conversation.turns.saturating_add(2);
        }
        let outcome = match &end {
            End::Finished(stop) => format!("{stop:?}"),
            End::Failed(e) => format!("failed {:?}", e.code),
        };
        tracing::info!(
            outcome,
            requests = usage.requests,
            input_tokens = usage.input_tokens,
            output_tokens = usage.output_tokens,
            cache_read_tokens = usage.cache_read_tokens,
            cache_write_tokens = usage.cache_write_tokens,
            history_messages = conversation.messages.len(),
            kept,
            elapsed_ms = started.elapsed().as_millis() as u64,
            "assistant reply ended"
        );
        // The conversation goes back, and the busy flag is cleared, before the last event:
        // a status read right after it sees the new turn count and not busy.
        guard.restore = Some(conversation);
        drop(guard);
        match end {
            End::Finished(stop) => {
                if !citations.is_empty() {
                    emit(AssistantEvent::Sources(citations));
                }
                emit(AssistantEvent::Finished { stop, usage });
            }
            End::Failed(error) => emit(AssistantEvent::Failed(error)),
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    async fn run(
        &self,
        conversation: &mut Conversation,
        request: &AssistantRequest,
        key: &ApiKey,
        world: &dyn World,
        cancel: &CancelSignal,
        usage: &mut AssistantUsage,
        citations: &mut Vec<WebSource>,
        emit: Emit<'_>,
    ) -> End {
        let start = conversation.messages.len();
        let undo = |conversation: &mut Conversation| conversation.messages.truncate(start);
        let first = Self::user_message(world, conversation, request);
        conversation.messages.push(first);

        let mut resumes = 0;
        loop {
            if *cancel.borrow() {
                undo(conversation);
                return End::Finished(AssistantStop::Cancelled);
            }
            let body = api::request_body(
                &conversation.system,
                &conversation.tools,
                &conversation.messages,
                conversation.container.as_deref(),
            );
            usage.requests += 1;
            let message = match self.request(&body, key, cancel, emit).await {
                Ok(message) => message,
                Err(error) => {
                    undo(conversation);
                    if *cancel.borrow() || error.code == ErrorCode::Cancelled {
                        return End::Finished(AssistantStop::Cancelled);
                    }
                    return End::Failed(error);
                }
            };
            usage.input_tokens += message.usage.input_tokens;
            usage.output_tokens += message.usage.output_tokens;
            usage.cache_read_tokens += message.usage.cache_read_tokens;
            usage.cache_write_tokens += message.usage.cache_write_tokens;
            if let Some(id) = &message.container {
                conversation.container = Some(id.clone());
            }
            merge_sources(citations, message.citations.iter().cloned());
            let content = api::history_content(&message.content);
            let at_cap = usage.requests >= MAX_REQUESTS;
            let reason = message.stop_reason.as_deref().unwrap_or_default();
            tracing::debug!(
                stop_reason = reason,
                blocks = message.content.len(),
                request = usage.requests,
                "assistant response"
            );
            match reason {
                "end_turn" | "stop_sequence" => {
                    push_assistant(conversation, content);
                    return End::Finished(AssistantStop::Done);
                }
                "tool_use" => {
                    let calls = api::tool_uses(&message.content);
                    push_assistant(conversation, content);
                    if calls.is_empty() {
                        // Nothing to answer: the turn stands as it is.
                        return End::Finished(AssistantStop::Done);
                    }
                    if at_cap {
                        let results = calls
                            .iter()
                            .map(|c| tool_result(c, LIMIT_RESULT.to_owned(), true))
                            .collect();
                        push_results(conversation, results);
                        return End::Finished(AssistantStop::ToolLimit);
                    }
                    let mut results = Vec::with_capacity(calls.len());
                    for call in &calls {
                        let name = call.get("name").and_then(Value::as_str).unwrap_or_default();
                        let input = call.get("input").cloned().unwrap_or_else(|| json!({}));
                        let outcome =
                            tools::run_tool(world, &mut conversation.refs, name, &input, emit)
                                .await;
                        results.push(tool_result(call, outcome.content, outcome.is_error));
                    }
                    if *cancel.borrow() {
                        undo(conversation);
                        return End::Finished(AssistantStop::Cancelled);
                    }
                    push_results(conversation, results);
                }
                "pause_turn" => {
                    resumes += 1;
                    if at_cap || resumes > MAX_RESUMES {
                        keep_if_complete(conversation, content, start);
                        return End::Finished(AssistantStop::ToolLimit);
                    }
                    push_assistant(conversation, content);
                }
                "max_tokens" => {
                    keep_if_complete(conversation, content, start);
                    return End::Finished(AssistantStop::TooLong);
                }
                "refusal" => {
                    undo(conversation);
                    return End::Finished(AssistantStop::Refused);
                }
                other => {
                    undo(conversation);
                    return End::Failed(
                        AppError::new(ErrorCode::Internal, ts!(tr: "Asistanın yanıtı okunamadı.", en: "The assistant's reply could not be read."))
                            .with_detail(format!("unexpected stop_reason `{other}`")),
                    );
                }
            }
        }
    }

    /// The user message: a note about the device the user is looking at, then the text.
    fn user_message(
        world: &dyn World,
        conversation: &mut Conversation,
        request: &AssistantRequest,
    ) -> Value {
        let mut content = Vec::new();
        if let Some(id) = &request.device_id {
            let snapshot = world.snapshot();
            let name = snapshot.as_ref().and_then(|s| {
                s.devices
                    .iter()
                    .find(|v| v.device.id.0.eq_ignore_ascii_case(&id.0))
                    .map(|v| v.device.name.clone())
            });
            if let Some(name) = name {
                let scrubber = Scrubber::new(
                    &world.private_strings(),
                    snapshot.as_ref(),
                    &mut conversation.refs,
                );
                let reference = conversation.refs.device(id);
                let name = tools::clip(&scrubber.text(&name), 120);
                content.push(json!({
                    "type": "text",
                    "text": format!("The user is looking at device {reference} ({name}).")
                }));
            }
        }
        content.push(json!({"type": "text", "text": request.message}));
        json!({"role": "user", "content": content})
    }

    /// One request: the answer's stream turned into a message, events emitted on the way.
    async fn request(
        &self,
        body: &Value,
        key: &ApiKey,
        cancel: &CancelSignal,
        emit: Emit<'_>,
    ) -> Result<FinalMessage, AppError> {
        let bytes = serde_json::to_vec(body).map_err(|e| {
            AppError::new(ErrorCode::Internal, ts!(tr: "Asistanın isteği hazırlanamadı.", en: "The assistant's request could not be prepared."))
                .with_detail(e.to_string())
        })?;
        let reply = self
            .transport
            .send(bytes, key, cancel.clone())
            .await
            .map_err(|e| api::net_error(&e))?;
        let mut source = match reply.body {
            ReplyBody::Error(body) => return Err(api::http_error(reply.status, &body)),
            ReplyBody::Stream(source) if (200..300).contains(&reply.status) => source,
            ReplyBody::Stream(_) => return Err(api::http_error(reply.status, b"")),
        };
        let mut parser = SseParser::new();
        let mut accumulator = Accumulator::new();
        while let Some(chunk) = source.next_chunk().await.map_err(|e| api::net_error(&e))? {
            let events = parser.push(&chunk).map_err(|e| {
                AppError::new(ErrorCode::Internal, ts!(tr: "Asistanın yanıtı okunamadı.", en: "The assistant's reply could not be read."))
                    .with_detail(e.to_string())
            })?;
            for event in events {
                accumulator
                    .handle(&event.data, &mut *emit)
                    .map_err(|e| api::stream_error(&e))?;
            }
        }
        accumulator.finish().map_err(|e| api::stream_error(&e))
    }
}

fn busy() -> AppError {
    AppError::new(
        ErrorCode::Busy,
        ts!(tr: "Asistan hâlâ yanıt yazıyor. Bitmesini bekleyin ya da durdurun.", en: "The assistant is still writing a reply. Wait for it to finish or stop it."),
    )
}

fn push_assistant(conversation: &mut Conversation, content: Vec<Value>) {
    conversation
        .messages
        .push(json!({"role": "assistant", "content": content}));
}

fn push_results(conversation: &mut Conversation, results: Vec<Value>) {
    conversation
        .messages
        .push(json!({"role": "user", "content": results}));
}

/// Keeps a reply that stopped early only if a new user message can follow it; otherwise
/// the whole exchange is undone.
fn keep_if_complete(conversation: &mut Conversation, content: Vec<Value>, start: usize) {
    if api::is_complete_turn(&content) {
        push_assistant(conversation, content);
    } else {
        conversation.messages.truncate(start);
    }
}

fn tool_result(call: &Value, content: String, is_error: bool) -> Value {
    let id = call.get("id").cloned().unwrap_or(Value::Null);
    let mut result = json!({"type": "tool_result", "tool_use_id": id, "content": content});
    if is_error {
        result["is_error"] = json!(true);
    }
    result
}
