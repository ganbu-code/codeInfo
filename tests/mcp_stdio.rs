use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn send(child: &mut std::process::Child, message: Value) {
    let stdin = child.stdin.as_mut().expect("stdin");
    writeln!(stdin, "{message}").expect("write request");
    stdin.flush().expect("flush request");
}

fn receive(reader: &mut BufReader<std::process::ChildStdout>) -> Value {
    let mut line = String::new();
    reader.read_line(&mut line).expect("read response");
    assert!(!line.trim().is_empty(), "MCP 进程没有返回响应");
    serde_json::from_str(&line).expect("valid JSON-RPC response")
}

#[test]
fn mcp_stdio_handshake_and_empty_repository_list() {
    let data = tempfile::tempdir().expect("temp data dir");
    let mut child = Command::new(env!("CARGO_BIN_EXE_codeinfo"))
        .arg("mcp")
        .env("CODEINFO_DATA_DIR", data.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start codeinfo mcp");
    let mut reader = BufReader::new(child.stdout.take().expect("stdout"));

    send(
        &mut child,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "test", "version": "0"}
            }
        }),
    );
    let initialized = receive(&mut reader);
    assert_eq!(initialized["result"]["serverInfo"]["name"], "codeinfo");
    assert_eq!(initialized["result"]["protocolVersion"], "2024-11-05");

    send(
        &mut child,
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    );
    send(
        &mut child,
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
    );
    let tools = receive(&mut reader);
    let names = tools["result"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect::<Vec<_>>();
    assert_eq!(names.len(), 26);
    assert!(names.contains(&"get_impact"));
    assert!(names.contains(&"get_chain"));
    assert!(names.contains(&"get_repository_overview"));

    send(
        &mut child,
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {"name": "list_repositories", "arguments": {}}
        }),
    );
    let repositories = receive(&mut reader);
    assert_eq!(repositories["result"]["isError"], false);
    assert_eq!(
        repositories["result"]["structuredContent"]["repositories"],
        json!([])
    );

    drop(child.stdin.take());
    let status = child.wait().expect("wait for mcp");
    assert!(status.success(), "MCP 进程异常退出: {status}");
}
