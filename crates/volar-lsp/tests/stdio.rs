//! T502: the `volar-lsp` binary speaks LSP on stdin/stdout and exits with
//! status 0 after shutdown and exit.

use std::io::{Read, Write};
use std::process::{Command, Stdio};

fn frame(body: &str) -> String {
    format!("Content-Length: {}\r\n\r\n{body}", body.len())
}

#[test]
fn binary_initializes_and_exits_cleanly() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_volar-lsp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let input = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{}}}"#,
        r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#,
        r#"{"jsonrpc":"2.0","method":"exit"}"#,
    ]
    .map(frame)
    .concat();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let mut out = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    let status = child.wait().unwrap();
    let mut err = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut err)
        .unwrap();
    assert!(status.success(), "exit status {status}, stderr: {err}");
    assert_eq!(err, "");
    // Two framed responses: initialize (id 1) and shutdown (id 2).
    let bodies: Vec<&str> = out.split("Content-Length: ").skip(1).collect();
    assert_eq!(bodies.len(), 2, "{out}");
    assert!(bodies[0].contains(r#""id":1"#) && bodies[0].contains(r#""name":"volar-lsp""#));
    assert!(bodies[1].contains(r#""id":2"#) && bodies[1].contains(r#""result":null"#));
}
