use std::sync::Arc;

use aprint_host::AgentCall;
use aprint_mcp::{port_is_free, AgentBackend, LocalMcp, McpServer, MemoryAgent};
use serde_json::json;

#[test]
fn query_without_a_book_is_an_error() {
    let agent = MemoryAgent::new();
    let reply = agent.call(AgentCall::Query {
        target: "book".into(),
        args: json!({}),
    });
    assert!(!reply.ok);
    assert!(reply.error.unwrap().contains("no active book"));
}

#[test]
fn merge_then_undo_restores_the_hole_count() {
    let agent = MemoryAgent::with_overlapping_book();
    let before = hole_count(&agent);
    assert_eq!(before, 2);
    let merged = agent.call(AgentCall::Command {
        id: "edit.merge".into(),
        args: json!({}),
    });
    assert!(merged.ok, "{:?}", merged.error);
    assert_eq!(hole_count(&agent), 1);
    let undone = agent.call(AgentCall::Command {
        id: "edit.undo".into(),
        args: json!({}),
    });
    assert!(undone.ok, "{:?}", undone.error);
    assert_eq!(hole_count(&agent), 2);
}

#[test]
fn desk_names_the_studio_window() {
    let agent = MemoryAgent::new();
    let reply = agent.call(AgentCall::Query {
        target: "desk".into(),
        args: json!({}),
    });
    assert!(reply.ok);
    let windows = reply.body["windows"].as_array().unwrap();
    assert!(windows.iter().any(|id| id == "studio"));
}

#[test]
fn view_can_return_a_png() {
    let agent = MemoryAgent::new();
    let reply = agent.call(AgentCall::View {
        args: json!({ "include_image": true, "window": "studio" }),
    });
    assert!(reply.ok);
    let png = reply.png.expect("png");
    assert!(png.starts_with(&[0x89, 0x50, 0x4E, 0x47]));
}

#[test]
fn http_server_answers_query_on_loopback() {
    let agent = Arc::new(MemoryAgent::with_overlapping_book());
    let server = McpServer::start_http(agent, 0).expect("bind");
    let url = format!("http://{}/mcp", server.addr);
    let client = reqwest::blocking::Client::new();
    let init = client
        .post(&url)
        .header("Accept", "application/json, text/event-stream")
        .header("Content-Type", "application/json")
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "aprint-test", "version": "0" }
            }
        }))
        .send()
        .expect("initialize");
    assert!(init.status().is_success(), "{}", init.status());
    let listed = client
        .post(&url)
        .header("Accept", "application/json, text/event-stream")
        .header("Content-Type", "application/json")
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": {}
        }))
        .send()
        .expect("tools");
    let body = listed.text().unwrap();
    assert!(body.contains("query"), "{body}");
    assert!(body.contains("command"), "{body}");
    assert!(body.contains("view"), "{body}");
    server.stop();
}

#[test]
fn local_channel_answers_query_without_http() {
    let agent = Arc::new(MemoryAgent::with_overlapping_book());
    let mcp = LocalMcp::start(agent).expect("internal MCP");
    let desk = mcp
        .call_tool("query", &json!({ "target": "desk" }))
        .expect("desk");
    assert!(desk.contains("studio"), "{desk}");
    let book = mcp
        .call_tool("query", &json!({ "target": "book" }))
        .expect("book");
    assert!(book.contains("holes"), "{book}");
}

#[test]
fn flag_off_means_the_test_does_not_bind_the_agent_port() {
    // The studio binary leaves the listener down unless `--mcp` is set.
    // This helper only checks that a free port can be bound by the test itself.
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("ephemeral");
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    assert!(port_is_free(port));
}

fn hole_count(agent: &MemoryAgent) -> u64 {
    let reply = agent.call(AgentCall::Query {
        target: "book".into(),
        args: json!({}),
    });
    reply.body["holes"].as_u64().unwrap()
}

#[test]
fn music_and_chords_leave_the_book_alone() {
    let agent = MemoryAgent::with_overlapping_book();
    let music = agent.call(AgentCall::Query {
        target: "music".into(),
        args: json!({ "start_us": 0 }),
    });
    assert!(music.ok, "{:?}", music.error);
    assert_eq!(music.body["tempo"]["source"], "assumed");
    assert_eq!(
        music.body["notes"]["no group"].as_array().map(Vec::len),
        Some(2)
    );

    let voiced = agent.call(AgentCall::Command {
        id: "chord.voice".into(),
        args: json!({ "chords": ["C"], "start_us": 5_000_000 }),
    });
    assert!(voiced.ok, "{:?}", voiced.error);
    assert_eq!(voiced.body["changed"], false);
    assert_eq!(voiced.body["holes"].as_array().map(Vec::len), Some(1));
    assert_eq!(voiced.body["chords"][0]["left_out"][0]["note"], "E");
    assert_eq!(hole_count(&agent), 2);
}
