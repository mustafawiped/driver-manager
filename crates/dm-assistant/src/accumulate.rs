//! Turns the Messages API's stream events into the final message: its `content` blocks
//! exactly as the API built them (for the append-only history), the stop reason, usage,
//! and the container ID. Along the way it reports what the UI shows as it happens: reply
//! text, progress notes, web searches, sources and model switches.
//!
//! Blocks are read by `type`, never by position, and kept generically as JSON: a block of
//! an unknown type is kept verbatim. `text`, `tool_use`, `server_tool_use` and `thinking`
//! blocks are built from deltas; every other block arrives complete in
//! `content_block_start`. An unknown delta type fails the reply: guessing could corrupt a
//! block that must be replayed byte for byte.

use std::collections::BTreeMap;

use dm_core::assistant::{AssistantEvent, WebSource};
use serde_json::{Map, Value};

/// Why the stream could not be turned into a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamError {
    /// The API sent an `error` event: its `error.type` and `error.message`.
    Api { kind: String, message: String },
    /// The stream broke the protocol (unknown delta type, bad JSON, a delta for a block
    /// that was never started).
    Protocol(String),
    /// The stream ended before `message_stop`.
    Incomplete,
}

impl std::fmt::Display for StreamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Api { kind, message } => write!(f, "stream error {kind}: {message}"),
            Self::Protocol(detail) => write!(f, "unexpected stream: {detail}"),
            Self::Incomplete => f.write_str("the stream ended before message_stop"),
        }
    }
}

/// Token counts of one response.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResponseUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
}

/// One complete response.
#[derive(Debug, Clone, PartialEq)]
pub struct FinalMessage {
    /// Every content block, in index order, as the API built it.
    pub content: Vec<Value>,
    pub stop_reason: Option<String>,
    pub stop_details: Option<Value>,
    /// The container ID, when the response named one.
    pub container: Option<String>,
    pub usage: ResponseUsage,
    /// Pages cited by text blocks (`citations` with a `url`), deduplicated by URL.
    pub citations: Vec<WebSource>,
}

/// A block being built.
#[derive(Debug)]
struct Building {
    block: Map<String, Value>,
    /// `partial_json` of a `tool_use` or `server_tool_use` block, parsed at its stop.
    partial_json: String,
    done: bool,
}

#[derive(Debug, Default)]
pub struct Accumulator {
    blocks: BTreeMap<u64, Building>,
    stop_reason: Option<String>,
    stop_details: Option<Value>,
    container: Option<String>,
    usage: ResponseUsage,
    started: bool,
    stopped: bool,
}

fn u64_at(value: &Value, key: &str) -> u64 {
    value.get(key).and_then(Value::as_u64).unwrap_or(0)
}

/// A container named as a string or as an object with an `id`.
fn container_id(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(id) if !id.is_empty() => Some(id.clone()),
        Value::Object(o) => o
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .map(str::to_owned),
        _ => None,
    }
}

fn str_field<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

/// The pages a web search or web fetch result block names. An error result (an object
/// with `error_code` instead of a list) names none.
pub fn result_sources(block: &Value) -> Vec<WebSource> {
    let page = |v: &Value| -> Option<WebSource> {
        let url = str_field(v, "url")?;
        if !url.starts_with("https://") && !url.starts_with("http://") {
            return None;
        }
        Some(WebSource {
            title: str_field(v, "title")
                .filter(|t| !t.trim().is_empty())
                .unwrap_or(url)
                .to_owned(),
            url: url.to_owned(),
        })
    };
    match (str_field(block, "type"), block.get("content")) {
        (Some("web_search_tool_result"), Some(Value::Array(results))) => results
            .iter()
            .filter(|r| str_field(r, "type") == Some("web_search_result"))
            .filter_map(page)
            .collect(),
        (Some("web_fetch_tool_result"), Some(content @ Value::Object(_))) => {
            if str_field(content, "type") != Some("web_fetch_result") {
                return Vec::new();
            }
            // The fetched URL; the title, when given, is on the document.
            let title = content
                .get("content")
                .and_then(|d| str_field(d, "title"))
                .map(str::to_owned);
            page(content)
                .map(|mut p| {
                    if let Some(t) = title.filter(|t| !t.trim().is_empty()) {
                        p.title = t;
                    }
                    p
                })
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    }
}

/// Adds `more` to `list`, skipping URLs already in it.
pub fn merge_sources(list: &mut Vec<WebSource>, more: impl IntoIterator<Item = WebSource>) {
    for source in more {
        if !list.iter().any(|s| s.url == source.url) {
            list.push(source);
        }
    }
}

impl Accumulator {
    pub fn new() -> Self {
        Self::default()
    }

    /// One SSE event (`event` name and `data`). `emit` gets what the UI shows now.
    pub fn handle(
        &mut self,
        data: &str,
        emit: &mut dyn FnMut(AssistantEvent),
    ) -> Result<(), StreamError> {
        let event: Value = serde_json::from_str(data)
            .map_err(|e| StreamError::Protocol(format!("event data is not JSON: {e}")))?;
        let kind = str_field(&event, "type").unwrap_or_default();
        match kind {
            "message_start" => {
                let message = event.get("message").cloned().unwrap_or(Value::Null);
                if let Some(usage) = message.get("usage") {
                    self.usage.input_tokens = u64_at(usage, "input_tokens");
                    self.usage.cache_read_tokens = u64_at(usage, "cache_read_input_tokens");
                    self.usage.cache_write_tokens = u64_at(usage, "cache_creation_input_tokens");
                    self.usage.output_tokens = u64_at(usage, "output_tokens");
                }
                if let Some(id) = container_id(message.get("container")) {
                    self.container = Some(id);
                }
                self.started = true;
            }
            "content_block_start" => self.block_start(&event, emit)?,
            "content_block_delta" => self.block_delta(&event, emit)?,
            "content_block_stop" => self.block_stop(&event, emit)?,
            "message_delta" => {
                if let Some(delta) = event.get("delta") {
                    if let Some(reason) = str_field(delta, "stop_reason") {
                        self.stop_reason = Some(reason.to_owned());
                    }
                    if let Some(details) = delta.get("stop_details").filter(|d| !d.is_null()) {
                        self.stop_details = Some(details.clone());
                    }
                    if let Some(id) = container_id(delta.get("container")) {
                        self.container = Some(id);
                    }
                }
                if let Some(usage) = event.get("usage")
                    && let Some(out) = usage.get("output_tokens").and_then(Value::as_u64)
                {
                    // Cumulative for this response.
                    self.usage.output_tokens = out;
                }
            }
            "message_stop" => self.stopped = true,
            "error" => {
                let error = event.get("error").cloned().unwrap_or(Value::Null);
                return Err(StreamError::Api {
                    kind: str_field(&error, "type").unwrap_or("error").to_owned(),
                    message: str_field(&error, "message").unwrap_or_default().to_owned(),
                });
            }
            // `ping`, and event types added later, carry nothing this client uses.
            _ => {}
        }
        Ok(())
    }

    fn index(event: &Value) -> Result<u64, StreamError> {
        event
            .get("index")
            .and_then(Value::as_u64)
            .ok_or_else(|| StreamError::Protocol("a block event has no index".into()))
    }

    fn block_start(
        &mut self,
        event: &Value,
        emit: &mut dyn FnMut(AssistantEvent),
    ) -> Result<(), StreamError> {
        let index = Self::index(event)?;
        let Some(Value::Object(block)) = event.get("content_block") else {
            return Err(StreamError::Protocol(
                "content_block_start without a block".into(),
            ));
        };
        let block = block.clone();
        let built_from_deltas = matches!(
            block.get("type").and_then(Value::as_str),
            Some("text" | "tool_use" | "server_tool_use" | "thinking")
        );
        let as_value = Value::Object(block.clone());
        match str_field(&as_value, "type") {
            Some("web_search_tool_result" | "web_fetch_tool_result") => {
                let sources = result_sources(&as_value);
                if !sources.is_empty() {
                    emit(AssistantEvent::Sources(sources));
                }
            }
            Some("fallback") => {
                let model = |side: &str| {
                    as_value
                        .get(side)
                        .and_then(|s| str_field(s, "model"))
                        .unwrap_or("unknown")
                        .to_owned()
                };
                emit(AssistantEvent::ModelSwitched {
                    from: model("from"),
                    to: model("to"),
                });
            }
            Some("text") => {
                // A text block may start with text already in it.
                if let Some(text) = str_field(&as_value, "text").filter(|t| !t.is_empty()) {
                    emit(AssistantEvent::Text(text.to_owned()));
                }
            }
            _ => {}
        }
        if self.blocks.contains_key(&index) {
            return Err(StreamError::Protocol(format!(
                "block {index} started twice"
            )));
        }
        self.blocks.insert(
            index,
            Building {
                block,
                partial_json: String::new(),
                done: !built_from_deltas,
            },
        );
        Ok(())
    }

    fn block_delta(
        &mut self,
        event: &Value,
        emit: &mut dyn FnMut(AssistantEvent),
    ) -> Result<(), StreamError> {
        let index = Self::index(event)?;
        let building = self
            .blocks
            .get_mut(&index)
            .filter(|b| !b.done)
            .ok_or_else(|| StreamError::Protocol(format!("delta for block {index}, not open")))?;
        let delta = event
            .get("delta")
            .ok_or_else(|| StreamError::Protocol("content_block_delta without a delta".into()))?;
        let text_of = |key: &str| -> Result<String, StreamError> {
            str_field(delta, key)
                .map(str::to_owned)
                .ok_or_else(|| StreamError::Protocol(format!("delta without `{key}`")))
        };
        let append = |block: &mut Map<String, Value>, key: &str, more: &str| {
            let entry = block
                .entry(key.to_owned())
                .or_insert_with(|| Value::String(String::new()));
            if let Value::String(s) = entry {
                s.push_str(more);
            } else {
                *entry = Value::String(more.to_owned());
            }
        };
        match str_field(delta, "type").unwrap_or_default() {
            "text_delta" => {
                let text = text_of("text")?;
                append(&mut building.block, "text", &text);
                if !text.is_empty() {
                    emit(AssistantEvent::Text(text));
                }
            }
            "input_json_delta" => building.partial_json.push_str(&text_of("partial_json")?),
            "thinking_delta" => {
                let text = text_of("thinking")?;
                append(&mut building.block, "thinking", &text);
                if !text.trim().is_empty() {
                    emit(AssistantEvent::Progress(text));
                }
            }
            "signature_delta" => {
                let signature = text_of("signature")?;
                append(&mut building.block, "signature", &signature);
            }
            "citations_delta" => {
                let citation = delta.get("citation").cloned().ok_or_else(|| {
                    StreamError::Protocol("citations_delta without a citation".into())
                })?;
                let list = building
                    .block
                    .entry("citations".to_owned())
                    .or_insert_with(|| Value::Array(Vec::new()));
                match list {
                    Value::Array(items) => items.push(citation),
                    other => *other = Value::Array(vec![citation]),
                }
            }
            other => {
                return Err(StreamError::Protocol(format!(
                    "unknown delta type `{other}`"
                )));
            }
        }
        Ok(())
    }

    fn block_stop(
        &mut self,
        event: &Value,
        emit: &mut dyn FnMut(AssistantEvent),
    ) -> Result<(), StreamError> {
        let index = Self::index(event)?;
        let building = self
            .blocks
            .get_mut(&index)
            .ok_or_else(|| StreamError::Protocol(format!("stop for block {index}, not started")))?;
        let kind = building
            .block
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if matches!(kind.as_str(), "tool_use" | "server_tool_use") {
            let input = if building.partial_json.trim().is_empty() {
                // No input deltas: the start block's input (normally `{}`) stands.
                building
                    .block
                    .get("input")
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new()))
            } else {
                serde_json::from_str(&building.partial_json).map_err(|e| {
                    StreamError::Protocol(format!("tool input of block {index} is not JSON: {e}"))
                })?
            };
            building.block.insert("input".to_owned(), input);
            building.partial_json.clear();
            if kind == "server_tool_use"
                && building.block.get("name").and_then(Value::as_str) == Some("web_search")
            {
                let query = building
                    .block
                    .get("input")
                    .and_then(|i| str_field(i, "query"))
                    .unwrap_or_default()
                    .to_owned();
                emit(AssistantEvent::WebSearch { query });
            }
        }
        building.done = true;
        Ok(())
    }

    /// The complete message, once `message_stop` arrived.
    pub fn finish(self) -> Result<FinalMessage, StreamError> {
        if !self.started || !self.stopped {
            return Err(StreamError::Incomplete);
        }
        let mut citations = Vec::new();
        let mut content = Vec::with_capacity(self.blocks.len());
        for (_, building) in self.blocks {
            let block = Value::Object(building.block);
            if str_field(&block, "type") == Some("text")
                && let Some(Value::Array(cited)) = block.get("citations")
            {
                merge_sources(
                    &mut citations,
                    cited.iter().filter_map(|c| {
                        let url = str_field(c, "url")?;
                        Some(WebSource {
                            title: str_field(c, "title")
                                .filter(|t| !t.trim().is_empty())
                                .unwrap_or(url)
                                .to_owned(),
                            url: url.to_owned(),
                        })
                    }),
                );
            }
            content.push(block);
        }
        Ok(FinalMessage {
            content,
            stop_reason: self.stop_reason,
            stop_details: self.stop_details,
            container: self.container,
            usage: self.usage,
            citations,
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn run(events: &[Value]) -> (Result<FinalMessage, StreamError>, Vec<AssistantEvent>) {
        let mut acc = Accumulator::new();
        let mut seen = Vec::new();
        for e in events {
            if let Err(err) = acc.handle(&e.to_string(), &mut |ev| seen.push(ev)) {
                return (Err(err), seen);
            }
        }
        (acc.finish(), seen)
    }

    #[test]
    fn builds_text_thinking_and_tool_blocks_from_deltas() {
        let events = vec![
            json!({"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","content":[],"model":"claude-opus-5-5","usage":{"input_tokens":120,"cache_read_input_tokens":3000,"cache_creation_input_tokens":40,"output_tokens":1}}}),
            json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"Checking the device list."}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"EqQBCg=="}}),
            json!({"type":"content_block_stop","index":0}),
            json!({"type":"ping"}),
            json!({"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}),
            json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Let me "}}),
            json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"look."}}),
            json!({"type":"content_block_stop","index":1}),
            json!({"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"toolu_1","name":"list_devices","input":{}}}),
            json!({"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"{\"filter\":"}}),
            json!({"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"\"problems\"}"}}),
            json!({"type":"content_block_stop","index":2}),
            json!({"type":"content_block_start","index":3,"content_block":{"type":"tool_use","id":"toolu_2","name":"get_system_summary","input":{}}}),
            json!({"type":"content_block_stop","index":3}),
            json!({"type":"message_delta","delta":{"stop_reason":"tool_use","stop_sequence":null,"stop_details":null},"usage":{"output_tokens":87}}),
            json!({"type":"message_stop"}),
        ];
        let (message, seen) = run(&events);
        let message = message.unwrap();
        assert_eq!(message.stop_reason.as_deref(), Some("tool_use"));
        assert_eq!(
            message.content,
            vec![
                json!({"type":"thinking","thinking":"Checking the device list.","signature":"EqQBCg=="}),
                json!({"type":"text","text":"Let me look."}),
                json!({"type":"tool_use","id":"toolu_1","name":"list_devices","input":{"filter":"problems"}}),
                json!({"type":"tool_use","id":"toolu_2","name":"get_system_summary","input":{}}),
            ]
        );
        assert_eq!(
            message.usage,
            ResponseUsage {
                input_tokens: 120,
                output_tokens: 87,
                cache_read_tokens: 3000,
                cache_write_tokens: 40
            }
        );
        assert_eq!(
            seen,
            vec![
                AssistantEvent::Progress("Checking the device list.".into()),
                AssistantEvent::Text("Let me ".into()),
                AssistantEvent::Text("look.".into()),
            ]
        );
    }

    #[test]
    fn server_tools_sources_citations_fallback_and_unknown_blocks() {
        let events = vec![
            json!({"type":"message_start","message":{"usage":{"input_tokens":5,"output_tokens":0},"container":{"id":"cntr_1","expires_at":"2026-12-15T12:00:00Z"}}}),
            json!({"type":"content_block_start","index":0,"content_block":{"type":"server_tool_use","id":"srvtoolu_1","name":"web_search","input":{}}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"query\":\"Realtek 8168 driver\"}"}}),
            json!({"type":"content_block_stop","index":0}),
            json!({"type":"content_block_start","index":1,"content_block":{"type":"web_search_tool_result","tool_use_id":"srvtoolu_1","content":[
                {"type":"web_search_result","title":"Realtek downloads","url":"https://www.realtek.com/Download","encrypted_content":"abc","page_age":null},
                {"type":"web_search_result","title":"","url":"https://example.com/x","encrypted_content":"def"}
            ]}}),
            json!({"type":"content_block_stop","index":1}),
            json!({"type":"content_block_start","index":2,"content_block":{"type":"fallback","from":{"model":"claude-opus-5-5"},"to":{"model":"claude-opus-5"}}}),
            json!({"type":"content_block_stop","index":2}),
            json!({"type":"content_block_start","index":3,"content_block":{"type":"future_block","x":1}}),
            json!({"type":"content_block_stop","index":3}),
            json!({"type":"content_block_start","index":4,"content_block":{"type":"text","text":""}}),
            json!({"type":"content_block_delta","index":4,"delta":{"type":"citations_delta","citation":{"type":"web_search_result_location","url":"https://www.realtek.com/Download","title":"Realtek downloads","cited_text":"..."}}}),
            json!({"type":"content_block_delta","index":4,"delta":{"type":"text_delta","text":"Realtek has it."}}),
            json!({"type":"content_block_stop","index":4}),
            json!({"type":"content_block_start","index":5,"content_block":{"type":"web_fetch_tool_result","tool_use_id":"srvtoolu_2","content":{"type":"web_fetch_result","url":"https://www.realtek.com/page","content":{"type":"document","title":"Realtek page","source":{"type":"text","media_type":"text/plain","data":"..."}}}}}),
            json!({"type":"content_block_stop","index":5}),
            json!({"type":"message_delta","delta":{"stop_reason":"end_turn","container":{"id":"cntr_2"}},"usage":{"output_tokens":30}}),
            json!({"type":"message_stop"}),
        ];
        let (message, seen) = run(&events);
        let message = message.unwrap();
        assert_eq!(message.container.as_deref(), Some("cntr_2"));
        assert_eq!(message.content.len(), 6);
        assert_eq!(message.content[3], json!({"type":"future_block","x":1}));
        assert_eq!(
            message.content[0]["input"],
            json!({"query":"Realtek 8168 driver"})
        );
        assert_eq!(
            message.citations,
            vec![WebSource {
                title: "Realtek downloads".into(),
                url: "https://www.realtek.com/Download".into()
            }]
        );
        assert_eq!(
            seen,
            vec![
                AssistantEvent::WebSearch {
                    query: "Realtek 8168 driver".into()
                },
                AssistantEvent::Sources(vec![
                    WebSource {
                        title: "Realtek downloads".into(),
                        url: "https://www.realtek.com/Download".into()
                    },
                    WebSource {
                        title: "https://example.com/x".into(),
                        url: "https://example.com/x".into()
                    },
                ]),
                AssistantEvent::ModelSwitched {
                    from: "claude-opus-5-5".into(),
                    to: "claude-opus-5".into()
                },
                AssistantEvent::Text("Realtek has it.".into()),
                AssistantEvent::Sources(vec![WebSource {
                    title: "Realtek page".into(),
                    url: "https://www.realtek.com/page".into()
                }]),
            ]
        );
    }

    #[test]
    fn web_search_errors_name_no_sources() {
        let block = json!({"type":"web_search_tool_result","tool_use_id":"s","content":{"type":"web_search_tool_result_error","error_code":"max_uses_exceeded"}});
        assert!(result_sources(&block).is_empty());
        let fetch_error = json!({"type":"web_fetch_tool_result","tool_use_id":"s","content":{"type":"web_fetch_tool_error","error_code":"url_not_accessible"}});
        assert!(result_sources(&fetch_error).is_empty());
    }

    #[test]
    fn protocol_errors_fail_the_reply() {
        let start = json!({"type":"message_start","message":{"usage":{}}});
        let open = json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}});
        let unknown =
            json!({"type":"content_block_delta","index":0,"delta":{"type":"sparkle_delta","x":1}});
        let (r, _) = run(&[start.clone(), open.clone(), unknown]);
        assert!(matches!(r, Err(StreamError::Protocol(d)) if d.contains("sparkle_delta")));

        let tool = json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"t","name":"x","input":{}}});
        let bad = json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"a\":"}});
        let stop = json!({"type":"content_block_stop","index":0});
        let (r, _) = run(&[start.clone(), tool, bad, stop]);
        assert!(matches!(r, Err(StreamError::Protocol(_))));

        let orphan = json!({"type":"content_block_delta","index":7,"delta":{"type":"text_delta","text":"x"}});
        let (r, _) = run(&[start.clone(), orphan]);
        assert!(matches!(r, Err(StreamError::Protocol(_))));

        let error =
            json!({"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}});
        let (r, _) = run(&[start.clone(), open.clone(), error]);
        assert_eq!(
            r,
            Err(StreamError::Api {
                kind: "overloaded_error".into(),
                message: "Overloaded".into()
            })
        );

        // No message_stop.
        let (r, _) = run(&[start, open]);
        assert_eq!(r, Err(StreamError::Incomplete));
    }
}
