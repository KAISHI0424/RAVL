//! T2778: a surface without vortex elements (`Nchordwise` 0) as an
//! information diagnostic on that number.
//!
//! - None, some and all surfaces empty: exact ranges and texts, with
//!   comments, tabs and commas in the file, and on CRLF text.
//! - All of AVL's samples: none has the note. The recorded files of
//!   `tests/data/empty-strips` have it where AVL lists strips without loads.
//! - When all are empty, the text is `volar check`'s (its own test,
//!   `no_vortices.rs`, pins the same words).

use std::path::Path;

use lsp_types::{Diagnostic, DiagnosticSeverity, Position, Range};
use serde_json::Value;
use volar_lsp::diagnostics::avl_diagnostics;
use volar_testdata::{runs_dir, workspace_root};

const ALL: &str = "no surface has vortex elements (Nchordwise is 0): the surfaces carry no load \
                   and the far field is NaN, as in AVL";

fn notes(text: &str, path: Option<&Path>) -> Vec<Diagnostic> {
    let mut all = avl_diagnostics(text, path);
    let planes = "iYsym and iZsym are both on"; // T3129, greff has one
    all.retain(|d| {
        d.severity == Some(DiagnosticSeverity::INFORMATION) && !d.message.starts_with(planes)
    });
    all
}

/// (line, first and last column, message) of each, 0-based.
fn keys(text: &str) -> Vec<(u32, u32, u32, String)> {
    notes(text, None)
        .into_iter()
        .map(|d| {
            assert_eq!(d.source.as_deref(), Some("volar"));
            assert_eq!(d.range.start.line, d.range.end.line);
            let (a, b) = (d.range.start.character, d.range.end.character);
            (d.range.start.line, a, b, d.message)
        })
        .collect()
}

fn one(name: &str) -> String {
    format!(
        "surface `{name}` has no vortex elements (Nchordwise is below 1): it carries no load, as in AVL"
    )
}

/// A wing and a tail with the given spacing lines, the tail's after a comment.
fn model(wing: &str, tail: &str) -> String {
    format!(
        "T\n0.0\n0 0 0.0\n4.0 1.0 4.0\n0.0 0.0 0.0\n\
         SURFACE\nWing\n{wing}\nSECTION\n0 0 0 1 0\nSECTION\n0 2 0 1 0\n\
         SURFACE\nTail é\n# Nchord Cspace\n{tail}\nSECTION\n3 0 0 1 0\nSECTION\n3 1 0 1 0\n"
    )
}

#[test]
fn none_some_and_all() {
    let full = "4 1.0 6 1.0";
    let wing = |a, b, m: &str| (7, a, b, m.to_string());
    let tail = |a, b, m: &str| (15, a, b, m.to_string());
    let wing_only = one("Wing");
    let tail_only = one("Tail é");
    let cases = [
        (full, full, vec![]),
        (full, "0 1.0 4 1.0", vec![tail(0, 1, &tail_only)]),
        (full, "\t 0\t1.0 4 1.0", vec![tail(2, 3, &tail_only)]),
        (full, "  00,1.0,4,1.0", vec![tail(2, 4, &tail_only)]),
        ("0 1.0 6 1.0", full, vec![wing(0, 1, &wing_only)]),
        (
            " 0 1.0 6 1.0",
            "0 1.0 4 1.0",
            vec![wing(1, 2, ALL), tail(0, 1, ALL)],
        ),
        // AVL takes a negative number as none.
        (full, " -2 1.0 4 1.0", vec![tail(1, 3, &tail_only)]),
        // One chordwise vortex is enough.
        ("1 1.0 6 1.0", "1 1.0 4 1.0", vec![]),
    ];
    for (w, t, want) in cases {
        let text = model(w, t);
        assert_eq!(keys(&text), want, "{w:?} {t:?}");
        assert_eq!(keys(&text.replace('\n', "\r\n")), want, "{w:?} {t:?} CRLF");
    }
}

/// A model without any surface has nothing to mark.
#[test]
fn bodies_only() {
    let head = "T\n0.0\n0 0 0.0\n4.0 1.0 4.0\n0.0 0.0 0.0\n";
    assert_eq!(keys(head), []);
}

#[test]
fn the_recorded_files() {
    let dir = workspace_root().join("tests/data/empty-strips");
    for (file, line, message) in [
        ("tail-last.avl", 16, one("Tail")),
        ("all-empty.avl", 7, ALL.to_string()),
    ] {
        let path = dir.join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        let got = notes(&text, Some(&path));
        let [d] = &got[..] else {
            panic!("{file}: {got:?}");
        };
        let at = |c| Position::new(line, c);
        assert_eq!(d.range, Range::new(at(0), at(1)), "{file}");
        assert_eq!(d.message, message, "{file}");
    }
}

#[test]
fn no_sample_has_one() {
    let mut files = 0;
    for entry in std::fs::read_dir(runs_dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "avl") {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        let text = volar_io::text::decode(&bytes).text.into_owned();
        assert_eq!(notes(&text, Some(&path)), [], "{}", path.display());
        let none = marked(&text, Some(&path)).concat();
        assert!(none.iter().all(Option::is_none), "{}", path.display());
        files += 1;
    }
    assert!(files > 20, "{files}");
}

/// T3087: the `noVortices` of each surface of the model tree's answer and of
/// the 3D view's (images included), whose empty surfaces have no panel but
/// their strips.
fn marked(text: &str, path: Option<&Path>) -> [Vec<Option<String>>; 2] {
    let of = |v: &Value| -> Vec<Option<String>> {
        let list = v["surfaces"].as_array().unwrap().iter();
        list.map(|s| s.get("noVortices").map(|n| n.as_str().unwrap().into()))
            .collect()
    };
    let drawn = volar_lsp::geometry::avl_geometry(text, path);
    for s in drawn["surfaces"].as_array().unwrap() {
        let count = |key: &str| s[key].as_array().unwrap().len();
        assert_eq!(s.get("noVortices").is_some(), count("panels") == 0, "{s}");
        assert!(count("strips") > 0, "{s}");
    }
    [of(&volar_lsp::model::avl_model(text, path)), of(&drawn)]
}

#[test]
fn the_tree_and_the_3d_view_mark_the_same_surfaces() {
    let full = "4 1.0 6 1.0";
    let (wing, tail) = (Some(one("Wing")), Some(one("Tail é")));
    let all = Some(ALL.to_string());
    let cases = [
        (full, full, [None, None]),
        (full, "0 1.0 4 1.0", [None, tail.clone()]),
        (full, "-2 1.0 4 1.0", [None, tail]),
        ("0 1.0 6 1.0", full, [wing, None]),
        ("0 1.0 6 1.0", "0 1.0 4 1.0", [all.clone(), all]),
    ];
    for (w, t, want) in cases {
        let text = model(w, t);
        let both = [want.to_vec(), want.to_vec()];
        assert_eq!(marked(&text, None), both, "{w:?} {t:?}");
    }
    // An image has its surface's note.
    let text = model("0 1.0 6 1.0", full).replacen("SECTION", "YDUPLICATE\n0\nSECTION", 1);
    let wing = Some(one("Wing"));
    let want = [vec![wing.clone(), None], vec![wing.clone(), wing, None]];
    assert_eq!(marked(&text, None), want);
    // Nothing is marked while the file has an error.
    let broken = format!("{}SURFACE\nX\nno number\n", model("0 1.0 6 1.0", full));
    let m = volar_lsp::model::avl_model(&broken, None);
    assert_eq!(m["status"], "error");
    for s in m["surfaces"].as_array().unwrap() {
        assert!(s.get("noVortices").is_none(), "{s}");
    }
}
