//! El binario `sinte-mcp` de punta a punta (`contracts/cli.md`).

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use assert_cmd::Command;
use serde_json::Value;

fn sinte_mcp() -> Command {
    Command::cargo_bin("sinte-mcp").unwrap()
}

#[test]
fn full_session_over_stdio() {
    let dir = tempfile::tempdir().unwrap();
    let input = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"osc_save_preset","arguments":{"name":"Desde CLI","base":"Warm Pad"}}}"#,
        "\n",
    );
    let output = sinte_mcp()
        .args([
            "--dir",
            dir.path().to_str().unwrap(),
            "--log-format",
            "json",
        ])
        .env("RUST_LOG", "info")
        .write_stdin(input)
        .output()
        .unwrap();
    assert!(output.status.success());
    let replies: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(replies.len(), 3, "la notificación no lleva respuesta");
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(replies[1]["result"]["tools"].as_array().unwrap().len(), 10);
    assert_eq!(replies[2]["result"]["isError"], false);
    assert!(dir.path().join("Desde CLI.json").is_file());
    let logs = String::from_utf8(output.stderr).unwrap();
    for event in [
        "app_started",
        "mcp_initialized",
        "mcp_tool_called",
        "mcp_file_written",
        "mcp_stopped",
    ] {
        assert!(logs.contains(event), "falta {event} en los logs:\n{logs}");
    }
}

#[test]
fn missing_dir_exits_with_2() {
    let dir = tempfile::tempdir().unwrap();
    sinte_mcp()
        .args(["--dir", dir.path().join("no-existe").to_str().unwrap()])
        .write_stdin("")
        .assert()
        .code(2);
}

#[test]
fn bad_arguments_exit_with_2() {
    sinte_mcp().arg("--nope").assert().code(2);
}
