//! T118: the language server's `ravl/run` with this crate's `ravl`
//! program: for vanilla, b737 and bd (and every run case of vanilla) the
//! answer's `result` is exactly what `ravl solve FILE --case N --json`
//! prints for the file's full path, `ok` is true and nothing is stale; a run case that does not
//! exist gives `ok: false` with the command's own message.

use std::process::Command;

use lsp_server::{Notification, Request, RequestId};
use lsp_types::notification::{DidOpenTextDocument, Notification as _};
use lsp_types::{DidOpenTextDocumentParams, TextDocumentItem};
use ravl_lsp::diagnostics::path_to_uri;
use ravl_lsp::{AVL_LANGUAGE, Server};
use ravl_testdata::runs_dir;
use serde_json::{Value, json};

fn server_with(name: &str) -> (Server, String) {
    let path = runs_dir().join(format!("{name}.avl"));
    let bytes = std::fs::read(&path).unwrap();
    let text = ravl_io::text::decode(&bytes).text.into_owned();
    let uri = path_to_uri(&path).unwrap().as_str().to_string();
    let mut s = Server::new();
    s.set_cli(Some(env!("CARGO_BIN_EXE_ravl").into()));
    s.handle_notification(Notification::new(
        DidOpenTextDocument::METHOD.to_string(),
        DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: uri.parse().unwrap(),
                language_id: AVL_LANGUAGE.into(),
                version: 1,
                text,
            },
        },
    ));
    s.take_outbox();
    (s, uri)
}

fn run(s: &mut Server, uri: &str, case: usize) -> Value {
    s.handle_request(Request::new(
        RequestId::from(1),
        ravl_lsp::run::METHOD.to_string(),
        json!({"textDocument": {"uri": uri}, "case": case}),
    ))
    .response_result
    .unwrap()
}

/// The path the server runs for `name`: the open document's URI turned
/// back into a path, as the server does.
fn served_path(name: &str) -> std::path::PathBuf {
    let uri = path_to_uri(&runs_dir().join(format!("{name}.avl"))).unwrap();
    ravl_lsp::diagnostics::uri_to_path(&uri).unwrap()
}

fn solve_json(name: &str, case: usize) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ravl"))
        .current_dir(runs_dir())
        .arg("solve")
        .arg(served_path(name))
        .args(["--case", &case.to_string(), "--json", "--quiet"])
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn the_result_is_ravl_solve_json() {
    for (name, cases) in [("vanilla", 1..=5), ("b737", 1..=1), ("bd", 1..=1)] {
        let (mut s, uri) = server_with(name);
        for case in cases {
            let got = run(&mut s, &uri, case);
            let (ok, stdout, stderr) = solve_json(name, case);
            assert!(ok, "{name} {case}: {stderr}");
            assert_eq!(got["ok"], json!(true), "{name} {case}: {got}");
            assert_eq!(got["stale"], json!(false));
            assert_eq!(got["error"], Value::Null, "{name} {case}");
            // The same text, so the same JSON value (the run is deterministic).
            let want: Value = serde_json::from_str(&stdout).unwrap();
            assert_eq!(got["result"], want, "{name} {case}");
            assert_eq!(got["result"]["cases"][0]["case"], json!(case));
        }
    }
}

#[test]
fn a_missing_case_gives_the_commands_message() {
    let (mut s, uri) = server_with("vanilla");
    let got = run(&mut s, &uri, 9);
    let (ok, stdout, stderr) = solve_json("vanilla", 9);
    assert!(!ok);
    assert_eq!(stdout, "");
    assert_eq!(
        got,
        json!({
            "schema": 1, "ok": false, "result": null, "stale": false,
            "error": stderr.trim_end(),
        })
    );
    assert_eq!(
        stderr.trim_end(),
        format!(
            "ravl solve: {}: run case 9 does not exist (5 read)",
            served_path("vanilla").with_extension("run").display()
        )
    );
}

/// T119: `ravl/runCases` lists, for every sample with a `.run` file, the
/// cases `ravl runcases FILE.run --json` reads (number, title, trimmed
/// variables), and AVL's one default case for every sample without one.
#[test]
fn run_cases_are_ravl_runcases_json() {
    let mut with_run = 0;
    let mut names: Vec<String> = std::fs::read_dir(runs_dir())
        .unwrap()
        .filter_map(|e| {
            let p = e.unwrap().path();
            (p.extension()? == "avl").then(|| p.file_stem()?.to_str().map(str::to_string))?
        })
        .collect();
    names.sort();
    for name in &names {
        let (mut s, uri) = server_with(name);
        let got = s
            .handle_request(Request::new(
                RequestId::from(2),
                ravl_lsp::run::CASES_METHOD.to_string(),
                json!({"textDocument": {"uri": uri}}),
            ))
            .response_result
            .unwrap();
        let run = ravl_io::case::companion_path(&served_path(name), "run");
        if !run.is_file() {
            assert_eq!(
                got,
                json!({"schema": 1, "run": null, "error": null,
                       "cases": [{"number": 1, "title": "-unnamed-", "trim": []}]}),
                "{name}"
            );
            continue;
        }
        with_run += 1;
        let out = Command::new(env!("CARGO_BIN_EXE_ravl"))
            .arg("runcases")
            .arg(&run)
            .args(["--avl"])
            .arg(served_path(name))
            .arg("--json")
            .output()
            .unwrap();
        assert!(out.status.success(), "{name}");
        let cli: Value = serde_json::from_slice(&out.stdout).unwrap();
        let want: Vec<Value> = cli["cases"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                json!({
                    "number": c["number"],
                    "title": c["title"].as_str().unwrap_or("-unnamed-").trim(),
                    "trim": c["trim"],
                })
            })
            .collect();
        assert!(!want.is_empty(), "{name}");
        assert_eq!(
            got,
            json!({"schema": 1, "run": run.display().to_string(), "error": null, "cases": want}),
            "{name}"
        );
    }
    assert_eq!(with_run, 16, "samples with a .run file");
}
