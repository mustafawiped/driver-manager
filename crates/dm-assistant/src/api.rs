//! The Messages API request (D45): the body, the headers, the error mapping and the rules
//! for echoing a response back into the history.

use dm_core::ts;
use dm_core::{
    assistant::ASSISTANT_MODEL,
    error::{AppError, ErrorCode},
};
use dm_net::NetError;
use serde_json::{Map, Value, json};

use crate::accumulate::StreamError;

/// The endpoint. Its host is the allow-list's only `assistant` row.
pub const MESSAGES_URL: &str = "https://api.anthropic.com/v1/messages";

/// `anthropic-version`.
pub const API_VERSION: &str = "2026-10-21";

/// `anthropic-beta`: server-side fallback, thinking block binding, progress-update
/// thinking display.
pub const BETA_HEADER: &str = "server-side-fallback-2026-07-01,thinking-binding-controls-2026-08-01,thinking-display-updates-2026-08-18";

/// `max_tokens` of every request (streamed, so the size is safe).
pub const MAX_TOKENS: u32 = 64_000;

/// Web searches and fetches one request may make.
pub const WEB_MAX_USES: u32 = 5;

/// The server tools, when web research is on at the start of a conversation.
pub fn server_tools() -> Vec<Value> {
    vec![
        json!({"type": "web_search_20260318", "name": "web_search", "max_uses": WEB_MAX_USES}),
        json!({"type": "web_fetch_20260318", "name": "web_fetch", "max_uses": WEB_MAX_USES}),
    ]
}

/// The request body. `system` and `tools` are frozen for the conversation; `messages` is
/// the append-only history; `container` the last container ID any response returned.
pub fn request_body(
    system: &str,
    tools: &[Value],
    messages: &[Value],
    container: Option<&str>,
) -> Value {
    let mut body = Map::new();
    body.insert("model".into(), json!(ASSISTANT_MODEL));
    body.insert("max_tokens".into(), json!(MAX_TOKENS));
    body.insert("stream".into(), json!(true));
    body.insert("system".into(), json!([{"type": "text", "text": system}]));
    body.insert("tools".into(), Value::Array(tools.to_vec()));
    body.insert("messages".into(), Value::Array(messages.to_vec()));
    body.insert(
        "thinking".into(),
        json!({
            "type": "adaptive",
            "display": "updates",
            "block_binding": {"prefix_mismatch_behavior": "drop_block"}
        }),
    );
    body.insert("output_config".into(), json!({"effort": "medium"}));
    body.insert("fallbacks".into(), json!("default"));
    body.insert("cache_control".into(), json!({"type": "ephemeral"}));
    if let Some(id) = container {
        body.insert("container".into(), json!(id));
    }
    Value::Object(body)
}

fn block_type(block: &Value) -> &str {
    block
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// Index of the last `fallback` block, if the response switched models.
pub fn last_fallback(content: &[Value]) -> Option<usize> {
    content.iter().rposition(|b| block_type(b) == "fallback")
}

/// Block types the history keeps before a fallback block: plain text and the paired
/// server-tool blocks.
fn is_server_result(block: &Value) -> bool {
    block.get("tool_use_id").is_some() && block_type(block).ends_with("_tool_result")
}

/// The response's content as it goes into the history (the fallback rule): before the
/// last `fallback` block, only `text`, `server_tool_use` blocks whose result block is in
/// the response, those result blocks, and the fallback blocks stay; everything from the
/// last fallback block on stays. Without a fallback block the content is unchanged.
pub fn history_content(content: &[Value]) -> Vec<Value> {
    let Some(last) = last_fallback(content) else {
        return content.to_vec();
    };
    let result_ids: Vec<&str> = content
        .iter()
        .filter(|b| is_server_result(b))
        .filter_map(|b| b.get("tool_use_id").and_then(Value::as_str))
        .collect();
    let use_ids: Vec<&str> = content
        .iter()
        .filter(|b| block_type(b) == "server_tool_use")
        .filter_map(|b| b.get("id").and_then(Value::as_str))
        .collect();
    content
        .iter()
        .enumerate()
        .filter(|(i, b)| {
            *i >= last
                || match block_type(b) {
                    "text" | "fallback" => true,
                    "server_tool_use" => b
                        .get("id")
                        .and_then(Value::as_str)
                        .is_some_and(|id| result_ids.contains(&id)),
                    _ if is_server_result(b) => b
                        .get("tool_use_id")
                        .and_then(Value::as_str)
                        .is_some_and(|id| use_ids.contains(&id)),
                    _ => false,
                }
        })
        .map(|(_, b)| b.clone())
        .collect()
}

/// The `tool_use` blocks to run: only those after the last fallback block.
pub fn tool_uses(content: &[Value]) -> Vec<Value> {
    let from = last_fallback(content).map_or(0, |i| i + 1);
    content[from..]
        .iter()
        .filter(|b| block_type(b) == "tool_use")
        .cloned()
        .collect()
}

/// Whether `content` can stand as an assistant turn that a new user message follows: no
/// `tool_use` waiting for a result, no `server_tool_use` without its result, and no
/// `thinking` block without a signature (cut off mid-block).
pub fn is_complete_turn(content: &[Value]) -> bool {
    let results: Vec<&str> = content
        .iter()
        .filter(|b| is_server_result(b))
        .filter_map(|b| b.get("tool_use_id").and_then(Value::as_str))
        .collect();
    !content.is_empty()
        && content.iter().all(|b| match block_type(b) {
            "tool_use" => false,
            "server_tool_use" => b
                .get("id")
                .and_then(Value::as_str)
                .is_some_and(|id| results.contains(&id)),
            "thinking" => b
                .get("signature")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty()),
            _ => true,
        })
}

fn truncate(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((end, _)) => format!("{}...", &s[..end]),
        None => s.to_owned(),
    }
}

/// The `{"type":"error","error":{"type","message"}}` body of an error answer.
fn api_error(body: &[u8]) -> (String, String) {
    let parsed: Option<Value> = serde_json::from_slice(body).ok();
    let error = parsed.as_ref().and_then(|v| v.get("error"));
    let field = |k: &str| {
        error
            .and_then(|e| e.get(k))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    (field("type"), truncate(&field("message"), 500))
}

fn busy() -> &'static str {
    ts!(
        tr: "Anthropic'in hizmeti şu an yoğun. Biraz sonra yeniden deneyin.",
        en: "Anthropic's service is busy right now. Try again a little later.",
    )
}
fn rate_limited() -> &'static str {
    ts!(
        tr: "Anthropic'in istek sınırına ulaşıldı. Biraz sonra yeniden deneyin.",
        en: "Anthropic's request limit was reached. Try again a little later.",
    )
}

/// An HTTP error answer as the error the UI shows. The detail carries the status and the
/// API's error type, and for a 400 the API's message (it never contains the key).
pub fn http_error(status: u16, body: &[u8]) -> AppError {
    let (kind, message) = api_error(body);
    let detail = format!("HTTP {status} {kind}");
    match status {
        401 | 403 => AppError::new(
            ErrorCode::InvalidInput,
            ts!(tr: "Anthropic API anahtarını kabul etmedi. Ayarlar'dan anahtarı denetleyin.", en: "Anthropic did not accept the API key. Check the key in Settings."),
        )
        .with_detail(detail),
        400 => AppError::new(ErrorCode::InvalidInput, ts!(tr: "Anthropic isteği kabul etmedi.", en: "Anthropic did not accept the request."))
            .with_detail(format!("{detail}: {message}")),
        404 => AppError::new(
            ErrorCode::InvalidInput,
            ts!(tr: "Asistanın modeli bu API anahtarıyla kullanılamıyor.", en: "The assistant's model is not available with this API key."),
        )
        .with_detail(format!("{detail}: {message}")),
        413 => AppError::new(
            ErrorCode::InvalidInput,
            ts!(tr: "Sohbet çok uzadı. Yeni bir sohbet başlatın.", en: "The conversation is too long. Start a new conversation."),
        )
        .with_detail(detail),
        429 => AppError::new(ErrorCode::Network, rate_limited()).with_detail(detail),
        500..=599 => AppError::new(ErrorCode::Network, busy()).with_detail(detail),
        _ => AppError::new(ErrorCode::Internal, ts!(tr: "Anthropic bir hatayla yanıt verdi.", en: "Anthropic answered with an error."))
            .with_detail(format!("{detail}: {message}")),
    }
}

/// A failure of the stream itself.
pub fn stream_error(e: &StreamError) -> AppError {
    match e {
        StreamError::Api { kind, message } => {
            let detail = format!("stream error {kind}: {}", truncate(message, 500));
            match kind.as_str() {
                "overloaded_error" | "api_error" => {
                    AppError::new(ErrorCode::Network, busy()).with_detail(detail)
                }
                "rate_limit_error" => {
                    AppError::new(ErrorCode::Network, rate_limited()).with_detail(detail)
                }
                "invalid_request_error" => {
                    AppError::new(ErrorCode::InvalidInput, ts!(tr: "Anthropic isteği kabul etmedi.", en: "Anthropic did not accept the request."))
                        .with_detail(detail)
                }
                _ => AppError::new(ErrorCode::Internal, ts!(tr: "Anthropic bir hatayla yanıt verdi.", en: "Anthropic answered with an error."))
                    .with_detail(detail),
            }
        }
        StreamError::Incomplete => AppError::new(
            ErrorCode::Network,
            ts!(tr: "Anthropic ile bağlantı kesildi. Yeniden deneyin.", en: "The connection to Anthropic was lost. Try again."),
        )
        .with_detail(e.to_string()),
        StreamError::Protocol(_) => {
            AppError::new(ErrorCode::Internal, ts!(tr: "Asistanın yanıtı okunamadı.", en: "The assistant's reply could not be read."))
                .with_detail(e.to_string())
        }
    }
}

/// A transport failure (the request never got an answer, or the stream broke).
pub fn net_error(e: &NetError) -> AppError {
    let detail = e.to_string();
    match e {
        NetError::Blocked { .. } => AppError::new(
            ErrorCode::HostNotAllowed,
            ts!(tr: "Asistanın adresi izin listesinde değil.", en: "The assistant's address is not on the allow-list."),
        ),
        NetError::Network { .. }
        | NetError::Unavailable { .. }
        | NetError::RetryAfterTooLong { .. } => AppError::new(
            ErrorCode::Network,
            ts!(tr: "Anthropic'e ulaşılamadı. İnternet bağlantısını denetleyin.", en: "Anthropic could not be reached. Check the internet connection."),
        ),
        NetError::DeadlineExceeded => {
            AppError::new(ErrorCode::Network, ts!(tr: "Yanıt çok uzun sürdü. Yeniden deneyin.", en: "The reply took too long. Try again."))
        }
        NetError::Cancelled => AppError::new(ErrorCode::Cancelled, ts!(tr: "Yanıt durduruldu.", en: "The reply was stopped.")),
        _ => AppError::new(ErrorCode::Internal, ts!(tr: "Asistanın isteği başarısız oldu.", en: "The assistant's request failed.")),
    }
    .with_detail(detail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_has_exactly_the_documented_fields() {
        let tools = vec![json!({"name": "t"})];
        let messages = vec![json!({"role": "user", "content": "hi"})];
        let body = request_body("SYSTEM", &tools, &messages, None);
        let keys: Vec<&str> = body
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let mut expected = vec![
            "model",
            "max_tokens",
            "stream",
            "system",
            "tools",
            "messages",
            "thinking",
            "output_config",
            "fallbacks",
            "cache_control",
        ];
        expected.sort_unstable();
        let mut sorted = keys.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, expected);
        assert_eq!(body["model"], "claude-opus-5-5");
        assert_eq!(body["max_tokens"], 64_000);
        assert_eq!(body["stream"], true);
        assert_eq!(body["system"], json!([{"type": "text", "text": "SYSTEM"}]));
        assert_eq!(
            body["thinking"],
            json!({"type":"adaptive","display":"updates","block_binding":{"prefix_mismatch_behavior":"drop_block"}})
        );
        assert_eq!(body["output_config"], json!({"effort": "medium"}));
        assert_eq!(body["fallbacks"], "default");
        assert_eq!(body["cache_control"], json!({"type": "ephemeral"}));
        for banned in ["temperature", "top_p", "top_k", "tool_choice"] {
            assert!(body.get(banned).is_none());
        }
        let with = request_body("SYSTEM", &tools, &messages, Some("cntr_9"));
        assert_eq!(with["container"], "cntr_9");
    }

    #[test]
    fn server_tools_are_the_documented_shapes() {
        assert_eq!(
            server_tools(),
            vec![
                json!({"type":"web_search_20260318","name":"web_search","max_uses":5}),
                json!({"type":"web_fetch_20260318","name":"web_fetch","max_uses":5}),
            ]
        );
    }

    #[test]
    fn fallback_echo_keeps_text_paired_server_tools_and_everything_after() {
        let content = vec![
            json!({"type":"thinking","thinking":"","signature":"s1"}),
            json!({"type":"text","text":"Looking."}),
            json!({"type":"server_tool_use","id":"srv_1","name":"web_search","input":{"query":"q"}}),
            json!({"type":"web_search_tool_result","tool_use_id":"srv_1","content":[]}),
            json!({"type":"server_tool_use","id":"srv_2","name":"web_fetch","input":{"url":"u"}}),
            json!({"type":"redacted_thinking","data":"x"}),
            json!({"type":"tool_use","id":"toolu_1","name":"list_devices","input":{}}),
            json!({"type":"mystery_internal","x":1}),
            json!({"type":"fallback","from":{"model":"claude-opus-5-5"},"to":{"model":"claude-opus-5"}}),
            json!({"type":"thinking","thinking":"","signature":"s2"}),
            json!({"type":"tool_use","id":"toolu_2","name":"get_history","input":{}}),
        ];
        let kept = history_content(&content);
        let types: Vec<&str> = kept.iter().map(block_type).collect();
        assert_eq!(
            types,
            vec![
                "text",
                "server_tool_use",
                "web_search_tool_result",
                "fallback",
                "thinking",
                "tool_use"
            ]
        );
        assert_eq!(kept[1]["id"], "srv_1");
        let run = tool_uses(&content);
        assert_eq!(run.len(), 1);
        assert_eq!(run[0]["id"], "toolu_2");
        // Without a fallback nothing changes.
        let plain = vec![content[0].clone(), content[6].clone()];
        assert_eq!(history_content(&plain), plain);
        assert_eq!(tool_uses(&plain).len(), 1);
    }

    #[test]
    fn complete_turns() {
        assert!(is_complete_turn(&[json!({"type":"text","text":"x"})]));
        assert!(!is_complete_turn(&[]));
        assert!(!is_complete_turn(&[json!({"type":"tool_use","id":"t"})]));
        assert!(!is_complete_turn(&[
            json!({"type":"server_tool_use","id":"s"})
        ]));
        assert!(is_complete_turn(&[
            json!({"type":"server_tool_use","id":"s"}),
            json!({"type":"web_search_tool_result","tool_use_id":"s","content":[]}),
        ]));
        assert!(!is_complete_turn(&[
            json!({"type":"thinking","thinking":"","signature":""})
        ]));
    }

    #[test]
    fn http_errors_map_to_the_documented_codes() {
        let body = br#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
        let e = http_error(401, body);
        assert_eq!(e.code, ErrorCode::InvalidInput);
        assert_eq!(
            e.message,
            "Anthropic API anahtarını kabul etmedi. Ayarlar'dan anahtarı denetleyin."
        );
        assert!(!e.retriable);
        assert_eq!(http_error(403, b"").code, ErrorCode::InvalidInput);
        let bad = http_error(
            400,
            br#"{"type":"error","error":{"type":"invalid_request_error","message":"messages: bad"}}"#,
        );
        assert_eq!(bad.code, ErrorCode::InvalidInput);
        assert!(bad.detail.unwrap().contains("messages: bad"));
        assert_eq!(http_error(404, b"{}").code, ErrorCode::InvalidInput);
        assert_eq!(
            http_error(413, b"").message,
            "Sohbet çok uzadı. Yeni bir sohbet başlatın."
        );
        let limited = http_error(429, b"");
        assert_eq!(limited.code, ErrorCode::Network);
        assert!(limited.retriable);
        assert_eq!(limited.message, rate_limited());
        for status in [500, 502, 503, 504, 529] {
            let e = http_error(status, b"not json");
            assert_eq!(e.code, ErrorCode::Network, "{status}");
            assert!(e.retriable);
            assert_eq!(e.message, busy());
        }
        assert_eq!(http_error(418, b"").code, ErrorCode::Internal);
    }
}
