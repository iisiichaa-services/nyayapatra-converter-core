mod common;

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::common::{create_preeti_docx, create_temp_folder, docx, open_docx};

fn create_unicode_docx(path: &Path, content: Option<&str>) {
    std::fs::write(
        path,
        docx(&format!(
            "<w:p><w:r><w:rPr><w:rFonts w:ascii=\"Kalimati\"/></w:rPr><w:t>{}</w:t></w:r></w:p>",
            content.unwrap_or("नेपाल")
        )),
    )
    .unwrap();
}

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

#[test]
fn converts_preeti_docx_and_saves_output() {
    let temp_dir = create_temp_folder("nyayapatra-mcp-");
    let (input, output) = (temp_dir.join("in.docx"), temp_dir.join("out.docx"));
    create_preeti_docx(&input);
    let response = request(
        "tools/call",
        json!({
            "name":"convert_docx",
            "arguments":{
                "input_path":input,
                "output_path":output,
                "to":"unicode"
            }
        }),
    );
    assert_eq!(response["result"]["isError"], false, "{response}");
    let xml = open_docx(&output);
    assert!(xml.contains("नेपाल"), "{xml}");
    std::fs::remove_dir_all(&temp_dir).unwrap();
}

#[test]
fn converts_unicode_docx_and_saves_output() {
    let temp_dir = create_temp_folder("nyayapatra-mcp-unicode-");
    let (input, output) = (temp_dir.join("in.docx"), temp_dir.join("out.docx"));
    create_unicode_docx(&input, None);
    let response = request(
        "tools/call",
        json!({
            "name":"convert_docx",
            "arguments":{
                "input_path":input,
                "output_path":output,
                "to":"preeti"
            }
        }),
    );
    assert_eq!(response["result"]["isError"], false, "{response}");
    let xml = open_docx(&output);
    assert!(xml.contains("g]kfn"), "{xml}");
    std::fs::remove_dir_all(&temp_dir).unwrap();
}

#[test]
fn text_over_one_mib_returns_tool_error() {
    let text = "a".repeat((1 << 20) + 1);
    let response = request(
        "tools/call",
        json!({
            "name":"preeti_to_unicode",
            "arguments":{
                "text": text
            }
        }),
    );
    assert_eq!(response["result"]["isError"], true);
    assert_eq!(
        response["result"]["content"][0]["text"],
        "Text is over the 1 MiB limit"
    );
}

#[test]
fn docx_relative_path_missing_input_non_docx_fails_next_call_passes() {
    let temp_dir = create_temp_folder("nyayapatra-mcp-errors-");
    let (text_file, output_file) = (temp_dir.join("in.txt"), temp_dir.join("output.docx"));
    std::fs::write(&text_file, "Gofokq").unwrap();
    let convert_docx = |input: &Path, output: &Path| {
        (
            "tools/call",
            json!({
                "name": "convert_docx",
                "arguments": {
                "input_path": input,
                "output_path": output,
                "to": "preeti"
            }}),
        )
    };
    let responses = session(&[
        convert_docx(Path::new("./in.docx"), Path::new("./out.docx")),
        convert_docx(&temp_dir.join("missing.docx"), &output_file),
        convert_docx(&text_file, &output_file),
        (
            "tools/call",
            json!({
                "name":"preeti_to_unicode",
                "arguments":{
                    "text":"g]kfn"
                }
            }),
        ),
    ]);

    for id in 2..=4 {
        let failed = response(&responses, id);
        assert_eq!(failed["result"]["isError"], true, "{failed}")
    }

    assert_eq!(
        response(&responses, 2)["result"]["content"][0]["text"],
        "Paths must be absolute"
    );

    assert_eq!(
        response(&responses, 5)["result"]["content"][0]["text"],
        "नेपाल"
    );

    std::fs::remove_dir_all(&temp_dir).unwrap();
}

#[test]
fn existing_output_docx_returns_tool_error_output_file_unchanged() {
    let temp_dir = create_temp_folder("nyayapatra-mcp-output-existing-output-");
    let (input, output) = (temp_dir.join("input.docx"), temp_dir.join("output.docx"));
    create_preeti_docx(&input);
    create_unicode_docx(&output, Some("unchanged"));
    let response = request(
        "tools/call",
        json!({
            "name": "convert_docx",
            "arguments": {
            "input_path": input,
            "output_path": output,
            "to": "preeti"
        }}),
    );
    assert_eq!(response["result"]["isError"], true, "{response}");
    let xml = open_docx(&output);
    assert!(xml.contains("unchanged"), "{xml}");
    std::fs::remove_dir_all(&temp_dir).unwrap();
}

#[test]
fn only_two_text_tools_are_marked_read_only() {
    let response = request("tools/list", json!({}));
    for tool in response["result"]["tools"].as_array().unwrap() {
        assert_eq!(
            tool["annotations"]["readOnlyHint"] == true,
            tool["name"] != "convert_docx",
            "{tool}"
        )
    }
}

#[test]
fn invalid_to_returns_error() {
    let temp_dir = create_temp_folder("nyayapatra-mcp-invalid-to-");
    let (input, output) = (temp_dir.join("input.docx"), temp_dir.join("output.docx"));
    create_preeti_docx(&input);
    let response = request(
        "tools/call",
        json!({
            "name":"convert_docx",
            "arguments":{
                "input_path":input,
                "output_path":output,
                "to":"nepali"
            }
        }),
    );
    assert_eq!(response["result"]["isError"], true, "{response}");
    std::fs::remove_dir_all(&temp_dir).unwrap();
}

#[test]
fn stdout_is_only_json_rpc_and_exits_zero_on_stdin_close() {
    // session() asserts both.
    assert_eq!(session(&[("tools/list", json!({}))]).len(), 2);
}

#[test]
fn text_of_exactly_one_mib_is_converted() {
    let response = request(
        "tools/call",
        json!({"name": "preeti_to_unicode", "arguments": {"text": "a".repeat(1 << 20)}}),
    );
    assert_eq!(response["result"]["isError"], false);
}

#[test]
fn either_relative_path_is_refused() {
    for (input, output) in [("in.docx", "/nope/out.docx"), ("/nope/in.docx", "out.docx")] {
        let response = request(
            "tools/call",
            json!({"name": "convert_docx", "arguments": {
                "input_path": input, "output_path": output, "to": "unicode"
            }}),
        );
        assert_eq!(
            response["result"]["content"][0]["text"],
            "Paths must be absolute"
        );
    }
}

#[cfg(unix)]
#[test]
fn dangling_symlink_output_is_refused() {
    let dir = create_temp_folder("nyayapatra-mcp-dangling");
    let (input, link) = (dir.join("in.docx"), dir.join("link.docx"));
    create_preeti_docx(&input);
    std::os::unix::fs::symlink(dir.join("missing.docx"), &link).unwrap();
    let response = request(
        "tools/call",
        json!({"name": "convert_docx", "arguments": {
            "input_path": input, "output_path": link, "to": "unicode"
        }}),
    );
    assert_eq!(response["result"]["isError"], true, "{response}");
    assert!(link.is_symlink());
    std::fs::remove_dir_all(&dir).unwrap();
}
