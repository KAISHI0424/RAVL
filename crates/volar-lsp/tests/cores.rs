//! T3014: a wake whose vortex cores reach a tail (T2675) as a hint on the
//! tail's name, and the quick fix that writes the `CORE` line it names.
//!
//! - Every one of AVL's samples: the hints are `volar check`'s notes, each on
//!   the name of its surface; the fix ends them all, on LF and CRLF text, and
//!   changes only the `CORE` lines.
//! - Where the line goes: before the first surface or body, or in place of the
//!   last `CORE` line's numbers, its comment kept.
//! - Through the server; only on the hint's line; not preferred; none without
//!   a hint (b737, whose surfaces share a `COMPONENT`).
//! - A name longer than AVL's 40 bytes, two surfaces' hints of one fix.

use std::path::{Path, PathBuf};

use lsp_types::{CodeAction, Diagnostic, DiagnosticSeverity, TextEdit, Uri};
use volar_geom::mesh::Mesh;
use volar_lsp::cores::core_fix;
use volar_lsp::diagnostics::{avl_diagnostics, path_to_uri};
use volar_testdata::runs_dir;

fn hints(d: &[Diagnostic]) -> Vec<&Diagnostic> {
    d.iter()
        .filter(|d| d.severity == Some(DiagnosticSeverity::HINT))
        .filter(|d| d.message.starts_with("the wake of "))
        .collect()
}

fn fix(text: &str, path: &Path, lines: (u32, u32)) -> Option<CodeAction> {
    let uri = path_to_uri(path).unwrap();
    core_fix(text, &uri, path, lines, &avl_diagnostics(text, Some(path)))
}

fn the_edit(a: &CodeAction, path: &Path) -> TextEdit {
    let edit = a.edit.as_ref().unwrap();
    let all: Vec<_> = edit.changes.as_ref().unwrap().iter().collect();
    let [(uri, edits)] = all[..] else {
        panic!("one file");
    };
    assert_eq!(*uri, path_to_uri(path).unwrap());
    let [e] = &edits[..] else {
        panic!("one edit");
    };
    e.clone()
}

/// `text` (ASCII where the edit is) with `e` made.
fn applied(text: &str, e: &TextEdit) -> String {
    let at = |p: lsp_types::Position| {
        let start: usize = text
            .split_inclusive('\n')
            .take(p.line as usize)
            .map(str::len)
            .sum();
        start + p.character as usize
    };
    let (a, b) = (at(e.range.start), at(e.range.end));
    format!("{}{}{}", &text[..a], e.new_text, &text[b..])
}

fn notes(text: &str, dir: &Path) -> Vec<String> {
    let avl = volar_geom::input::load_avl_bytes(text.as_bytes(), dir).unwrap();
    let mesh = Mesh::from_avl(&avl, dir, false).unwrap();
    let cores = mesh.wake_cores(avl.header.core_used());
    cores.iter().map(ToString::to_string).collect()
}

#[test]
fn every_samples_hints_and_their_fix() {
    let dir = runs_dir();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "avl"))
        .collect();
    files.sort();
    let mut with = 0;
    for path in &files {
        let bytes = std::fs::read(path).unwrap();
        // The text as an editor's own, not the file's bytes: UTF-8.
        let lf = volar_io::text::decode(&bytes).text.replace("\r\n", "\n");
        let shown = path.display();
        for end in ["\n", "\r\n"] {
            let text = lf.replace('\n', end);
            let d = avl_diagnostics(&text, Some(path));
            let found = hints(&d);
            let got: Vec<String> = found.iter().map(|d| d.message.clone()).collect();
            if d.iter()
                .all(|d| d.severity != Some(DiagnosticSeverity::ERROR))
            {
                assert_eq!(got, notes(&text, &dir), "{shown}");
            }
            let all = (0, u32::MAX);
            let Some(first) = found.first() else {
                assert_eq!(fix(&text, path, all), None, "{shown}");
                continue;
            };
            with += 1;
            let line = first.range.start.line;
            let name = text.lines().nth(line as usize).unwrap().trim();
            assert!(
                first.message.contains(&format!(" from {name}, ")),
                "{shown}"
            );
            let action = fix(&text, path, (line, line)).unwrap();
            assert_eq!(fix(&text, path, (0, line - 1)), None, "{shown}");
            assert_eq!(fix(&text, path, (line + 1, line + 1)), None, "{shown}");
            assert_eq!(fix(&text, path, all).as_ref(), Some(&action), "{shown}");
            assert_eq!(action.is_preferred, None);
            let mine: Vec<Diagnostic> = found.iter().copied().cloned().collect();
            assert_eq!(action.diagnostics.as_ref(), Some(&mine), "{shown}");
            // The numbers of the note, on a line of their own before the
            // first surface or body.
            let said = first.message.split("`CORE` ").nth(1).unwrap();
            let numbers = said.strip_suffix(" keep them apart").unwrap();
            assert_eq!(action.title, format!("Add `CORE` {numbers}"), "{shown}");
            let fixed = applied(&text, &the_edit(&action, path));
            let added = format!("CORE{end}{numbers}{end}");
            let at = fixed.find(&added).unwrap();
            assert_eq!(fixed.replacen(&added, "", 1), text, "{shown}");
            let next = fixed[at + added.len()..].to_uppercase();
            assert!(
                next.starts_with("SURF") || next.starts_with("BODY"),
                "{shown}"
            );
            assert_eq!(
                hints(&avl_diagnostics(&fixed, Some(path))).len(),
                0,
                "{shown}"
            );
            assert_eq!(notes(&fixed, &dir), Vec::<String>::new(), "{shown}");
        }
    }
    // 21 samples, each with both line ends.
    assert_eq!((files.len(), with), (55, 42));
}

/// A wing with the lines `core` before it, and tails behind it: name and
/// height.
fn model(core: &str, tails: &[(&str, f64)]) -> String {
    let mut s = format!(
        "M\n0.0\n0 0 0.0\n8. 1. 8.\n0. 0. 0.\n{core}SURFACE\nWing\n4 1. 8 1.\nCOMPONENT\n1\n\
         YDUPLICATE\n0.\nSECTION\n0 0 0 1 0\nSECTION\n0 4 0 1 0\n"
    );
    for (name, z) in tails {
        s += &format!(
            "SURFACE\n{name}\n3 1. 4 1.\nCOMPONENT\n2\nYDUPLICATE\n0.\nSECTION\n4 0 {z} .5 0\n\
             SECTION\n4 1.5 {z} .5 0\n"
        );
    }
    s
}

#[test]
fn a_core_line_already_there_is_changed() {
    let path = runs_dir().join("not-there.avl");
    let tail = [("Tail", 0.3)];
    let numbers = |text: &str| {
        let d = avl_diagnostics(text, Some(&path));
        let m = hints(&d)[0].message.clone();
        let said = m.split("`CORE` ").nth(1).unwrap().to_string();
        said.strip_suffix(" keep them apart").unwrap().to_string()
    };
    let all = (0, u32::MAX);
    // The last of two, which AVL uses; a comment, a tab and a comma stay out
    // of its way, and the source factor is kept.
    let core = "CORE\n0 0 1\nCORE\n! why\n  0.5,\t2.0 0.75  ! mine\n";
    let text = model(core, &tail);
    let n = numbers(&text);
    assert!(n.ends_with(" 0.75"), "{n}");
    let a = fix(&text, &path, all).unwrap();
    assert_eq!(a.title, format!("Change `CORE` to {n}"));
    let fixed = applied(&text, &the_edit(&a, &path));
    let want = format!("CORE\n0 0 1\nCORE\n! why\n  {n}  ! mine\n");
    assert_eq!(fixed, model(&want, &tail));
    assert_eq!(notes(&fixed, &runs_dir()), Vec::<String>::new());

    // Without one, before the first body too.
    let body = "BODY\nPod\n8 1.\nBFIL\nfuseSupra.dat\n";
    let text = model(body, &tail);
    let a = fix(&text, &path, all).unwrap();
    let fixed = applied(&text, &the_edit(&a, &path));
    let n = numbers(&text);
    assert_eq!(fixed, model(&format!("CORE\n{n}\n{body}"), &tail));

    // Cores of nothing: no hint and no fix.
    assert_eq!(fix(&model("CORE\n0 0 1\n", &tail), &path, all), None);
}

#[test]
fn two_tails_and_a_long_name() {
    let path = runs_dir().join("not-there.avl");
    // 45 bytes: AVL keeps 40, and nothing of the image's ` (YDUP)`.
    let long = "The horizontal tail of the first prototype B2";
    let tails = [(long, 0.6), ("Low tail", 0.3)];
    let text = model("", &tails);
    let d = avl_diagnostics(&text, Some(&path));
    let found = hints(&d);
    assert_eq!(found.len(), 2, "{found:?}");
    let lines: Vec<&str> = text.lines().collect();
    for (h, (name, _)) in found.iter().zip(tails) {
        assert_eq!(lines[h.range.start.line as usize], name);
        let kept = name[..name.len().min(40)].trim_end();
        assert!(
            h.message.contains(&format!(" from {kept}, inside")),
            "{}",
            h.message
        );
    }
    // Either's fix is the lower one's numbers, and ends both.
    let actions: Vec<CodeAction> = found
        .iter()
        .map(|h| {
            let l = h.range.start.line;
            fix(&text, &path, (l, l)).unwrap()
        })
        .collect();
    assert_eq!(actions[0], actions[1]);
    assert_eq!(actions[0].diagnostics.as_ref().unwrap().len(), 2);
    let fixed = applied(&text, &the_edit(&actions[0], &path));
    assert_eq!(notes(&fixed, &runs_dir()), Vec::<String>::new());
    let low = found[1].message.split("`CORE` ").nth(1).unwrap();
    assert_eq!(
        format!(
            "{} keep them apart",
            &actions[0].title["Add `CORE` ".len()..]
        ),
        low
    );
}

#[test]
fn through_the_server_and_none_for_b737() {
    use lsp_server::{Notification, Request};
    let path = runs_dir().join("vanilla.avl");
    let uri = path_to_uri(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let mut server = volar_lsp::Server::new();
    let open = |uri: &Uri, text: &str| {
        Notification::new(
            "textDocument/didOpen".to_string(),
            serde_json::json!({"textDocument":
                {"uri": uri, "languageId": "avl", "version": 1, "text": text}}),
        )
    };
    server.handle_notification(open(&uri, &text));
    let d = avl_diagnostics(&text, Some(&path));
    let range = hints(&d)[0].range;
    let r = server.handle_request(Request::new(
        1.into(),
        "textDocument/codeAction".to_string(),
        serde_json::json!({"textDocument": {"uri": uri}, "range": range,
            "context": {"diagnostics": []}}),
    ));
    let got: Vec<CodeAction> = serde_json::from_value(r.response_result.unwrap()).unwrap();
    let line = range.start.line;
    assert_eq!(got, [fix(&text, &path, (line, line)).unwrap()]);
    assert_eq!(got[0].title, "Add `CORE` 0 0.22 1");

    let path = runs_dir().join("b737.avl");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(hints(&avl_diagnostics(&text, Some(&path))).is_empty());
    assert_eq!(fix(&text, &path, (0, u32::MAX)), None);
}
