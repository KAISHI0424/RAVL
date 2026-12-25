//! T516: keyword completion in `.avl` files.

use std::collections::BTreeSet;

use lsp_types::{InsertTextFormat, Position};
use volar_lsp::completion::{avl_completion, keyword_allowed, keyword_items, keyword_snippet};
use volar_lsp::layout::{KEYWORDS, lsp_lines, roles};
use volar_testdata::{runs_dir, workspace_root};

fn read(name: &str) -> String {
    volar_io::text::decode(&std::fs::read(runs_dir().join(name)).unwrap())
        .text
        .into_owned()
}

/// The 4-letter keys the parser matches on (`volar-io` `avl/parse.rs`).
fn parser_keys() -> BTreeSet<String> {
    let src =
        std::fs::read_to_string(workspace_root().join("crates/volar-io/src/avl/parse.rs")).unwrap();
    let start = src.find("\"EOF \" => {").expect("keyword match");
    let mut keys = BTreeSet::new();
    for line in src[start..].lines() {
        let t = line.trim_start();
        let t = t.strip_prefix("k @ (").unwrap_or(t);
        if !t.starts_with('"') || !t.trim_end().ends_with("=> {") {
            continue;
        }
        for part in t.split('|') {
            let p = part
                .trim()
                .trim_end_matches("=> {")
                .trim()
                .trim_end_matches(')');
            let p = p.trim().trim_matches('"');
            if p.len() == 4 {
                keys.insert(p.to_string());
            }
        }
    }
    keys
}

#[test]
fn completion_list_equals_the_parsers_keywords() {
    let items = keyword_items();
    let keys: BTreeSet<String> = items
        .iter()
        .map(|i| format!("{:<4}", &i.label[..i.label.len().min(4)]))
        .collect();
    assert_eq!(keys, parser_keys());
    assert_eq!(items.len(), KEYWORDS.len());
    for i in &items {
        assert_eq!(i.insert_text_format, Some(InsertTextFormat::SNIPPET));
        let snippet = i.insert_text.as_deref().unwrap();
        assert!(snippet.starts_with(&i.label), "{snippet}");
        // Each item's snippet parses back to the keyword with AVL's lexer.
        assert_eq!(
            volar_io::lexer::keyword(snippet.lines().next().unwrap()),
            format!("{:<4}", &i.label[..i.label.len().min(4)])
        );
    }
}

#[test]
fn exact_snippets() {
    assert_eq!(
        keyword_snippet("SURF").unwrap(),
        "SURFACE\n${1:name}\n${2:Nchord}  ${3:Cspace}"
    );
    assert_eq!(
        keyword_snippet("SECT").unwrap(),
        "SECTION\n${1:Xle}  ${2:Yle}  ${3:Zle}  ${4:Chord}  ${5:Ainc}"
    );
    assert_eq!(
        keyword_snippet("CONT").unwrap(),
        "CONTROL\n${1:name}  ${2:gain}  ${3:Xhinge}  ${4:Xhvec}  ${5:Yhvec}  ${6:Zhvec}  ${7:SgnDup}"
    );
    assert_eq!(keyword_snippet("AFIL").unwrap(), "AFILE\n${1:file.dat}");
    assert_eq!(
        keyword_snippet("AIRF").unwrap(),
        "AIRFOIL\n${1:1.0}  ${2:0.0}"
    );
    assert_eq!(keyword_snippet("NOWA").unwrap(), "NOWAKE");
    assert_eq!(keyword_snippet("EOF ").unwrap(), "EOF");
    assert_eq!(
        keyword_snippet("BSEC").unwrap(),
        "BSEC\n${1:Xc}  ${2:Yc}  ${3:Zc}  ${4:Rady}"
    );
}

/// A snippet with its placeholders filled by their default text is a
/// keyword block AVL reads with no warning.
#[test]
fn filled_snippets_load_cleanly() {
    let fill = |s: &str| {
        let mut out = String::new();
        let mut rest = s;
        while let Some(i) = rest.find("${") {
            out.push_str(&rest[..i]);
            let j = rest[i..].find('}').unwrap() + i;
            let inner = &rest[i + 2..j];
            let text = inner.split_once(':').unwrap().1;
            // Numbers stand in for column names.
            let keep = text.chars().next().unwrap().is_ascii_digit()
                || matches!(text, "name" | "file.dat");
            out.push_str(if keep { text } else { "1" });
            rest = &rest[j + 1..];
        }
        out + rest
    };
    let head = "T\n0\n0 0 0\n1 1 1\n0 0 0\n";
    let surface = format!(
        "{}\n{}\n",
        fill(&keyword_snippet("SURF").unwrap()),
        fill(&keyword_snippet("SECT").unwrap())
    );
    let text = format!(
        "{head}{surface}{}\n{}\n",
        fill(&keyword_snippet("CONT").unwrap()),
        fill(&keyword_snippet("SECT").unwrap())
    );
    let file =
        volar_geom::input::load_avl_bytes(text.as_bytes(), std::path::Path::new("")).unwrap();
    assert!(file.warnings.is_empty(), "{:?}", file.warnings);
    assert_eq!(roles(&text).len(), 5 + 3 + 2 + 2 + 2);
}

#[test]
fn where_keywords_are_offered_in_vanilla() {
    let t = read("vanilla.avl");
    let at = |l: u32, c: u32| keyword_allowed(&t, Position::new(l, c));
    // Header lines and their comments.
    assert!(!at(0, 0) && !at(2, 0) && !at(8, 0) && !at(9, 0));
    // A keyword line.
    assert!(at(12, 0) && at(12, 3));
    // Its name and data lines.
    assert!(!at(13, 0) && !at(15, 0));
    // Blank line after the SECTION data and before AFILE: a keyword fits.
    assert!(at(26, 0));
    // After the first word of a keyword line.
    assert!(!at(12, 8));
    // Comment lines.
    assert!(!at(16, 0) && !at(24, 0));
    // Past the last line.
    assert!(!at(9999, 0));
    assert!(avl_completion(&t, Position::new(15, 0)).is_empty());
    assert_eq!(
        avl_completion(&t, Position::new(26, 0)).len(),
        KEYWORDS.len()
    );
}

#[test]
fn no_keyword_where_avl_expects_a_line_or_inside_a_point_list() {
    let t = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\n\nW\n4 1\nSECTION\n\n0 0 0 1 0\nAIRFOIL\n1 0\n\n0 0\n1 0\n\nEOF\n\n";
    let lines = lsp_lines(t);
    let got: Vec<String> = (0..lines.len() as u32)
        .filter(|&l| keyword_allowed(t, Position::new(l, 0)))
        .map(|l| (l + 1).to_string())
        .collect();
    // 6 SURFACE, 10 SECTION, 13 AIRFOIL, 18 blank after the points, 19 EOF.
    // Not 7 or 11 (a name or data line is still expected), not 15 (inside
    // the point list), not 20 (after EOF).
    assert_eq!(got, ["6", "10", "13", "18", "19"]);
}

#[test]
fn every_keyword_line_of_every_sample_offers_completion() {
    let mut n = 0;
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        if p.extension().and_then(|x| x.to_str()) != Some("avl") {
            continue;
        }
        let t = volar_io::text::decode(&std::fs::read(&p).unwrap())
            .text
            .into_owned();
        for r in roles(&t) {
            let pos = Position::new(r.line.number as u32 - 1, r.line.column as u32 - 1);
            let allowed = keyword_allowed(&t, pos);
            match r.role {
                volar_lsp::layout::Role::Keyword(_) => {
                    assert!(allowed, "{p:?} line {}", r.line.number);
                    n += 1;
                }
                volar_lsp::layout::Role::Other => {}
                _ => assert!(!allowed, "{p:?} line {}", r.line.number),
            }
        }
    }
    assert!(n > 500, "{n}");
}

/// T2397: on the line after AFILE or BFILE, the .dat files beside the
/// .avl file and one folder down; elsewhere the keyword list as before;
/// nothing new without a path.
#[test]
fn afile_line_completes_dat_files() {
    let dir = std::env::temp_dir().join(format!(
        "volar-afile-complete-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("foils")).unwrap();
    for f in ["b.dat", "a.DAT", "notes.txt", "foils/c.dat"] {
        std::fs::write(dir.join(f), "X\n").unwrap();
    }
    let avl = dir.join("m.avl");
    let text = "Plane\n0.0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nWing\n8 1.0\nSECTION\n0 0 0 1 0\nAFILE\n\nBODY\nFuse\n10 1.0\nBFILE x\n# comment\nfu\n";
    let labels = |line: u32, path: Option<&std::path::Path>| -> Vec<String> {
        volar_lsp::completion::avl_completion_at(text, path, lsp_types::Position::new(line, 0))
            .into_iter()
            .map(|i| i.label)
            .collect()
    };
    let dats = vec!["a.DAT", "b.dat", "foils/c.dat"];
    assert_eq!(labels(11, Some(&avl)), dats, "blank line after AFILE");
    assert_eq!(labels(17, Some(&avl)), dats, "after BFILE and a comment");
    // Not after another keyword: the keyword list, as without a path.
    assert_eq!(
        labels(13, Some(&avl)),
        labels(13, None),
        "a body's name line"
    );
    assert!(!labels(11, None).contains(&"a.DAT".to_string()));
    let item = &volar_lsp::completion::avl_completion_at(
        text,
        Some(&avl),
        lsp_types::Position::new(11, 0),
    )[0];
    assert_eq!(item.kind, Some(lsp_types::CompletionItemKind::FILE));
    assert_eq!(item.detail.as_deref(), Some("airfoil or body file"));
    std::fs::remove_dir_all(dir).unwrap();
}

/// T2945: a file picked under AFILE replaces the whole name AVL reads there,
/// dots, folders and spaces included, and keeps the blanks, quotes and
/// comment around it; none past the `!` or beside the quotes.
#[test]
fn a_picked_airfoil_file_replaces_the_whole_name() {
    let dir = std::env::temp_dir().join(format!("volar-afile-edit-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("foils")).unwrap();
    for f in ["a1.dat", "foils/a 2.dat"] {
        std::fs::write(dir.join(f), "X\n").unwrap();
    }
    let avl = dir.join("m.avl");
    let head = "Plane\n0.0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nWing\n8 1.0\nSECTION\n0 0 0 1 0\nAFILE\n";
    // `|` is the cursor and `<`, `>` the ends of what an item replaces.
    for line in [
        "<|>",
        "  <|>",
        "<a1.|>",
        "<foils/a |>",
        "  <foils/a 2.|dat>  ! é𝒙 mine",
        "<|a1.dat>",
        "é𝒙 \"<foils/a|>\" 0.0 1.0",
        "\"<a1.d|",
        "\"<|>\"",
        " <|  a1.dat>",
        "<a1.dat |> ! note",
    ] {
        let clean = line.replace(['<', '|', '>'], "");
        let column = |mark: char| {
            let before = &line[..line.find(mark).unwrap_or(line.len())];
            before.replace(['<', '|'], "").encode_utf16().count() as u32
        };
        for end in ["\n", "\r\n"] {
            let text = format!("{head}{clean}\nSECTION\n").replace('\n', end);
            let items = volar_lsp::completion::avl_completion_at(
                &text,
                Some(&avl),
                lsp_types::Position::new(11, column('|')),
            );
            let range = lsp_types::Range::new(
                lsp_types::Position::new(11, column('<')),
                lsp_types::Position::new(11, column('>')),
            );
            let edits: Vec<_> = items.into_iter().map(|i| i.text_edit.unwrap()).collect();
            let want = ["a1.dat", "foils/a 2.dat"].map(|n| {
                lsp_types::CompletionTextEdit::Edit(lsp_types::TextEdit::new(range, n.to_string()))
            });
            assert_eq!(edits, want, "{line}");
        }
    }
    for line in ["a1.dat ! a|", "\"a1.dat\" 0|", "|x \"a1.dat\""] {
        let text = format!("{head}{}\n", line.replace('|', ""));
        let at = lsp_types::Position::new(11, line.find('|').unwrap() as u32);
        let got = volar_lsp::completion::avl_completion_at(&text, Some(&avl), at);
        assert!(got.is_empty(), "{line}: {got:?}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// T2579: the line under NACA offers the common 4-digit sections, each
/// with its hover's text (T2578); no other line does.
#[test]
fn naca_line_completes_common_sections() {
    let head = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nNACA wing\n8 1 4 1\nSECTION\n0 0 0 1 0\n";
    let items = |text: &str, line: u32, character: u32| {
        volar_lsp::completion::avl_completion(text, lsp_types::Position::new(line, character))
    };
    let details = |v: Vec<lsp_types::CompletionItem>| -> Vec<String> {
        v.into_iter()
            .map(|i| format!("{} | {}", i.label, i.detail.unwrap_or_default()))
            .collect()
    };
    let symmetric =
        |t: u32| format!("00{t:02} | NACA 00{t:02}: symmetric (no camber), {t} % thickness");
    let cambered = |c: u32, t: u32| {
        format!("{c}4{t:02} | NACA {c}4{t:02}: {c} % camber at 40 % of the chord, {t} % thickness")
    };
    let mut want: Vec<String> = [6, 8, 9, 10, 12, 15, 18, 21, 24].map(symmetric).to_vec();
    want.extend([(1, 8), (1, 10), (1, 12)].map(|(c, t)| cambered(c, t)));
    want.extend([(2, 8), (2, 10), (2, 12), (2, 15)].map(|(c, t)| cambered(c, t)));
    want.extend([(4, 12), (4, 15), (4, 18)].map(|(c, t)| cambered(c, t)));
    // An empty line, a started and a whole number, an indented one, a
    // keyword with its range, a comment between, and the end of the file.
    for (tail, line, character) in [
        ("NACA\n\nSECTION\n0 1 0 1 0\n", 11, 0),
        ("NACA\n24\n", 11, 2),
        ("NACA\n2412\n", 11, 4),
        ("NACA\n  2\n", 11, 3),
        ("naca 0.0 0.8\n\n", 11, 0),
        ("NACA\n# note\n\n", 12, 0),
        ("NACA\n", 11, 0),
        ("NACA\r\n\r\nCLAF\r\n1.1\r\n", 11, 0),
    ] {
        let text = format!("{head}{tail}");
        let got = items(&text, line, character);
        assert!(
            got.iter()
                .all(|i| i.kind == Some(lsp_types::CompletionItemKind::VALUE))
        );
        assert_eq!(details(got), want, "{tail:?}");
    }
    // Each one is a section AVL reads as it is meant to be.
    for n in volar_lsp::completion::NACA_SECTIONS {
        let file = volar_geom::input::load_avl_bytes(
            format!("{head}NACA\n{n}\nSECTION\n0 1 0 1 0\nNACA\n{n}\n").as_bytes(),
            std::path::Path::new(""),
        )
        .unwrap();
        assert!(file.warnings.is_empty(), "{n}: {:?}", file.warnings);
    }
    // After the number, in a comment, on the keyword's own line, on the
    // next line, under a surface whose name starts with NACA, past EOF.
    let none = |tail: &str, line: u32, character: u32| {
        let got = items(&format!("{head}{tail}"), line, character);
        assert!(
            got.iter().all(|i| i.label != "2412"),
            "{tail:?} {line}:{character}"
        );
    };
    none("NACA\n2412 x\n", 11, 5);
    none("NACA\n# 2\n", 11, 3);
    none("NACA\n2412\n", 10, 0);
    none("NACA\n2412\n\n", 12, 0);
    none("", 7, 0);
    none("EOF\nNACA\n\n", 12, 0);
    none("NACA\n", 40, 0);
}
