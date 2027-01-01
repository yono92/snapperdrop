//! Exercise the shipped launcher with redirected pipes, including Windows GUI builds.
//! No valid capture request is made, even if a desktop instance is running.
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    sync::mpsc,
    time::Duration,
};

#[test]
fn stdio_mode_discovers_tools_and_rejects_caller_paths() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_snapperdrop"))
        .arg("--mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines() {
            if tx.send(line.unwrap()).is_err() {
                break;
            }
        }
    });
    let receive = || -> Value {
        let line = rx.recv_timeout(Duration::from_secs(10)).unwrap();
        serde_json::from_str(&line).unwrap()
    };
    let init = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
        "protocolVersion":"2025-06-18","clientInfo":{"name":"local-test","version":"1"},"capabilities":{}
    }});
    writeln!(input, "{init}").unwrap();
    assert_eq!(receive()["result"]["serverInfo"]["name"], "snapperdrop");
    let ready = json!({"jsonrpc":"2.0","method":"notifications/initialized"});
    let list = json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}});
    writeln!(input, "{ready}\n{list}").unwrap();
    let result = receive();
    let tools = result["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 5);
    assert!(tools
        .iter()
        .all(|t| t["inputSchema"]["additionalProperties"] == false));
    let invalid = json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{
        "name":"capture_region","arguments":{"path":"never-open.png"}
    }});
    writeln!(input, "{invalid}").unwrap();
    assert_eq!(receive()["error"]["code"], -32602);
    drop(input);
    assert!(child.wait().unwrap().success());
}
