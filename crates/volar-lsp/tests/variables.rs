//! T517: go to definition and find references for CONTROL and DESIGN names.

use lsp_types::{Location, Position, Uri};
use volar_lsp::variables::{Kind, definition, occurrences, references};
use volar_testdata::runs_dir;

fn read(name: &str) -> String {
    volar_io::text::decode(&std::fs::read(runs_dir().join(name)).unwrap())
        .text
        .into_owned()
}

fn uri() -> Uri {
    "file:///runs/x.avl".parse().unwrap()
}

/// `line:start-end` (1-based line) of each location.
fn spots(ls: &[Location]) -> Vec<String> {
    ls.iter()
        .map(|l| {
            assert_eq!(l.uri, uri());
            format!(
                "{}:{}-{}",
                l.range.start.line + 1,
                l.range.start.character,
                l.range.end.character
            )
        })
        .collect()
}

#[test]
fn vanilla_controls() {
    let t = read("vanilla.avl");
    let refs =
        |l: u32, c: u32, decl: bool| spots(&references(&t, &uri(), Position::new(l - 1, c), decl));
    assert_eq!(refs(33, 2, true), ["33:0-4", "50:0-4"]);
    assert_eq!(refs(50, 4, true), ["33:0-4", "50:0-4"]);
    assert_eq!(refs(50, 0, false), ["50:0-4"]);
    assert_eq!(refs(36, 0, true), ["36:0-7", "53:0-7"]);
    assert_eq!(refs(76, 3, true), ["76:0-8", "84:0-8"]);
    assert_eq!(refs(108, 0, true), ["100:0-6", "108:0-6"]);
    let def = |l: u32, c: u32| definition(&t, &uri(), Position::new(l - 1, c)).map(|d| spots(&[d]));
    assert_eq!(def(53, 3), Some(vec!["36:0-7".to_string()]));
    assert_eq!(def(84, 8), Some(vec!["76:0-8".to_string()]));
    // Not on a name: the numbers, a keyword, a comment.
    assert_eq!(def(33, 10), None);
    assert_eq!(def(32, 0), None);
    assert_eq!(def(31, 2), None);
    assert!(refs(33, 10, true).is_empty());
}

#[test]
fn testdes_designs() {
    let t = read("testdes.avl");
    let all = occurrences(&t);
    let names: Vec<String> = all
        .iter()
        .filter(|o| o.kind == Kind::Design)
        .map(|o| format!("{} {} {}", o.range.start.line + 1, o.name, o.variable))
        .collect();
    assert_eq!(
        names,
        [
            "24 Des1 0",
            "30 Des2 1",
            "36 Des3 2",
            "42 Des4 3",
            "48 Des5 4"
        ]
    );
    let def = definition(&t, &uri(), Position::new(41, 1)).unwrap();
    assert_eq!(spots(&[def]), ["42:0-4"]);
    assert_eq!(
        spots(&references(&t, &uri(), Position::new(29, 0), true)),
        ["30:0-4"]
    );
}

#[test]
fn avls_name_rules() {
    let head = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n4 1 4 1\nSECTION\n0 0 0 1 0\n";
    // Controls: equal names share a variable; 16-character names never do.
    let t = format!(
        "{head}CONTROL\nflap 1 0.7 0 0 0 1\nCONTROL\nFlap 1 0.7 0 0 0 1\nCONTROL\nsixteen_chars_xx 1 0.7 0 0 0 1\nSECTION\n0 1 0 1 0\nCONTROL\nflap 1 0.7 0 0 0 1\nCONTROL\nsixteen_chars_xx 1 0.7 0 0 0 1\nCONTROL\nseventeen_chars_x 1 0.7 0 0 0 1\n"
    );
    let got: Vec<String> = occurrences(&t)
        .iter()
        .map(|o| format!("{} {}", o.name, o.variable))
        .collect();
    assert_eq!(
        got,
        [
            "flap 0",
            "Flap 1",
            "sixteen_chars_xx 2",
            "flap 0",
            "sixteen_chars_xx 3",
            "seventeen_chars_ 4"
        ]
    );
    // The written name's range covers all 17 characters.
    let last = occurrences(&t).pop().unwrap();
    assert_eq!(
        (last.range.start.character, last.range.end.character),
        (0, 17)
    );
    // Designs: a name matches an earlier one that starts with it.
    let t = format!("{head}DESIGN\ntwist1 1\nDESIGN\ntwist 1\nDESIGN\ntwist12 1\nDESIGN\ntw 1\n");
    let got: Vec<String> = occurrences(&t)
        .iter()
        .map(|o| format!("{} {}", o.name, o.variable))
        .collect();
    assert_eq!(got, ["twist1 0", "twist 0", "twist12 1", "tw 0"]);
}

/// Grouping matches the loader's control and design numbering on every
/// sample (flattened in surface and section order).
#[test]
fn grouping_matches_the_loader_on_every_sample() {
    let mut checked = 0;
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        if p.extension().and_then(|x| x.to_str()) != Some("avl") {
            continue;
        }
        let bytes = std::fs::read(&p).unwrap();
        let t = volar_io::text::decode(&bytes).text.into_owned();
        let Ok(file) = volar_geom::input::load_avl_bytes(&bytes, &runs_dir()) else {
            continue;
        };
        let flat = |nums: Vec<Vec<Vec<usize>>>| -> Vec<usize> {
            nums.into_iter().flatten().flatten().collect()
        };
        let occ = occurrences(&t);
        let of = |k: Kind| -> Vec<usize> {
            occ.iter()
                .filter(|o| o.kind == k)
                .map(|o| o.variable)
                .collect()
        };
        assert_eq!(
            of(Kind::Control),
            flat(volar_geom::input::control_numbers(&file)),
            "{p:?}"
        );
        assert_eq!(
            of(Kind::Design),
            flat(volar_geom::input::design_numbers(&file)),
            "{p:?}"
        );
        checked += usize::from(!occ.is_empty());
    }
    assert!(checked >= 15, "{checked}");
}
