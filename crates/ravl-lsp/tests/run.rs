//! T118: `ravl/run` without the `ravl` program (the answers with it are
//! checked against `ravl solve --json` in crates/ravl-cli/tests/lsp_run.rs,
//! where the program is built): exact failure answers, the `stale` flag,
//! bad parameters, and no answer for other languages.

use lsp_server::{Notification, Request, RequestId};
use lsp_types::notification::{DidOpenTextDocument, Notification as _};
use lsp_types::{DidOpenTextDocumentParams, TextDocumentItem};
use ravl_lsp::diagnostics::path_to_uri;
use ravl_lsp::run::{METHOD, run_case};
use ravl_lsp::{AVL_LANGUAGE, Server};
use ravl_testdata::runs_dir;
use serde_json::{Value, json};

fn open(s: &mut Server, uri: &str, language: &str, text: &str) {
    s.handle_notification(Notification::new(
        DidOpenTextDocument::METHOD.to_string(),
        DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: uri.parse().unwrap(),
                language_id: language.into(),
                version: 1,
                text: text.into(),
            },
        },
    ));
    s.take_outbox();
}

fn ask(s: &mut Server, params: Value) -> Result<Value, String> {
    s.handle_request(Request::new(RequestId::from(3), METHOD.to_string(), params))
        .response_result
        .map_err(|e| e.message)
}

#[test]
fn without_the_program_the_answer_says_so() {
    let path = runs_dir().join("vanilla.avl");
    let text = std::fs::read_to_string(&path).unwrap();
    let uri = path_to_uri(&path).unwrap();
    let mut s = Server::new();
    s.set_cli(None);
    open(&mut s, uri.as_str(), AVL_LANGUAGE, &text);
    let got = ask(
        &mut s,
        json!({"textDocument": {"uri": uri.as_str()}, "case": 1}),
    )
    .unwrap();
    assert_eq!(
        got,
        json!({
            "schema": 1, "ok": false, "result": null, "stale": false,
            "error": "can't find the ravl program: set RAVL_CLI, put ravl beside ravl-lsp, or add it to PATH",
        })
    );
    // An edited, unsaved document is stale: the file on disk is what runs.
    let edited = format!("{text}\n");
    assert_eq!(run_case(None, &path, 1, &edited)["stale"], json!(true));
    // A program that cannot start.
    let missing = std::env::temp_dir().join("ravl-no-such-program");
    let got = run_case(Some(&missing), &path, 1, &text);
    assert_eq!(got["ok"], json!(false));
    let e = got["error"].as_str().unwrap();
    assert!(
        e.starts_with(&format!("can't run {}: ", missing.display())),
        "{e}"
    );
    // A file that is not on disk is stale.
    assert_eq!(
        run_case(None, &std::env::temp_dir().join("ravl-none.avl"), 1, "")["stale"],
        json!(true)
    );
}

#[test]
fn bad_parameters_and_other_documents() {
    let mut s = Server::new();
    s.set_cli(None);
    open(&mut s, "file:///tmp/m.mass", "avl-mass", "Lunit = 1 m\n");
    for p in [
        json!({"textDocument": {"uri": "file:///tmp/m.mass"}}),
        json!({"textDocument": {"uri": "file:///tmp/m.mass"}, "case": 0}),
        json!({"textDocument": {"uri": "file:///tmp/m.mass"}, "case": "1"}),
        json!({"textDocument": 3, "case": 1}),
    ] {
        assert_eq!(
            ask(&mut s, p.clone()).unwrap_err(),
            "bad ravl/run parameters (case is a number from 1)",
            "{p}"
        );
    }
    assert_eq!(
        ask(
            &mut s,
            json!({"textDocument": {"uri": "file:///tmp/m.mass"}, "case": 1})
        )
        .unwrap(),
        Value::Null
    );
    assert_eq!(
        ask(
            &mut s,
            json!({"textDocument": {"uri": "file:///tmp/closed.avl"}, "case": 1})
        )
        .unwrap(),
        Value::Null
    );
}
