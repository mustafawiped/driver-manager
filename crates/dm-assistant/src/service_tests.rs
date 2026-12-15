//! The request loop against the scripted transport. No test reaches the network.

use std::sync::Arc;

use dm_core::{
    assistant::{
        AssistantEvent, AssistantRequest, AssistantSettings, AssistantStop, AssistantSuggestion,
        AssistantUsage, SuggestionKind, WebSource,
    },
    error::ErrorCode,
    ids::{CandidateId, DeviceId},
};
use serde_json::{Value, json};

use crate::{
    fake::{
        COMPUTER, FakeTransport, FakeWorld, NIC_ID, PROFILE, Scripted, USER, response, start, stop,
        text_block, thinking_block, tool_block,
    },
    key::ApiKey,
    service::{Assistant, MAX_REQUESTS},
};

const KEY: &str = "sk-ant-api03-test-key-0123456789";

fn key() -> ApiKey {
    ApiKey::parse(KEY).unwrap()
}

fn assistant(script: Vec<Scripted>) -> (Assistant, Arc<FakeTransport>) {
    let transport = FakeTransport::new(script);
    (Assistant::new(transport.clone()), transport)
}

fn request(message: &str) -> AssistantRequest {
    AssistantRequest {
        message: message.into(),
        device_id: None,
    }
}

async fn send_request(a: &Assistant, req: AssistantRequest, web: bool) -> Vec<AssistantEvent> {
    let mut events = Vec::new();
    a.send(req, &key(), web, &*FakeWorld::pc(), &mut |e| events.push(e))
        .await
        .expect("the message is accepted");
    events
}

async fn send(a: &Assistant, message: &str) -> Vec<AssistantEvent> {
    send_request(a, request(message), true).await
}

fn last(events: &[AssistantEvent]) -> &AssistantEvent {
    events.last().expect("events")
}

fn finished(events: &[AssistantEvent]) -> (AssistantStop, AssistantUsage) {
    assert_eq!(events[0], AssistantEvent::Started, "{events:?}");
    let ends = events
        .iter()
        .filter(|e| {
            matches!(
                e,
                AssistantEvent::Finished { .. } | AssistantEvent::Failed(_)
            )
        })
        .count();
    assert_eq!(ends, 1, "{events:?}");
    match last(events) {
        AssistantEvent::Finished { stop, usage } => (*stop, usage.clone()),
        other => panic!("not finished: {other:?}"),
    }
}

fn failed(events: &[AssistantEvent]) -> dm_core::error::AppError {
    assert_eq!(events[0], AssistantEvent::Started);
    match last(events) {
        AssistantEvent::Failed(e) => e.clone(),
        other => panic!("not failed: {other:?}"),
    }
}

fn messages(body: &Value) -> Vec<Value> {
    body["messages"].as_array().unwrap().clone()
}

fn texts(events: &[AssistantEvent]) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            AssistantEvent::Text(t) => Some(t.as_str()),
            _ => None,
        })
        .collect()
}

fn tool_details(events: &[AssistantEvent]) -> Vec<(String, String)> {
    events
        .iter()
        .filter_map(|e| match e {
            AssistantEvent::ToolUsed { tool, detail } => Some((tool.clone(), detail.clone())),
            _ => None,
        })
        .collect()
}

/// Asserts the append-only rule between consecutive requests: same system and tools, and
/// the earlier messages are a prefix of the later ones.
fn assert_append_only(bodies: &[Value]) {
    for pair in bodies.windows(2) {
        assert_eq!(pair[0]["system"], pair[1]["system"]);
        assert_eq!(pair[0]["tools"], pair[1]["tools"]);
        let (a, b) = (messages(&pair[0]), messages(&pair[1]));
        assert!(a.len() < b.len(), "history must grow");
        assert_eq!(a[..], b[..a.len()], "history is append-only");
    }
}

#[tokio::test]
async fn a_text_reply() {
    let (a, transport) = assistant(vec![Scripted::Events(response(
        vec![text_block(0, "Merhaba! ")],
        "end_turn",
    ))]);
    let events = send(&a, "Merhaba").await;
    let (stop, usage) = finished(&events);
    assert_eq!(stop, AssistantStop::Done);
    assert_eq!(texts(&events), "Merhaba! ");
    assert_eq!(
        usage,
        AssistantUsage {
            input_tokens: 100,
            output_tokens: 20,
            cache_read_tokens: 1000,
            cache_write_tokens: 10,
            requests: 1
        }
    );
    assert_eq!(a.turns(), 2);
    assert!(!a.is_busy());
    assert_eq!(*transport.keys.lock().unwrap(), vec![KEY.to_owned()]);
    let body = &transport.bodies()[0];
    assert_eq!(
        messages(body),
        vec![json!({"role":"user","content":[{"type":"text","text":"Merhaba"}]})]
    );
    let names: Vec<&str> = body["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        vec![
            "get_system_summary",
            "list_devices",
            "get_device_details",
            "get_history",
            "get_recent_log",
            "suggest_plan",
            "web_search",
            "web_fetch"
        ]
    );
    for banned in ["temperature", "top_p", "top_k", "tool_choice", "container"] {
        assert!(body.get(banned).is_none(), "{banned}");
    }
    let status = a.status(true, &AssistantSettings::default());
    assert_eq!(status.turns, 2);
    assert!(!status.busy);
    assert_eq!(status.model, "claude-opus-5-5");
}

#[tokio::test]
async fn without_web_research_no_server_tools_are_sent() {
    let (a, transport) = assistant(vec![Scripted::Events(response(
        vec![text_block(0, "ok")],
        "end_turn",
    ))]);
    send_request(&a, request("hi"), false).await;
    let tools = transport.bodies()[0]["tools"].as_array().unwrap().clone();
    assert_eq!(tools.len(), 6);
    assert!(tools.iter().all(|t| t.get("type").is_none()));
}

#[tokio::test]
async fn a_tool_round_appends_and_keeps_system_and_tools() {
    let first = response(
        vec![
            thinking_block(0, "Listing devices."),
            text_block(1, "Bakıyorum."),
            tool_block(2, "toolu_1", "list_devices", &json!({"filter":"problems"})),
            tool_block(3, "toolu_2", "get_system_summary", &json!({})),
            tool_block(4, "toolu_3", "get_recent_log", &json!({"level":"error"})),
            tool_block(5, "toolu_4", "get_history", &json!({"limit": 5})),
        ],
        "tool_use",
    );
    let mut second = vec![
        json!({"type":"message_start","message":{"usage":{"input_tokens":300,"cache_read_input_tokens":2000,"cache_creation_input_tokens":0,"output_tokens":1}}}),
    ];
    second.extend(text_block(0, "Ekran kartında sorun var."));
    second.extend(stop("end_turn", 40));
    let third = response(vec![text_block(0, "Tamam.")], "end_turn");
    let (a, transport) = assistant(vec![
        Scripted::Events(first),
        Scripted::Events(second),
        Scripted::Events(third),
    ]);

    let events = send(&a, "Sorunlu cihaz var mı?").await;
    let (stop, usage) = finished(&events);
    assert_eq!(stop, AssistantStop::Done);
    assert_eq!(
        usage,
        AssistantUsage {
            input_tokens: 400,
            output_tokens: 60,
            cache_read_tokens: 3000,
            cache_write_tokens: 10,
            requests: 2
        }
    );
    assert!(events.contains(&AssistantEvent::Progress("Listing devices.".into())));
    assert_eq!(
        tool_details(&events),
        vec![
            (
                "list_devices".into(),
                "Cihaz listesi okundu (sorunlu olanlar)".into()
            ),
            ("get_system_summary".into(), "Sistem özeti okundu".into()),
            (
                "get_recent_log".into(),
                "Son günlük kayıtları okundu (hatalar)".into()
            ),
            ("get_history".into(), "Kurulum geçmişi okundu".into()),
        ]
    );

    let bodies = transport.bodies();
    assert_eq!(bodies.len(), 2);
    let m = messages(&bodies[1]);
    assert_eq!(m.len(), 3);
    // The response's content, exactly as streamed.
    assert_eq!(
        m[1],
        json!({"role":"assistant","content":[
            {"type":"thinking","thinking":"Listing devices.","signature":"c2ln"},
            {"type":"text","text":"Bakıyorum."},
            {"type":"tool_use","id":"toolu_1","name":"list_devices","input":{"filter":"problems"}},
            {"type":"tool_use","id":"toolu_2","name":"get_system_summary","input":{}},
            {"type":"tool_use","id":"toolu_3","name":"get_recent_log","input":{"level":"error"}},
            {"type":"tool_use","id":"toolu_4","name":"get_history","input":{"limit":5}},
        ]})
    );
    // One user message with every result, in order.
    assert_eq!(m[2]["role"], "user");
    let results = m[2]["content"].as_array().unwrap();
    let ids: Vec<&str> = results
        .iter()
        .map(|r| r["tool_use_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["toolu_1", "toolu_2", "toolu_3", "toolu_4"]);
    assert!(
        results
            .iter()
            .all(|r| r["type"] == "tool_result" && r.get("is_error").is_none())
    );
    let devices: Value = serde_json::from_str(results[0]["content"].as_str().unwrap()).unwrap();
    assert_eq!(devices["total"], 1);
    assert_eq!(devices["devices"][0]["ref"], "d2");
    assert_eq!(devices["devices"][0]["problemCode"], 43);
    let summary: Value = serde_json::from_str(results[1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(summary["updatePolicy"]["wsusConfigured"], true);
    assert_eq!(summary["search"]["hasRun"], true);
    let log: Value = serde_json::from_str(results[2]["content"].as_str().unwrap()).unwrap();
    assert_eq!(log["count"], 1);
    assert_eq!(log["records"][0]["device"], "d1");
    assert!(
        log["records"][0]["message"]
            .as_str()
            .unwrap()
            .contains(r"device d1: could not write %USERPROFILE%\AppData"),
        "{log}"
    );

    // A second message continues the same history.
    let events = send(&a, "Teşekkürler").await;
    assert_eq!(finished(&events).0, AssistantStop::Done);
    let bodies = transport.bodies();
    assert_append_only(&bodies);
    let m = messages(&bodies[2]);
    assert_eq!(m.len(), 5);
    assert_eq!(
        m[3],
        json!({"role":"assistant","content":[{"type":"text","text":"Ekran kartında sorun var."}]})
    );
    assert_eq!(a.turns(), 4);

    // Nothing private reached the API.
    for raw in transport.raw.lock().unwrap().iter() {
        for private in [
            "4&2B7A3C5D",
            "4&1C3D2E7F",
            "5&2F4A1B3C",
            USER,
            COMPUTER,
            r"C:\\Users",
            "wsus.corp.example",
            "backups",
            KEY,
        ] {
            assert!(!raw.contains(private), "{private} was sent");
        }
    }
}

#[tokio::test]
async fn the_device_being_viewed_is_named_by_reference() {
    let (a, transport) = assistant(vec![Scripted::Events(response(
        vec![text_block(0, "ok")],
        "end_turn",
    ))]);
    send_request(
        &a,
        AssistantRequest {
            message: "Bu ne?".into(),
            device_id: Some(DeviceId::from(NIC_ID)),
        },
        true,
    )
    .await;
    assert_eq!(
        messages(&transport.bodies()[0])[0]["content"],
        json!([
            {"type":"text","text":"The user is looking at device d1 (Realtek PCIe GbE Family Controller)."},
            {"type":"text","text":"Bu ne?"}
        ])
    );
    assert!(!transport.raw.lock().unwrap()[0].contains("4&2B7A3C5D"));
}

#[tokio::test]
async fn pause_turn_resumes_without_a_new_user_message() {
    let paused = vec![
        start(50),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"server_tool_use","id":"srvtoolu_1","name":"web_search","input":{}}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"query\":\"RTX 3060 code 43\"}"}}),
        json!({"type":"content_block_stop","index":0}),
        json!({"type":"content_block_start","index":1,"content_block":{"type":"web_search_tool_result","tool_use_id":"srvtoolu_1","content":[{"type":"web_search_result","title":"NVIDIA support","url":"https://www.nvidia.com/support","encrypted_content":"x"}]}}),
        json!({"type":"content_block_stop","index":1}),
        json!({"type":"message_delta","delta":{"stop_reason":"pause_turn"},"usage":{"output_tokens":5}}),
        json!({"type":"message_stop"}),
    ];
    let mut cited = vec![start(60)];
    cited.extend(vec![
        json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"citations_delta","citation":{"type":"web_search_result_location","url":"https://www.nvidia.com/support","title":"NVIDIA support","cited_text":"..."}}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"NVIDIA sürücüsünü yeniden kurun."}}),
        json!({"type":"content_block_stop","index":0}),
    ]);
    cited.extend(stop("end_turn", 9));
    let (a, transport) = assistant(vec![Scripted::Events(paused), Scripted::Events(cited)]);
    let events = send(&a, "Kod 43 nedir?").await;
    let (stop, usage) = finished(&events);
    assert_eq!(stop, AssistantStop::Done);
    assert_eq!(usage.requests, 2);
    let nvidia = WebSource {
        title: "NVIDIA support".into(),
        url: "https://www.nvidia.com/support".into(),
    };
    assert!(events.contains(&AssistantEvent::WebSearch {
        query: "RTX 3060 code 43".into()
    }));
    assert!(events.contains(&AssistantEvent::Sources(vec![nvidia.clone()])));
    // The cited pages come once more, just before Finished.
    assert_eq!(
        events[events.len() - 2],
        AssistantEvent::Sources(vec![nvidia])
    );
    let bodies = transport.bodies();
    assert_append_only(&bodies);
    let m = messages(&bodies[1]);
    assert_eq!(m.len(), 2, "no extra user message after pause_turn");
    assert_eq!(m[1]["role"], "assistant");
    assert_eq!(m[1]["content"][0]["type"], "server_tool_use");
    assert_eq!(m[1]["content"][1]["type"], "web_search_tool_result");
}

#[tokio::test]
async fn too_many_pause_turns_end_with_the_tool_limit() {
    let paused = || Scripted::Events(response(vec![text_block(0, "searching")], "pause_turn"));
    let (a, transport) = assistant((0..6).map(|_| paused()).collect());
    let events = send(&a, "x").await;
    assert_eq!(finished(&events).0, AssistantStop::ToolLimit);
    assert_eq!(transport.bodies().len(), 6);
    // The text-only replies are complete turns, so they stay.
    assert_eq!(a.turns(), 2);
}

#[tokio::test]
async fn a_refusal_removes_the_message() {
    let (a, transport) = assistant(vec![
        Scripted::Events(response(vec![text_block(0, "Selam.")], "end_turn")),
        Scripted::Events(response(vec![text_block(0, "Bunu")], "refusal")),
        Scripted::Events(response(vec![text_block(0, "Tamam.")], "end_turn")),
    ]);
    send(&a, "Selam").await;
    let events = send(&a, "yasak bir şey").await;
    assert_eq!(finished(&events).0, AssistantStop::Refused);
    assert_eq!(a.turns(), 2);
    send(&a, "Başka bir soru").await;
    let bodies = transport.bodies();
    let m = messages(&bodies[2]);
    assert_eq!(m.len(), 3);
    assert_eq!(m[2]["content"][0]["text"], "Başka bir soru");
    assert_eq!(m[..2], messages(&bodies[1])[..2]);
}

#[tokio::test]
async fn max_tokens_keeps_a_complete_text_reply_and_drops_a_cut_tool_call() {
    let (a, transport) = assistant(vec![
        Scripted::Events(response(
            vec![text_block(0, "Uzun bir yanıt")],
            "max_tokens",
        )),
        Scripted::Events(response(
            vec![
                text_block(0, "x"),
                vec![
                    json!({"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"toolu_cut","name":"get_history","input":{}}}),
                    json!({"type":"content_block_stop","index":1}),
                ],
            ],
            "max_tokens",
        )),
        Scripted::Events(response(vec![text_block(0, "ok")], "end_turn")),
    ]);
    let events = send(&a, "uzun anlat").await;
    assert_eq!(finished(&events).0, AssistantStop::TooLong);
    assert_eq!(a.turns(), 2);
    let events = send(&a, "devam").await;
    assert_eq!(finished(&events).0, AssistantStop::TooLong);
    assert!(
        tool_details(&events).is_empty(),
        "no tool runs after max_tokens"
    );
    assert_eq!(a.turns(), 2, "the cut reply was undone");
    send(&a, "son").await;
    let m = messages(&transport.bodies()[2]);
    assert_eq!(m.len(), 3);
    assert_eq!(m[1]["content"][0]["text"], "Uzun bir yanıt");
    assert_eq!(m[2]["content"][0]["text"], "son");
}

#[tokio::test]
async fn a_fallback_drops_unreplayable_blocks_and_runs_only_later_tools() {
    let switched = response(
        vec![
            thinking_block(0, "thinking"),
            tool_block(1, "toolu_before", "get_history", &json!({})),
            vec![
                json!({"type":"content_block_start","index":2,"content_block":{"type":"fallback","from":{"model":"claude-opus-5-5"},"to":{"model":"claude-opus-5"}}}),
                json!({"type":"content_block_stop","index":2}),
            ],
            text_block(3, "Devam ediyorum."),
            tool_block(4, "toolu_after", "get_system_summary", &json!({})),
        ],
        "tool_use",
    );
    let (a, transport) = assistant(vec![
        Scripted::Events(switched),
        Scripted::Events(response(vec![text_block(0, "Bitti.")], "end_turn")),
    ]);
    let events = send(&a, "x").await;
    assert_eq!(finished(&events).0, AssistantStop::Done);
    assert!(events.contains(&AssistantEvent::ModelSwitched {
        from: "claude-opus-5-5".into(),
        to: "claude-opus-5".into()
    }));
    assert_eq!(
        tool_details(&events),
        vec![("get_system_summary".into(), "Sistem özeti okundu".into())]
    );
    let m = messages(&transport.bodies()[1]);
    let kept: Vec<&str> = m[1]["content"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["type"].as_str().unwrap())
        .collect();
    assert_eq!(kept, vec!["fallback", "text", "tool_use"]);
    assert_eq!(m[1]["content"][2]["id"], "toolu_after");
    let results = m[2]["content"].as_array().unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["tool_use_id"], "toolu_after");
}

#[tokio::test]
async fn suggest_plan_accepts_installable_candidates_and_rejects_others() {
    let (a, transport) = assistant(vec![
        Scripted::Events(response(
            vec![tool_block(
                0,
                "t1",
                "get_device_details",
                &json!({"device":"d1"}),
            )],
            "tool_use",
        )),
        Scripted::Events(response(
            vec![
                tool_block(
                    0,
                    "t2",
                    "suggest_plan",
                    &json!({"kind":"install","candidates":["c1"],"reason":"Daha yeni ve WHQL imzalı."}),
                ),
                tool_block(
                    1,
                    "t3",
                    "suggest_plan",
                    &json!({"kind":"install","candidates":["c2"],"reason":"Belki."}),
                ),
                tool_block(
                    2,
                    "t4",
                    "suggest_plan",
                    &json!({"kind":"check","candidates":["c2"],"reason":"Önce denetleyelim."}),
                ),
                tool_block(
                    3,
                    "t5",
                    "suggest_plan",
                    &json!({"kind":"install","candidates":["c99"],"reason":"x"}),
                ),
                tool_block(
                    4,
                    "t6",
                    "suggest_plan",
                    &json!({"kind":"install","candidates":["c1","c2"],"reason":"ikisi"}),
                ),
                tool_block(
                    5,
                    "t7",
                    "suggest_plan",
                    &json!({"kind":"install","candidates":["c1"],"reason":"x","extra":1}),
                ),
            ],
            "tool_use",
        )),
        Scripted::Events(response(vec![text_block(0, "Önerim hazır.")], "end_turn")),
    ]);
    let events = send(&a, "Ağ sürücüsünü güncelleyeyim mi?").await;
    assert_eq!(finished(&events).0, AssistantStop::Done);
    let suggestions: Vec<&AssistantSuggestion> = events
        .iter()
        .filter_map(|e| match e {
            AssistantEvent::Suggestion(s) => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(
        suggestions,
        vec![
            &AssistantSuggestion {
                kind: SuggestionKind::Install,
                candidate_ids: vec![CandidateId::from("cand-nic-offer")],
                reason: "Daha yeni ve WHQL imzalı.".into()
            },
            &AssistantSuggestion {
                kind: SuggestionKind::Check,
                candidate_ids: vec![CandidateId::from("cand-nic-pending")],
                reason: "Önce denetleyelim.".into()
            },
        ]
    );
    let bodies = transport.bodies();
    let details = &messages(&bodies[1])[2]["content"][0];
    let details: Value = serde_json::from_str(details["content"].as_str().unwrap()).unwrap();
    assert_eq!(details["ref"], "d1");
    assert_eq!(details["candidates"][0]["ref"], "c1");
    assert_eq!(details["candidates"][0]["installable"], true);
    assert_eq!(details["candidates"][1]["checkable"], true);
    assert_eq!(details["history"][0]["device"], "d1");
    assert_eq!(details["history"][0]["restorePointCreated"], true);
    assert!(details["history"][0].get("backupDir").is_none());

    let results = messages(&bodies[2])[4]["content"]
        .as_array()
        .unwrap()
        .clone();
    let is_error: Vec<bool> = results
        .iter()
        .map(|r| r.get("is_error") == Some(&json!(true)))
        .collect();
    assert_eq!(is_error, vec![false, true, false, true, true, true]);
    assert!(
        results[0]["content"]
            .as_str()
            .unwrap()
            .contains("Nothing has been installed")
    );
    assert!(
        results[1]["content"]
            .as_str()
            .unwrap()
            .contains("not installable")
    );
    assert!(
        results[4]["content"]
            .as_str()
            .unwrap()
            .contains("not installable")
    );
    assert!(results[5]["content"].as_str().unwrap().contains("extra"));
}

#[tokio::test]
async fn suggest_plan_rejects_windows_update_only_and_disconnected_devices() {
    let (a, transport) = assistant(vec![
        Scripted::Events(response(
            vec![
                tool_block(0, "t1", "get_device_details", &json!({"device":"d2"})),
                tool_block(1, "t2", "get_device_details", &json!({"device":"d3"})),
                tool_block(2, "t3", "get_device_details", &json!({"device":"d9"})),
            ],
            "tool_use",
        )),
        Scripted::Events(response(
            vec![
                tool_block(
                    0,
                    "t4",
                    "suggest_plan",
                    &json!({"kind":"install","candidates":["c1"],"reason":"x"}),
                ),
                tool_block(
                    1,
                    "t5",
                    "suggest_plan",
                    &json!({"kind":"install","candidates":["c2"],"reason":"x"}),
                ),
            ],
            "tool_use",
        )),
        Scripted::Events(response(vec![text_block(0, "ok")], "end_turn")),
    ]);
    let events = send(&a, "x").await;
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, AssistantEvent::Suggestion(_)))
    );
    let bodies = transport.bodies();
    let first = messages(&bodies[1])[2]["content"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(first[2]["is_error"], true);
    assert!(
        first[2]["content"]
            .as_str()
            .unwrap()
            .contains("not a device reference")
    );
    let results = messages(&bodies[2])[4]["content"]
        .as_array()
        .unwrap()
        .clone();
    assert!(
        results[0]["content"]
            .as_str()
            .unwrap()
            .contains("Windows Update")
    );
    assert!(
        results[1]["content"]
            .as_str()
            .unwrap()
            .contains("not connected")
    );
    assert!(results.iter().all(|r| r["is_error"] == true));
}

#[tokio::test]
async fn the_request_cap_answers_open_tool_calls_and_stops() {
    let script = (0..MAX_REQUESTS)
        .map(|i| {
            Scripted::Events(response(
                vec![tool_block(
                    0,
                    &format!("toolu_{i}"),
                    "get_history",
                    &json!({}),
                )],
                "tool_use",
            ))
        })
        .collect();
    let (a, transport) = assistant(script);
    let events = send(&a, "x").await;
    let (stop, usage) = finished(&events);
    assert_eq!(stop, AssistantStop::ToolLimit);
    assert_eq!(usage.requests, MAX_REQUESTS);
    let bodies = transport.bodies();
    assert_eq!(bodies.len(), MAX_REQUESTS as usize);
    assert_append_only(&bodies);
    // The last tool call is answered, so the next message can follow.
    transport.push(Scripted::Events(response(
        vec![text_block(0, "ok")],
        "end_turn",
    )));
    send(&a, "devam").await;
    let m = messages(&transport.bodies()[MAX_REQUESTS as usize]);
    let answered = &m[m.len() - 2];
    assert_eq!(answered["role"], "user");
    assert_eq!(answered["content"][0]["tool_use_id"], "toolu_11");
    assert_eq!(answered["content"][0]["is_error"], true);
    assert_eq!(m[m.len() - 1]["content"][0]["text"], "devam");
    assert_eq!(a.turns(), 4);
}

#[tokio::test]
async fn cancel_stops_the_stream_and_undoes_the_message() {
    let (a, transport) = assistant(vec![
        Scripted::Events(response(vec![text_block(0, "ilk")], "end_turn")),
        Scripted::Hang(vec![
            start(10),
            json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Yarım"}}),
        ]),
        Scripted::Events(response(vec![text_block(0, "son")], "end_turn")),
    ]);
    send(&a, "bir").await;
    let mut events = Vec::new();
    let k = key();
    let mut sink = |e| events.push(e);
    let world = FakeWorld::pc();
    let sending = a.send(request("iki"), &k, true, world.as_ref(), &mut sink);
    let cancelling = async {
        while transport.bodies.lock().unwrap().len() < 2 {
            tokio::task::yield_now().await;
        }
        assert!(a.is_busy());
        // Busy: no second message, no reset.
        let mut other = Vec::new();
        let err = a
            .send(request("üç"), &key(), true, &*FakeWorld::pc(), &mut |e| {
                other.push(e)
            })
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::Busy);
        assert!(other.is_empty());
        assert_eq!(a.reset().unwrap_err().code, ErrorCode::Busy);
        assert!(a.status(true, &AssistantSettings::default()).busy);
        a.cancel();
    };
    let (sent, ()) = tokio::join!(sending, cancelling);
    sent.unwrap();
    drop(sink);
    assert_eq!(finished(&events).0, AssistantStop::Cancelled);
    assert!(!a.is_busy());
    assert_eq!(a.turns(), 2);
    send(&a, "dört").await;
    let m = messages(&transport.bodies()[2]);
    assert_eq!(m.len(), 3);
    assert_eq!(m[2]["content"][0]["text"], "dört");
}

#[tokio::test]
async fn http_errors_fail_the_reply_and_undo_the_message() {
    let (a, transport) = assistant(vec![
        Scripted::Status(
            401,
            r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#,
        ),
        Scripted::Status(
            529,
            r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#,
        ),
        Scripted::Status(413, ""),
        Scripted::Net(dm_net::NetError::Network {
            url: "https://api.anthropic.com/v1/messages".into(),
            attempts: 3,
            detail: "connection reset".into(),
        }),
    ]);
    let e = failed(&send(&a, "a").await);
    assert_eq!(e.code, ErrorCode::InvalidInput);
    assert_eq!(
        e.message,
        "Anthropic API anahtarını kabul etmedi. Ayarlar'dan anahtarı denetleyin."
    );
    assert!(!e.to_string().contains(KEY));
    let e = failed(&send(&a, "b").await);
    assert_eq!(e.code, ErrorCode::Network);
    assert!(e.retriable);
    let e = failed(&send(&a, "c").await);
    assert_eq!(e.message, "Sohbet çok uzadı. Yeni bir sohbet başlatın.");
    let e = failed(&send(&a, "d").await);
    assert_eq!(e.code, ErrorCode::Network);
    assert_eq!(a.turns(), 0);
    // Every request started from an empty history.
    assert!(transport.bodies().iter().all(|b| messages(b).len() == 1));
}

#[tokio::test]
async fn a_broken_stream_fails_the_reply() {
    let mut unknown = vec![start(1)];
    unknown.extend(vec![
        json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"sparkle_delta","x":1}}),
    ]);
    let cut = vec![start(1)];
    let overloaded = vec![
        start(1),
        json!({"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}),
    ];
    let (a, _) = assistant(vec![
        Scripted::Events(unknown),
        Scripted::Events(cut),
        Scripted::Events(overloaded),
    ]);
    assert_eq!(failed(&send(&a, "a").await).code, ErrorCode::Internal);
    assert_eq!(failed(&send(&a, "b").await).code, ErrorCode::Network);
    let e = failed(&send(&a, "c").await);
    assert_eq!(e.code, ErrorCode::Network);
    assert!(e.retriable);
    assert_eq!(a.turns(), 0);
}

#[tokio::test]
async fn the_container_id_is_carried_forward() {
    let mut first = vec![
        json!({"type":"message_start","message":{"usage":{"input_tokens":1},"container":{"id":"cntr_1","expires_at":"2026-12-15T12:00:00Z"}}}),
    ];
    first.extend(tool_block(0, "t1", "get_history", &json!({})));
    first.extend(stop("tool_use", 1));
    let (a, transport) = assistant(vec![
        Scripted::Events(first),
        Scripted::Events(response(vec![text_block(0, "ok")], "end_turn")),
        Scripted::Events(response(vec![text_block(0, "ok")], "end_turn")),
    ]);
    send(&a, "a").await;
    send(&a, "b").await;
    let bodies = transport.bodies();
    assert!(bodies[0].get("container").is_none());
    assert_eq!(bodies[1]["container"], "cntr_1");
    assert_eq!(bodies[2]["container"], "cntr_1");
}

#[tokio::test]
async fn messages_are_checked_before_anything_is_sent() {
    let (a, transport) = assistant(Vec::new());
    for bad in ["", "   \n", &"x".repeat(8001)] {
        let mut events = Vec::new();
        let err = a
            .send(request(bad), &key(), true, &*FakeWorld::pc(), &mut |e| {
                events.push(e)
            })
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidInput);
        assert!(events.is_empty());
    }
    assert!(transport.bodies().is_empty());
    assert!(Assistant::check_message(&"ç".repeat(8000)).is_ok());
}

#[tokio::test]
async fn reset_starts_a_new_conversation_with_fresh_references() {
    let (a, transport) = assistant(vec![
        Scripted::Events(response(vec![text_block(0, "ok")], "end_turn")),
        Scripted::Events(response(vec![text_block(0, "ok")], "end_turn")),
    ]);
    send(&a, "a").await;
    assert_eq!(a.turns(), 2);
    a.reset().unwrap();
    assert_eq!(a.turns(), 0);
    send_request(&a, request("b"), false).await;
    let bodies = transport.bodies();
    assert_eq!(messages(&bodies[1]).len(), 1);
    // web research is read when a conversation starts.
    assert_eq!(bodies[0]["tools"].as_array().unwrap().len(), 8);
    assert_eq!(bodies[1]["tools"].as_array().unwrap().len(), 6);
}

#[test]
fn the_assistant_debug_output_has_no_history() {
    let (a, _) = assistant(Vec::new());
    let shown = format!("{a:?}");
    assert!(shown.contains("busy"));
    assert!(!shown.contains("messages"));
    assert!(!format!("{:?}", key()).contains("sk-ant"));
    let _ = PROFILE;
}
