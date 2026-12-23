//! T508: column hints (inlay hints) before the numbers of `.avl` data lines.

use std::path::Path;

use lsp_types::{InlayHint, InlayHintLabel, Position, Range};
use proptest::prelude::*;
use volar_lsp::hints::avl_inlay_hints;
use volar_lsp::layout::{Data, Role, lsp_lines, roles};
use volar_testdata::{runs_dir, workspace_root};

fn read(path: &Path) -> String {
    volar_io::text::decode(&std::fs::read(path).unwrap())
        .text
        .into_owned()
}

fn everything() -> Range {
    Range::new(Position::new(0, 0), Position::new(u32::MAX, 0))
}

fn label(h: &InlayHint) -> &str {
    match &h.label {
        InlayHintLabel::String(s) => s,
        other => panic!("not a string label: {other:?}"),
    }
}

/// One line per hinted source line: `line: char label, char label, ...`.
fn dump(text: &str) -> String {
    let mut out = String::new();
    let mut last = None;
    for h in avl_inlay_hints(text, everything()) {
        if last != Some(h.position.line) {
            if last.is_some() {
                out.push('\n');
            }
            out.push_str(&format!("{}:", h.position.line + 1));
            last = Some(h.position.line);
        }
        out.push_str(&format!(" {}@{}", label(&h), h.position.character));
    }
    out.push('\n');
    out
}

#[test]
fn sample_hint_snapshots() {
    for name in ["vanilla", "bd", "b737"] {
        let got = dump(&read(&runs_dir().join(format!("{name}.avl"))));
        let snap = workspace_root().join(format!("crates/volar-lsp/tests/hints/{name}.txt"));
        if std::env::var("VOLAR_UPDATE_SNAPSHOTS").as_deref() == Ok("1") {
            std::fs::write(&snap, &got).unwrap();
            continue;
        }
        let want = std::fs::read_to_string(&snap)
            .unwrap()
            .replace("\r\n", "\n");
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn exact_hints_on_a_small_file() {
    let t = "T\n0.3\n0 0 0\n9 .9 10\n.5 0 0\n# c\n\nSURFACE\nWing\n8 1.0 Nchord Cspace\nSECTION\n 0, 0 0 1 2.0 3 1 9\nNACA 0.8\n2412\nAIRFOIL\n1 0\n0 0\nCONTROL\nflap 1 0.75 0 0 0 1\nBODY\nF\n15 1\n";
    assert_eq!(
        dump(t),
        "2: Mach:@0\n3: iYsym:@0 iZsym:@2 Zsym:@4\n4: Sref:@0 Cref:@2 Bref:@5\n5: Xref:@0 Yref:@3 Zref:@5\n\
         10: Nchord:@0 Cspace:@2\n12: Xle:@1 Yle:@4 Zle:@6 Chord:@8 Ainc:@10 Nspan:@14 Sspace:@16\n\
         13: X1:@5\n14: NACA:@0\n19: gain:@5 Xhinge:@7 Xhvec:@12 Yhvec:@14 Zhvec:@16 SgnDup:@18\n22: Nbody:@0 Bspace:@3\n"
    );
    // Every hint has a tooltip and padding after it.
    for h in avl_inlay_hints(t, everything()) {
        assert!(h.tooltip.is_some() && h.padding_right == Some(true));
    }
}

#[test]
fn hints_use_utf16_positions_and_lsp_line_ends() {
    let t = "T😀\r\n0.3\r0 0 0\n1 1 1\r\n0 0 0\n";
    assert_eq!(
        dump(t),
        "2: Mach:@0\n3: iYsym:@0 iZsym:@2 Zsym:@4\n4: Sref:@0 Cref:@2 Bref:@4\n5: Xref:@0 Yref:@2 Zref:@4\n"
    );
    // A number after a non-BMP character cannot happen on a data line, but
    // an indent of tabs is counted as characters.
    assert_eq!(dump("T\n\t\t0.3\n"), "2: Mach:@2\n");
}

#[test]
fn no_hints_on_comment_blank_or_other_lines() {
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        if p.extension().and_then(|x| x.to_str()) != Some("avl") {
            continue;
        }
        let t = read(&p);
        let raw = lsp_lines(&t);
        for h in avl_inlay_hints(&t, everything()) {
            let line = raw[h.position.line as usize].trim_start();
            assert!(
                !line.is_empty() && !line.starts_with('#') && !line.starts_with('!'),
                "{p:?} line {}",
                h.position.line + 1
            );
            // The hint sits right before a number.
            let rest: String = raw[h.position.line as usize]
                .chars()
                .skip(h.position.character as usize)
                .take_while(|c| !c.is_whitespace() && *c != ',')
                .collect();
            assert!(
                rest.replace(['d', 'D'], "e").parse::<f64>().is_ok()
                    || label(&h) == "name:"
                    || label(&h) == "DName:",
                "{p:?} line {}: {rest:?}",
                h.position.line + 1
            );
        }
    }
}

/// Numbers at the start of a line, counted without the crate's helpers.
fn leading_numbers(text: &str, named: bool) -> usize {
    text.split([' ', '\t', ','])
        .filter(|w| !w.is_empty())
        .enumerate()
        .take_while(|(i, w)| {
            (named && *i == 0) || w.replace(['d', 'D'], "e").parse::<f64>().is_ok()
        })
        .count()
}

#[test]
fn one_hint_per_number_on_every_data_line_of_every_sample() {
    let mut lines = 0;
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        if p.extension().and_then(|x| x.to_str()) != Some("avl") {
            continue;
        }
        let t = read(&p);
        let hints = avl_inlay_hints(&t, everything());
        for r in roles(&t) {
            let Role::Data(d) = r.role else { continue };
            let on_line = hints
                .iter()
                .filter(|h| h.position.line as usize + 1 == r.line.number)
                .count();
            if d == Data::AirfoilPoint {
                assert_eq!(on_line, 0, "{p:?} line {}", r.line.number);
                continue;
            }
            let named = matches!(d, Data::Control | Data::Design);
            // Numbers only: the name of a CONTROL or DESIGN line gets no hint.
            let want =
                leading_numbers(r.line.text, named).min(d.columns().len()) - usize::from(named);
            assert_eq!(on_line, want, "{p:?} line {}", r.line.number);
            lines += 1;
        }
    }
    assert!(lines > 1000, "{lines}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(500))]

    /// The hints in a range are exactly the full list's hints inside it.
    #[test]
    fn range_filter_matches(a in 0u32..120, b in 0u32..120, ca in 0u32..30, cb in 0u32..30) {
        let t = read(&runs_dir().join("vanilla.avl"));
        let (s, e) = if (a, ca) <= (b, cb) { ((a, ca), (b, cb)) } else { ((b, cb), (a, ca)) };
        let range = Range::new(Position::new(s.0, s.1), Position::new(e.0, e.1));
        let want: Vec<_> = avl_inlay_hints(&t, everything())
            .into_iter()
            .filter(|h| h.position >= range.start && h.position < range.end)
            .collect();
        let key = |hs: Vec<InlayHint>| -> Vec<String> {
            hs.iter().map(|h| format!("{:?} {}", h.position, label(h))).collect()
        };
        prop_assert_eq!(key(avl_inlay_hints(&t, range)), key(want));
    }
}

/// T2401: vanilla.avl's two `sd7037.dat` lines get "SD7037, 160 points"
/// at their ends, with the hover's words as tooltip; none without a path
/// or when the file is missing; the column hints stay as they were.
#[test]
fn afile_names_show_their_shape() {
    let runs = volar_testdata::runs_dir();
    let avl = runs.join("vanilla.avl");
    let text = String::from_utf8_lossy(&std::fs::read(&avl).unwrap()).into_owned();
    let all = lsp_types::Range::new(
        lsp_types::Position::new(0, 0),
        lsp_types::Position::new(10000, 0),
    );
    let json = |v: Vec<lsp_types::InlayHint>| -> Vec<serde_json::Value> {
        v.iter().map(|h| serde_json::to_value(h).unwrap()).collect()
    };
    let base = json(volar_lsp::hints::avl_inlay_hints(&text, all));
    let with = json(volar_lsp::hints::avl_inlay_hints_at(&text, Some(&avl), all));
    let extra: Vec<&serde_json::Value> = with.iter().filter(|h| !base.contains(h)).collect();
    let tip = "`sd7037.dat`: SD7037, 160 points.";
    let want: Vec<serde_json::Value> = [28, 45]
        .iter()
        .map(|&line| {
            serde_json::json!({
                "position": {"line": line, "character": 10},
                "label": "SD7037, 160 points",
                "tooltip": tip,
                "paddingLeft": true,
            })
        })
        .collect();
    assert_eq!(extra, want.iter().collect::<Vec<_>>());
    assert_eq!(with.len(), base.len() + 2);
    assert_eq!(
        json(volar_lsp::hints::avl_inlay_hints_at(&text, None, all)),
        base
    );
    let lone = std::env::temp_dir()
        .join(format!(
            "volar-no-such-folder-t2401-{}",
            volar_testdata::test_id()
        ))
        .join("vanilla.avl");
    assert_eq!(
        json(volar_lsp::hints::avl_inlay_hints_at(
            &text,
            Some(&lone),
            all
        )),
        base
    );
    // Only inside the asked range.
    let early = lsp_types::Range::new(
        lsp_types::Position::new(0, 0),
        lsp_types::Position::new(30, 0),
    );
    let got = volar_lsp::hints::avl_inlay_hints_at(&text, Some(&avl), early);
    assert_eq!(
        got.len(),
        volar_lsp::hints::avl_inlay_hints(&text, early).len() + 1
    );
}
