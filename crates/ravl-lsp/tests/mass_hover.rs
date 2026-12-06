//! T515: hover help and column hints for `.mass` files.

use std::path::{Path, PathBuf};

use lsp_types::{Hover, HoverContents, InlayHintLabel, Position, Range};
use proptest::prelude::*;
use ravl_lsp::layout::lsp_lines;
use ravl_lsp::mass::{MassRole, mass_hover, mass_inlay_hints, mass_role};
use ravl_testdata::{runs_dir, workspace_root};

fn read(path: &Path) -> String {
    ravl_io::text::decode(&std::fs::read(path).unwrap())
        .text
        .into_owned()
}

fn text_of(h: &Hover) -> &str {
    match &h.contents {
        HoverContents::Markup(m) => &m.value,
        other => panic!("not markup: {other:?}"),
    }
}

fn show(text: &str, line: u32, ch: u32) -> String {
    match mass_hover(text, Position::new(line, ch)) {
        None => format!("{line}:{ch} none"),
        Some(h) => {
            let r = h.range.unwrap();
            format!(
                "{line}:{ch} {}-{} | {}",
                r.start.character,
                r.end.character,
                text_of(&h).replace('\n', "\\n")
            )
        }
    }
}

fn everything() -> Range {
    Range::new(Position::new(0, 0), Position::new(u32::MAX, 0))
}

fn label(h: &lsp_types::InlayHint) -> String {
    match &h.label {
        InlayHintLabel::String(s) => s.clone(),
        other => panic!("{other:?}"),
    }
}

fn mass_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            out.extend(mass_files(&p));
        } else if p.extension().and_then(|x| x.to_str()) == Some("mass") {
            out.push(p);
        }
    }
    out.sort();
    out
}

#[test]
fn exact_hover_text_on_b737() {
    let t = read(&runs_dir().join("b737.mass"));
    let got: Vec<String> = [
        (10, 2),
        (11, 8),
        (17, 0),
        (18, 1),
        (28, 5),
        (30, 2),
        (31, 3),
        (32, 33),
        (32, 60),
        (43, 10),
    ]
    .iter()
    .map(|&(l, c)| show(&t, l, c))
    .collect();
    assert_eq!(
        got,
        [
            "10:2 0-7 | **Lunit** - the length unit: its size and name (`Lunit = 0.0254 m` for inches). Scales the table and all lengths and areas of the .avl file; 1 Lunit if absent.",
            "11:8 none",
            "17:0 0-5 | **g** - gravitational acceleration, the default for trim, in the units above; 1.0 if absent. (AVL takes any line with a lowercase g before the = as this one.)",
            "18:1 0-5 | **rho** - air density, the default for trim, in the units above; 1.0 if absent.",
            "28:5 none",
            "30:2 2-6 | **mass** multiplier - applied to the mass column of every row after this line (until the next * line)",
            "31:3 2-8 | **mass** (Munit) - the item's mass\\n\\nmass table, column 1",
            "32:33 30-36 | **Ixx** (Munit Lunit^2) - moment of inertia int (y^2 + z^2) dm about the item's own CG [optional, default 0]\\n\\nmass table, column 5",
            "32:60 none",
            "43:10 10-14 | **x** adder (Lunit) - added to the x column of every row after this line (until the next + line)",
        ]
    );
}

#[test]
fn roles_follow_masget() {
    assert_eq!(mass_role("# c"), MassRole::Comment);
    assert_eq!(mass_role("! c"), MassRole::Comment);
    assert_eq!(mass_role(" # c"), MassRole::Row);
    assert_eq!(mass_role("* 1 1"), MassRole::Multipliers);
    assert_eq!(mass_role("+ 0 1"), MassRole::Adders);
    assert_eq!(mass_role("Lunit = 1 m"), MassRole::Parameter("Lunit"));
    // First match in AVL's order wins; g matches any lowercase g.
    assert_eq!(mass_role("Munit Lunit = 1"), MassRole::Parameter("Lunit"));
    assert_eq!(mass_role("weight = 3"), MassRole::Parameter("g"));
    assert_eq!(mass_role("rho = 1.2"), MassRole::Parameter("rho"));
    assert_eq!(mass_role("= 3"), MassRole::Row);
    assert_eq!(mass_role("mass = 3"), MassRole::Row);
    assert_eq!(mass_role(""), MassRole::Row);
}

#[test]
fn exact_hints_on_a_small_file() {
    let t = "Lunit = 1 m\n# mass x\n*  2 1\n 1.0 2.0, 3.0 4 5 6 7 8 9 10 11 ! big\n 1 x 3\n\n+ 0\n";
    let got: Vec<String> = mass_inlay_hints(t, everything())
        .iter()
        .map(|h| format!("{}:{} {}", h.position.line, h.position.character, label(h)))
        .collect();
    assert_eq!(
        got,
        [
            "2:3 mass:",
            "2:5 x:",
            "3:1 mass:",
            "3:5 x:",
            "3:10 y:",
            "3:14 z:",
            "3:16 Ixx:",
            "3:18 Iyy:",
            "3:20 Izz:",
            "3:22 Ixy:",
            "3:24 Ixz:",
            "3:26 Iyz:",
            "4:1 mass:",
            "6:2 mass:",
        ]
    );
}

#[test]
fn hints_stop_at_avls_column_limits_and_count_utf16() {
    let long = format!("{}1 2", " ".repeat(126));
    let hints = mass_inlay_hints(&long, everything());
    assert_eq!(hints.len(), 1, "only the number inside column 128");
    assert_eq!(hints[0].position.character, 126);
    let star = format!("*{}1 2", " ".repeat(77));
    assert_eq!(mass_inlay_hints(&star, everything()).len(), 1);
    // The row label after "!" can hold any character; numbers before it
    // are where they are.
    let t = "1 2 ! 😀\n😀\n";
    assert_eq!(mass_inlay_hints(t, everything()).len(), 2);
    assert_eq!(
        show("Lunit😀 = 1 m\n", 0, 6),
        "0:6 0-9 | **Lunit** - the length unit: its size and name (`Lunit = 0.0254 m` for inches). Scales the table and all lengths and areas of the .avl file; 1 Lunit if absent."
    );
}

/// Numbers at the start of a row, counted without the crate's helpers.
fn leading_numbers(line: &str, skip: usize) -> usize {
    let body: String = line.chars().skip(skip).take_while(|&c| c != '!').collect();
    body.split([' ', '\t', ','])
        .filter(|w| !w.is_empty())
        .take_while(|w| w.replace(['d', 'D'], "e").parse::<f64>().is_ok())
        .count()
        .min(10)
}

#[test]
fn one_hint_per_number_on_every_table_row_of_every_sample() {
    let mut files = mass_files(&runs_dir());
    files.extend(mass_files(&workspace_root().join("tests/data/avl-quirks")));
    let mut rows = 0;
    for p in &files {
        let t = read(p);
        let hints = mass_inlay_hints(&t, everything());
        let items = ravl_io::mass::parse_mass(&t).items;
        for (n, line) in lsp_lines(&t).iter().enumerate() {
            let on = hints
                .iter()
                .filter(|h| h.position.line as usize == n)
                .count();
            match mass_role(line) {
                MassRole::Row => {
                    let want = leading_numbers(line, 0);
                    if line.chars().count() <= 128 {
                        assert_eq!(on, want, "{p:?} line {}", n + 1);
                    }
                    if items.iter().any(|it| it.line == n + 1) {
                        rows += 1;
                    }
                }
                MassRole::Multipliers | MassRole::Adders => {
                    assert_eq!(on, leading_numbers(line, 1), "{p:?} line {}", n + 1);
                }
                _ => assert_eq!(on, 0, "{p:?} line {}", n + 1),
            }
        }
    }
    assert!(rows > 100, "{rows}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    /// A hover's range holds the position, and a hint sits on a hovered number.
    #[test]
    fn hover_ranges_hold_the_position(line in 0u32..60, ch in 0u32..80) {
        let t = read(&runs_dir().join("b737.mass"));
        if let Some(h) = mass_hover(&t, Position::new(line, ch)) {
            let r = h.range.unwrap();
            prop_assert_eq!(r.start.line, line);
            prop_assert!(r.start.character <= ch && ch < r.end.character);
        }
        for h in mass_inlay_hints(&t, everything()).iter().filter(|h| h.position.line == line) {
            prop_assert!(mass_hover(&t, h.position).is_some());
        }
    }
}
