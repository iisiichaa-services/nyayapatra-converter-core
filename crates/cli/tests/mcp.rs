use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

/// Runs one `nyayapatra mcp` session: the handshake (id 1), then `requests` (ids 2, 3, ...).
/// Returns every response.
fn session(requests: &[(&str, Value)]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_nyayapatra"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut messages = vec![
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "test", "version": "0"}
        }}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    ];
    for (i, (method, params)) in requests.iter().enumerate() {
        messages.push(json!({"jsonrpc": "2.0", "id": i + 2, "method": method, "params": params}));
    }
    for message in messages {
        writeln!(stdin, "{message}").unwrap();
    }
    drop(stdin); // closing stdin stops the server

    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    // Parsing every line also checks that nothing else is printed to stdout.
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Responses can arrive in any order, so look them up by id.
fn response(responses: &[Value], id: u64) -> &Value {
    responses
        .iter()
        .find(|r| r["id"] == id)
        .expect("no response")
}

fn request(method: &str, params: Value) -> Value {
    response(&session(&[(method, params)]), 2).clone()
}

#[test]
fn initialize_reports_name_and_version() {
    let responses = session(&[]);
    let info = &response(&responses, 1)["result"]["serverInfo"];
    assert_eq!(info["name"], "nyayapatra");
    assert_eq!(info["version"], env!("CARGO_PKG_VERSION"));
}

#[test]
fn tool_list_returns_exactly_three_tools_with_correct_arguments() {
    let response = request("tools/list", json!({}));
    let mut tools: Vec<(&str, Vec<&str>)> = response["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| {
            (
                tool["name"].as_str().unwrap(),
                tool["inputSchema"]["properties"]
                    .as_object()
                    .unwrap()
                    .keys()
                    .map(String::as_str)
                    .collect(),
            )
        })
        .collect();

    tools.sort();
    assert_eq!(
        tools,
        [
            ("convert_docx", vec!["input_path", "output_path", "to"]),
            ("preeti_to_unicode", vec!["text"]),
            ("unicode_to_preeti", vec!["text"]),
        ]
    );
}

#[test]
fn converts_preeti_to_unicode_correctly() {
    let response = request(
        "tools/call",
        json!({"name":"preeti_to_unicode","arguments":{"text": "g]kfn"}}),
    );
    assert_eq!(response["result"]["content"][0]["text"], "नेपाल");
}

#[test]
fn converts_unicode_to_preeti_correctly() {
    let response = request(
        "tools/call",
        json!({"name":"unicode_to_preeti","arguments":{"text": "नेपाल"}}),
    );
    assert_eq!(response["result"]["content"][0]["text"], "g]kfn");
}
