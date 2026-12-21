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
    // T120: asked for derivatives without the program: null under the key.
    let got = ask(
        &mut s,
        json!({"textDocument": {"uri": uri.as_str()}, "case": 1, "derivatives": true}),
    )
    .unwrap();
    assert_eq!(got["derivatives"], Value::Null);
    assert_eq!(got["ok"], json!(false));
    let got = ask(
        &mut s,
        json!({"textDocument": {"uri": uri.as_str()}, "case": 1, "derivatives": false}),
    )
    .unwrap();
    assert!(got.get("derivatives").is_none(), "{got}");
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
        json!({"textDocument": {"uri": "file:///tmp/m.mass"}, "case": 1, "derivatives": 1}),
        json!({"textDocument": {"uri": "file:///tmp/m.mass"}, "case": 1, "derivatives": null}),
        json!({"textDocument": {"uri": "file:///tmp/m.mass"}, "case": 1, "modes": "yes"}),
        json!({"textDocument": {"uri": "file:///tmp/m.mass"}, "case": 1, "modes": null}),
        json!({"textDocument": {"uri": "file:///tmp/m.mass"}, "case": 1, "trimCl": "0.5"}),
        json!({"textDocument": {"uri": "file:///tmp/m.mass"}, "case": 1, "trimCl": null}),
        json!({"textDocument": {"uri": "file:///tmp/m.mass"}, "case": 1, "trimCl": 0.5, "modes": true}),
    ] {
        assert_eq!(
            ask(&mut s, p.clone()).unwrap_err(),
            "bad ravl/run parameters (case is a number from 1; derivatives and modes are true or false; trimCl is a finite number, not with modes)",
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

fn cases(s: &mut Server, uri: &str) -> Value {
    s.handle_request(Request::new(
        RequestId::from(4),
        ravl_lsp::run::CASES_METHOD.to_string(),
        json!({"textDocument": {"uri": uri}}),
    ))
    .response_result
    .unwrap()
}

/// A unique scratch folder for one test.
fn scratch(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("ravl-lsp-runcases-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// T119: `ravl/runCases` from the files alone: vanilla's five cases with
/// their trimmed variables and titles, AVL's default case without a
/// `.run` file or with a value that is not a number, the stop on a blank
/// value, an `.avl` file that doesn't load, and no answer for other
/// documents.
#[test]
fn run_cases_from_the_files() {
    let path = runs_dir().join("vanilla.avl");
    let text = std::fs::read_to_string(&path).unwrap();
    let mut s = Server::new();
    let uri = path_to_uri(&path).unwrap();
    open(&mut s, uri.as_str(), AVL_LANGUAGE, &text);
    let got = cases(&mut s, uri.as_str());
    let trim = json!(["alpha", "aileron", "elevator", "rudder"]);
    assert_eq!(got["error"], Value::Null);
    assert_eq!(got["cases"].as_array().unwrap().len(), 5);
    for (k, c) in got["cases"].as_array().unwrap().iter().enumerate() {
        assert_eq!(
            c,
            &json!({"number": k + 1, "title": "-unnamed-", "trim": trim})
        );
    }
    // Copies in a scratch folder: titles, no .run, a bad number, a blank.
    let d = scratch("files");
    let avl = d.join("v.avl");
    std::fs::write(&avl, &text).unwrap();
    let run = std::fs::read_to_string(runs_dir().join("vanilla.run")).unwrap();
    let uri = path_to_uri(&avl).unwrap();
    open(&mut s, uri.as_str(), AVL_LANGUAGE, &text);
    let default = json!([{"number": 1, "title": "-unnamed-", "trim": []}]);
    assert_eq!(
        cases(&mut s, uri.as_str()),
        json!({"schema": 1, "run": null, "error": null, "cases": default})
    );
    let titled = run.replacen(
        "Run case  1:   -unnamed-",
        "Run case  1:   Cruise at 5 deg",
        1,
    );
    assert_ne!(titled, run, "vanilla.run's first header");
    std::fs::write(d.join("v.run"), &titled).unwrap();
    let got = cases(&mut s, uri.as_str());
    // The server names the .run file as it finds it: beside the document's
    // path (on Windows, forward slashes from the URI, then a backslash).
    let run_name = ravl_lsp::diagnostics::uri_to_path(&uri)
        .unwrap()
        .parent()
        .unwrap()
        .join("v.run")
        .display()
        .to_string();
    assert_eq!(got["run"], json!(run_name));
    assert_eq!(got["cases"][0]["title"], json!("Cruise at 5 deg"));
    assert_eq!(got["cases"][1]["title"], json!("-unnamed-"));
    // A value that is not a number: AVL reads no case and uses its default.
    let bad = run.replacen("=   8.24035", "=   abc", 1);
    assert_ne!(bad, run);
    std::fs::write(d.join("v.run"), &bad).unwrap();
    let got = cases(&mut s, uri.as_str());
    assert_eq!(got["cases"], default, "{got}");
    // A blank value: AVL stops.
    let blank = run.replacen("CL          =   1.16647", "CL          =", 1);
    assert_ne!(blank, run);
    std::fs::write(d.join("v.run"), blank).unwrap();
    let got = cases(&mut s, uri.as_str());
    assert_eq!(got["cases"], json!([]));
    assert_eq!(
        got["error"],
        json!(format!(
            "{run_name}:5: a blank value or run-case index; AVL 3.52 stops with \
             \"Fortran runtime error: End of file\""
        ))
    );
    // An .avl file with an error: no cases, the reason.
    let broken = format!("{text}\nSURFACE\n");
    open(&mut s, uri.as_str(), AVL_LANGUAGE, &broken);
    let got = cases(&mut s, uri.as_str());
    assert_eq!(got["cases"], json!([]));
    assert!(
        got["error"]
            .as_str()
            .unwrap()
            .starts_with("the .avl file doesn't load: "),
        "{got}"
    );
    // Other documents get no answer; parameters must name a document.
    open(&mut s, "file:///tmp/m.mass", "avl-mass", "Lunit = 1 m\n");
    assert_eq!(cases(&mut s, "file:///tmp/m.mass"), Value::Null);
    let err = s
        .handle_request(Request::new(
            RequestId::from(5),
            ravl_lsp::run::CASES_METHOD.to_string(),
            json!({}),
        ))
        .response_result
        .unwrap_err();
    assert_eq!(err.message, "bad ravl/runCases parameters");
    let _ = std::fs::remove_dir_all(&d);
}

/// T119: snapshots in `tests/runcases/` for the extension's node unit tests
/// (the `.run` path cut to its file name, which is all the tree shows).
/// Set `RAVL_UPDATE_SNAPSHOTS=1` to rewrite them.
#[test]
fn run_cases_snapshots() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/runcases");
    for name in ["vanilla", "bd", "b737", "testdes"] {
        let path = runs_dir().join(format!("{name}.avl"));
        let text = ravl_io::text::decode(&std::fs::read(&path).unwrap())
            .text
            .into_owned();
        let mut got = ravl_lsp::run::run_cases(&path, &text);
        if let Some(run) = got["run"].as_str() {
            let base = std::path::Path::new(run).file_name().unwrap();
            got["run"] = json!(base.to_str().unwrap());
        }
        let got = serde_json::to_string_pretty(&got).unwrap() + "\n";
        let snap = dir.join(format!("{name}.json"));
        if std::env::var("RAVL_UPDATE_SNAPSHOTS").as_deref() == Ok("1") {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&snap, &got).unwrap();
        }
        let want = std::fs::read_to_string(&snap)
            .unwrap()
            .replace("\r\n", "\n");
        assert_eq!(got, want, "{name}");
    }
}

/// T1630: the arguments that put `ravl derivs` at the state `ravl trim
/// --json` reached: alpha and every control, in the shortest form that
/// reads back to the same f64.
#[test]
fn trimmed_state_arguments() {
    let result = json!({"cases": [{
        "state": {"alpha": 1.5499594672785568, "beta": 0.0},
        "controls": [
            {"name": "flap", "deflection": 0.0},
            {"name": "elevator", "deflection": 1.06528552348422},
            {"name": "rudder", "deflection": -2.5e-17},
        ],
    }]});
    assert_eq!(
        ravl_lsp::run::trimmed_state(&result),
        [
            "--alpha",
            "1.5499594672785568",
            "--control",
            "flap=0",
            "--control",
            "elevator=1.06528552348422",
            "--control",
            "rudder=-0.000000000000000025",
        ]
    );
    assert!(ravl_lsp::run::trimmed_state(&Value::Null).is_empty());
    assert!(ravl_lsp::run::trimmed_state(&json!({"cases": [{"state": {}}]})).is_empty());
}
