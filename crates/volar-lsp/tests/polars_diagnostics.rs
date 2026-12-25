//! T3066: the marks on a section polars file (`NAME.polars`) open in the
//! editor: every line that the program's reader refuses, in its words, with
//! the model as it is on disk or in its own editor.

use std::path::{Path, PathBuf};

use lsp_server::Notification;
use lsp_types::{DiagnosticSeverity, PublishDiagnosticsParams};
use serde_json::json;
use volar_aero::side_flaps::read_side_file_with_flaps;
use volar_io::avl::parse_avl;
use volar_lsp::Server;
use volar_lsp::diagnostics::path_to_uri;
use volar_testdata::{runs_dir, workspace_root};

const POLAR: &str = "re,mach,alpha,cl,cd,cm\n5e5,0,-4,-0.3,0.011,-0.02\n5e5,0,8,0.9,0.016,-0.05\n";

/// A folder with AVL's sample `test.avl` (surfaces `Wing`, `H-stab` and
/// `V-stab` of two sections each) and a polar.
fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-lsp-polars-marks-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(runs_dir().join("test.avl"), dir.join("test.avl")).unwrap();
    std::fs::write(dir.join("a.csv"), POLAR).unwrap();
    dir
}

fn send(server: &mut Server, method: &str, params: serde_json::Value) {
    server.handle_notification(Notification::new(method.to_string(), params));
}

fn open(server: &mut Server, path: &Path, language: &str, text: &str) {
    let document = json!({"uri": path_to_uri(path).unwrap(), "languageId": language, "version": 1, "text": text});
    send(
        server,
        "textDocument/didOpen",
        json!({"textDocument": document}),
    );
}

fn change(server: &mut Server, path: &Path, text: &str) {
    let document = json!({"uri": path_to_uri(path).unwrap(), "version": 2});
    let change = json!({"textDocument": document, "contentChanges": [{"text": text}]});
    send(server, "textDocument/didChange", change);
}

/// The last marks published for `path`, or `None` when there were none.
fn marks(server: &mut Server, path: &Path) -> Option<Vec<(u32, String)>> {
    let uri = path_to_uri(path).unwrap();
    let sent = server.take_outbox().into_iter();
    let mut sent = sent
        .filter(|n| n.method == "textDocument/publishDiagnostics")
        .map(|n| serde_json::from_value::<PublishDiagnosticsParams>(n.params).unwrap())
        .filter(|p| p.uri == uri);
    let last = sent.next_back()?;
    for d in &last.diagnostics {
        assert_eq!(d.severity, Some(DiagnosticSeverity::ERROR), "{d:?}");
    }
    let words = last.diagnostics.into_iter();
    Some(words.map(|d| (d.range.start.line, d.message)).collect())
}

/// Each refused line alone in a file is what `volar check` stops at, word
/// for word; all of them in one file are marked at once.
#[test]
fn every_refused_line_has_the_programs_words() {
    let dir = folder("words");
    std::fs::write(dir.join("bad.csv"), "re,mach,alpha,cl,cd\n").unwrap();
    let model = std::fs::read_to_string(dir.join("test.avl")).unwrap();
    let model = parse_avl(&model).unwrap();
    let side = dir.join("test.polars");
    let refused = [
        "Wing, 1",
        "Wnig, 1, a.csv",
        "Wing, 3, a.csv",
        "Wing, 1, none.csv",
        "Wing, 2, bad.csv",
        "flap elevator",
        "flap elevatr, 0 = a.csv",
        "flap elevator, ten = a.csv",
        "flap rudder, 10 = a.csv; 0 = a.csv",
    ];
    let mut want = Vec::new();
    for (k, line) in refused.iter().enumerate() {
        let error = read_side_file_with_flaps(line, &model, &dir).unwrap_err();
        let words = error.to_string();
        let (_, words) = words.split_once("line 1: ").unwrap();
        let folder = dir.join("").display().to_string();
        // A comment before each changes nothing.
        want.push((2 * k as u32 + 1, words.replace(&folder, "")));
    }
    assert!(want[3].1.starts_with("none.csv: "), "{want:?}");
    let comment = "# H-stab, 9, none.csv";
    let text: String = refused
        .iter()
        .map(|l| format!("{comment}\r\n{l}\r\n"))
        .collect();
    let mut server = Server::new();
    open(&mut server, &side, "avl-polars", &text);
    assert_eq!(marks(&mut server, &side).unwrap(), want);
    // Put right, and with nothing at all.
    change(
        &mut server,
        &side,
        "Wing, 1, a.csv\nflap elevator, 0 = a.csv\n",
    );
    assert_eq!(marks(&mut server, &side), Some(vec![]));
    change(&mut server, &side, "");
    assert_eq!(marks(&mut server, &side), Some(vec![]));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The marks follow the model in its own editor, and the files on disk; they
/// go with the document.
#[test]
fn the_marks_follow_the_model_and_the_files() {
    let dir = folder("follow");
    let [side, avl] = ["test.polars", "test.avl"].map(|n| dir.join(n));
    let text = "Fin, 1, a.csv\nWing, 1, late.csv\n";
    let mut server = Server::new();
    open(&mut server, &side, "avl-polars", text);
    let missing = std::fs::read(dir.join("late.csv")).unwrap_err();
    let no_fin = (0, "no surface is named Fin".to_string());
    let no_file = (1, format!("late.csv: {missing}"));
    let both = Some(vec![no_fin.clone(), no_file.clone()]);
    assert_eq!(marks(&mut server, &side), both);
    // The model opened, renamed there without a save, and closed again.
    let model = std::fs::read_to_string(&avl).unwrap();
    open(&mut server, &avl, "avl", &model);
    assert_eq!(marks(&mut server, &side), both);
    change(&mut server, &avl, &model.replace("V-stab", "Fin"));
    assert_eq!(marks(&mut server, &side), Some(vec![no_file]));
    let closed = json!({"textDocument": {"uri": path_to_uri(&avl).unwrap()}});
    send(&mut server, "textDocument/didClose", closed);
    assert_eq!(marks(&mut server, &side), both);
    // The polar file comes, then the model on disk changes.
    let on_disk = |server: &mut Server, name: &str| {
        let uri = path_to_uri(&dir.join(name)).unwrap();
        let changes = json!({"changes": [{"uri": uri, "type": 2}]});
        send(server, "workspace/didChangeWatchedFiles", changes);
    };
    std::fs::write(dir.join("late.csv"), POLAR).unwrap();
    on_disk(&mut server, "late.csv");
    assert_eq!(marks(&mut server, &side), Some(vec![no_fin]));
    std::fs::write(&avl, model.replace("V-stab", "Fin")).unwrap();
    on_disk(&mut server, "test.avl");
    assert_eq!(marks(&mut server, &side), Some(vec![]));
    // Files that it does not read.
    on_disk(&mut server, "test.mass");
    assert_eq!(marks(&mut server, &side), None);
    change(&mut server, &side, "Wing\n");
    assert_eq!(marks(&mut server, &side).unwrap().len(), 1);
    let closed = json!({"textDocument": {"uri": path_to_uri(&side).unwrap()}});
    send(&mut server, "textDocument/didClose", closed);
    assert_eq!(marks(&mut server, &side), Some(vec![]));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A side file without a model that can be read is not checked, and says so;
/// a model with more dots in its name has its first word's side file.
#[test]
fn without_a_model_the_first_line_says_so() {
    let dir = folder("model");
    let notes = |server: &mut Server, name: &str| {
        open(server, &dir.join(name), "avl-polars", "Wing, 9, a.csv\n");
        let sent = server.take_outbox().pop().unwrap();
        let p: PublishDiagnosticsParams = serde_json::from_value(sent.params).unwrap();
        let d = &p.diagnostics[0];
        assert_eq!((p.diagnostics.len(), d.range.start.line), (1, 0));
        (d.severity.unwrap(), d.message.clone())
    };
    let mut server = Server::new();
    let note = |why: &str| {
        (
            DiagnosticSeverity::INFORMATION,
            format!("{why}: the lines of this file are not checked"),
        )
    };
    assert_eq!(
        notes(&mut server, "other.polars"),
        note("there is no other.avl beside it")
    );
    std::fs::write(dir.join("other.avl"), "Other\n0.0\n").unwrap();
    let error = parse_avl("Other\n0.0\n").unwrap_err();
    assert_eq!(
        notes(&mut server, "other.polars"),
        note(&format!("other.avl can't be read ({error})"))
    );
    let bad_section = "section 9 is not a number from 1 to 2".to_string();
    std::fs::rename(dir.join("test.avl"), dir.join("wing.v2.avl")).unwrap();
    assert_eq!(
        notes(&mut server, "wing.polars"),
        (DiagnosticSeverity::ERROR, bad_section)
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The tree's own side files have no marks.
#[test]
fn the_test_polars_are_clean() {
    let dir = folder("clean");
    let data = workspace_root().join("tests/data/polars");
    std::fs::copy(data.join("stall.csv"), dir.join("stall.csv")).unwrap();
    let text = std::fs::read_to_string(data.join("stall.polars")).unwrap();
    let mut server = Server::new();
    open(&mut server, &dir.join("test.polars"), "avl-polars", &text);
    let got = marks(&mut server, &dir.join("test.polars"));
    assert_eq!(got, Some(vec![]));
    std::fs::remove_dir_all(&dir).unwrap();
}
