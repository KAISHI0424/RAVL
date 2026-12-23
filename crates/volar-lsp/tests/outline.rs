//! T504: the outline (document symbols) of `.avl` files.

use std::path::Path;

use lsp_types::{DocumentSymbol, Position, Range};
use proptest::prelude::*;
use volar_lsp::outline::avl_symbols;
use volar_testdata::{runs_dir, workspace_root};

fn read(path: &Path) -> String {
    volar_io::text::decode(&std::fs::read(path).unwrap())
        .text
        .into_owned()
}

/// One line per symbol: indent, name, detail, kind, range.
fn dump(symbols: &[DocumentSymbol], depth: usize, out: &mut String) {
    for s in symbols {
        let r = s.range;
        out.push_str(&format!(
            "{}{} [{}] {:?} {}:{}-{}:{}\n",
            "  ".repeat(depth),
            s.name,
            s.detail.as_deref().unwrap_or(""),
            s.kind,
            r.start.line,
            r.start.character,
            r.end.line,
            r.end.character
        ));
        dump(s.children.as_deref().unwrap_or(&[]), depth + 1, out);
    }
}

fn outline(text: &str) -> String {
    let mut out = String::new();
    dump(&avl_symbols(text), 0, &mut out);
    out
}

/// Checked by hand against the file's line numbers (0-based here).
#[test]
fn vanilla_outline_exact() {
    assert_eq!(
        outline(&read(&runs_dir().join("vanilla.avl"))),
        "\
Plane Vanilla [configuration] Package 0:0-8:20
Wing [Nchord 8, Nspan 12] Class 12:0-55:3
  Section 1 [y 0., chord 1.0] Property 23:0-38:3
    flap [control] Event 31:0-32:40
    aileron [control] Event 34:0-35:41
  Section 2 [y 5.0, chord 0.6] Property 40:0-55:3
    flap [control] Event 48:0-49:40
    aileron [control] Event 51:0-52:41
H-stab [Nchord 6, Nspan 6] Class 57:0-83:40
  Section 1 [y 0.0, chord 0.7] Property 69:0-75:40
    elevator [control] Event 74:0-75:40
  Section 2 [y 1.25, chord 0.42] Property 77:0-83:40
    elevator [control] Event 82:0-83:40
V-stab [Nchord 6, Nspan 5] Class 86:0-107:40
  Section 1 [y 0., chord 0.7] Property 93:0-99:40
    rudder [control] Event 98:0-99:40
  Section 2 [y 0., chord 0.42] Property 101:0-107:40
    rudder [control] Event 106:0-107:40
"
    );
}

/// Snapshots in `tests/outline/` for a sample with a body and one with
/// design variables. Set `VOLAR_UPDATE_SNAPSHOTS=1` to rewrite them.
#[test]
fn sample_outline_snapshots() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/outline");
    for name in ["bd.avl", "testdes.avl"] {
        let got = outline(&read(&runs_dir().join(name)));
        let snap = dir.join(format!("{name}.txt"));
        if std::env::var("VOLAR_UPDATE_SNAPSHOTS").as_deref() == Ok("1") {
            std::fs::write(&snap, &got).unwrap();
        }
        let want = std::fs::read_to_string(&snap)
            .unwrap()
            .replace("\r\n", "\n");
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn small_cases_exact() {
    // Comments, an inline '!', lower-case keywords, a control with no data
    // line, a section before any surface (ignored), and EOF ending the file.
    let src = "# c\nTitle\n0\nsect\n0 0 0 1 0\nsurf ! x\nWing ! y\n4 1\n\
               SECTION\n0 1 2 3 0\nCONTROL\nSECTION\n0 2 0 1 0\nDESIGN\ntwist 1\n\
               EOF\nBODY\nNot read\n";
    assert_eq!(
        outline(src),
        "\
Title [configuration] Package 1:0-2:1
Wing [Nchord 4] Class 5:0-14:7
  Section 1 [y 1, chord 3] Property 8:0-10:7
    (no name) [control] Event 10:0-10:7
  Section 2 [y 2, chord 1] Property 11:0-14:7
    twist [design] Constant 13:0-14:7
"
    );
    // CRLF and lone CR line ends give the same outline as LF.
    for nl in ["\r\n", "\r"] {
        assert_eq!(outline(&src.replace('\n', nl)), outline(src));
    }
    assert_eq!(outline(""), "");
    assert_eq!(
        outline("Title only\n"),
        "Title only [configuration] Package 0:0-0:10\n"
    );
    // A non-BMP character counts 2 UTF-16 units at a range end.
    assert_eq!(
        outline("T\u{1F600}\n"),
        "T\u{1F600} [configuration] Package 0:0-0:3\n"
    );
}

fn inside(inner: Range, outer: Range) -> bool {
    let le = |a: Position, b: Position| (a.line, a.character) <= (b.line, b.character);
    le(outer.start, inner.start) && le(inner.end, outer.end)
}

/// Every symbol's range lies in the file, its selection inside its range,
/// its children inside it, and siblings do not overlap.
fn check_invariants(text: &str, symbols: &[DocumentSymbol], parent: Option<Range>, what: &str) {
    let lines: Vec<&str> = volar_io::lexer::records(text).collect();
    let mut last_end: Option<Position> = None;
    for s in symbols {
        let r = s.range;
        assert!(r.start <= r.end, "{what}: {r:?}");
        let end_line = lines
            .get(r.end.line as usize)
            .copied()
            .unwrap_or_else(|| panic!("{what}: line {} past the end", r.end.line));
        let len: u32 = end_line.chars().map(|c| c.len_utf16() as u32).sum();
        assert!(r.end.character <= len, "{what}: {r:?}");
        assert!(
            inside(s.selection_range, r),
            "{what}: {:?} not in {r:?}",
            s.selection_range
        );
        if let Some(p) = parent {
            assert!(inside(r, p), "{what}: {r:?} not in parent {p:?}");
        }
        if let Some(e) = last_end {
            assert!(e < r.start, "{what}: siblings overlap at {r:?}");
        }
        last_end = Some(r.end);
        assert!(!s.name.is_empty(), "{what}");
        check_invariants(text, s.children.as_deref().unwrap_or(&[]), Some(r), what);
    }
}

fn avl_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            avl_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "avl") {
            out.push(p);
        }
    }
}

#[test]
fn every_sample_and_scenario_outline_is_well_formed() {
    let mut files = Vec::new();
    avl_files(&runs_dir(), &mut files);
    avl_files(&workspace_root().join("tests/data/avl-quirks"), &mut files);
    assert!(files.len() > 150, "{}", files.len());
    let mut surfaces = 0;
    for path in &files {
        let text = read(path);
        let symbols = avl_symbols(&text);
        check_invariants(&text, &symbols, None, &path.display().to_string());
        surfaces += symbols
            .iter()
            .filter(|s| s.kind == volar_lsp::outline::SURFACE_KIND)
            .count();
    }
    assert!(surfaces > 100);
}

/// The outline of each sample lists as many surfaces and bodies as VOLAR's
/// parser reads (YDUPLICATE images not counted), plus the bodies AVL drops
/// for an unreadable body file (the outline still shows them; a warning
/// says they are dropped).
#[test]
fn surface_and_body_counts_match_the_parser() {
    let mut files = Vec::new();
    avl_files(&runs_dir(), &mut files);
    for path in &files {
        let bytes = std::fs::read(path).unwrap();
        let file = volar_geom::input::load_avl_bytes(&bytes, path.parent().unwrap()).unwrap();
        let symbols = avl_symbols(&read(path));
        let count = |k| symbols.iter().filter(|s| s.kind == k).count();
        assert_eq!(
            count(volar_lsp::outline::SURFACE_KIND),
            file.surfaces.len(),
            "{}",
            path.display()
        );
        let dropped = file
            .warnings
            .iter()
            .filter(|w| w.message.contains("dropped, as AVL 3.52 drops it"))
            .count();
        assert_eq!(
            count(volar_lsp::outline::BODY_KIND),
            file.bodies.len() + dropped,
            "{}",
            path.display()
        );
        for (sym, surf) in symbols
            .iter()
            .filter(|s| s.kind == volar_lsp::outline::SURFACE_KIND)
            .zip(&file.surfaces)
        {
            assert_eq!(sym.name, surf.name.trim(), "{}", path.display());
            let sections = sym.children.as_deref().unwrap_or(&[]);
            assert_eq!(
                sections.len(),
                surf.sections.len(),
                "{} {}",
                path.display(),
                surf.name
            );
            for (sec, model) in sections.iter().zip(&surf.sections) {
                let controls: Vec<&str> = sec
                    .children
                    .as_deref()
                    .unwrap_or(&[])
                    .iter()
                    .filter(|c| c.kind == volar_lsp::outline::CONTROL_KIND)
                    .map(|c| c.name.as_str())
                    .collect();
                let names: Vec<&str> = model.controls.iter().map(|c| c.name.as_str()).collect();
                assert_eq!(controls, names, "{} {}", path.display(), surf.name);
            }
        }
    }
}

fn piece() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        Just("SURFACE\n"),
        Just("BODY\n"),
        Just("SECTION\n"),
        Just("CONTROL\n"),
        Just("DESIGN\n"),
        Just("EOF\n"),
        Just("Wing\n"),
        Just("0 1 0 1 0\n"),
        Just("# c\n"),
        Just("! c\n"),
        Just("\n"),
        Just("\r\n"),
        Just("\r"),
        Just("flap 1 0.7 0 0 0 1\n"),
        Just("YDUP\n"),
        Just("é\u{1F600}\n"),
        Just("  ! x\n"),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn random_files_give_well_formed_outlines(parts in proptest::collection::vec(piece(), 0..40)) {
        let text = parts.concat();
        let symbols = avl_symbols(&text);
        check_invariants(&text, &symbols, None, &format!("{text:?}"));
    }
}
