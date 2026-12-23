//! T255: AVL's per-section limit of 20 `CONTROL` and 20 `DESIGN` lines
//! (`ICONX` in `ainput.f`). Every `iconx` scenario file was loaded by the
//! reference AVL (log `iconx.txt`). INPUT writes lines past the 20th of a
//! section into slot 20, and MAKESURF reads `ICONTD(21, ISEC)` and on,
//! which is the next section place's slot 1 and on: that section's own
//! lines, or what an earlier surface of the file left there.
//!
//! VOLAR's counts and refusals equal AVL's on every file, each section with
//! more than 20 lines of a kind gets one warning, and `control_slots` and
//! `design_slots` give AVL's slot contents. The data MAKESURF builds from
//! them is compared with AVL's own in `control_port` (probe `control_input`)
//! and `normals_port` (probe `encalc_input`, `AINC_G`).

use proptest::prelude::*;
use volar_geom::input::{
    ICONX, control_numbers, control_slots, design_numbers, design_slots, iconx_warnings,
    load_avl_bytes,
};
use volar_io::avl::parse_avl_in;
use volar_testdata::workspace_root;

fn dir() -> std::path::PathBuf {
    workspace_root().join("tests/data/avl-quirks/iconx")
}

fn names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "avl"))
        .map(|p| p.file_stem().unwrap().to_str().unwrap().to_string())
        .collect();
    names.sort();
    names
}

/// Per section of the file, in file order: (line of the section's data,
/// CONTROL lines, DESIGN lines), counted from the raw text.
fn raw_counts(text: &str) -> Vec<(usize, usize, usize)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<(usize, usize, usize)> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        match l.trim() {
            "SECTION" => out.push((i + 2, 0, 0)),
            "SURFACE" | "BODY" => out.push((0, 0, 0)),
            "CONTROL" => out.last_mut().unwrap().1 += 1,
            "DESIGN" => out.last_mut().unwrap().2 += 1,
            _ => {}
        }
    }
    out.retain(|s| s.0 > 0);
    out
}

#[test]
fn counts_stops_and_warnings_like_avl() {
    let root = workspace_root().join("tests/data/avl-quirks");
    let log = std::fs::read_to_string(root.join("iconx.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let names = names();
    assert_eq!(names.len(), 16);
    let (mut stops, mut loaded, mut warned, mut quiet) = (0, 0, 0, 0);
    for name in &names {
        let field = |key: &str| {
            log.lines()
                .find_map(|l| l.strip_prefix(&format!("{name} {key} ")))
        };
        let bytes = std::fs::read(dir().join(format!("{name}.avl"))).unwrap();
        let got = load_avl_bytes(&bytes, &dir());
        if let Some(msg) = field("say") {
            let e = got.expect_err(name);
            assert!(
                e.message.ends_with(&format!("\"{msg}\" and stops")),
                "{name}: {}",
                e.message
            );
            stops += 1;
            continue;
        }
        let file = got.unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let count = |k: &str| field(k).unwrap().parse::<usize>().unwrap();
        assert_eq!(file.control_names().len(), count("controls"), "{name}");
        assert_eq!(file.design_names().len(), count("designs"), "{name}");
        loaded += 1;
        // One warning per section and kind over 20 lines, at the section.
        let text = String::from_utf8(bytes).unwrap();
        let mut want: Vec<(usize, String)> = Vec::new();
        for (line, nc, nd) in raw_counts(&text) {
            for (n, what) in [(nc, "CONTROL"), (nd, "DESIGN")] {
                if n > 20 {
                    want.push((line, format!("{n} {what} lines, over AVL's 20 per section")));
                }
            }
        }
        let have: Vec<(usize, &str)> = file
            .warnings
            .iter()
            .filter(|w| w.message.contains("(ICONX)"))
            .map(|w| (w.line, w.message.as_str()))
            .collect();
        assert_eq!(have.len(), want.len(), "{name}: {have:?}");
        for ((l, m), (wl, wm)) in have.iter().zip(&want) {
            assert_eq!(l, wl, "{name}");
            assert!(m.contains(wm.as_str()), "{name}: {m}");
        }
        if want.is_empty() {
            quiet += 1;
            assert!(file.warnings.is_empty(), "{name}: {:?}", file.warnings);
        } else {
            warned += 1;
        }
    }
    assert_eq!((stops, loaded, warned, quiet), (2, 14, 12, 2));
}

#[test]
fn warning_text() {
    let read = |n: &str| {
        let src = std::fs::read_to_string(dir().join(n)).unwrap();
        parse_avl_in(&src.replace("\r\n", "\n"), &dir()).unwrap()
    };
    let w = iconx_warnings(&read("c09_stale_slots.avl"));
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].line, 33);
    assert_eq!(
        w[0].message,
        "surface 'Wing', section 1: 22 CONTROL lines, over AVL's 20 per section (ICONX); \
         AVL 3.52 keeps only the last of lines 20 to 22 (in slot 20) and reads the data of \
         its lines past 20 from the next section's slots, as VOLAR does"
    );
    let w = iconx_warnings(&read("d05_alias_weight.avl"));
    assert_eq!(w.len(), 1);
    assert!(
        w[0].message
            .starts_with("surface 'Wing', section 1: 21 DESIGN lines")
    );
    assert!(iconx_warnings(&read("c01_controls_20.avl")).is_empty());
    assert!(iconx_warnings(&read("d01_designs_20.avl")).is_empty());
}

#[test]
fn slots_hold_what_avl_reads() {
    let read = |n: &str| {
        let src = std::fs::read_to_string(dir().join(n)).unwrap();
        parse_avl_in(&src.replace("\r\n", "\n"), &dir()).unwrap()
    };
    // c06: section 1 has c01..c21, section 2 one line c01. Slot 20 holds
    // the last line (c21); MAKESURF's 21st entry is section 2's c01.
    let f = read("c06_21_then_one.avl");
    let sl = &control_slots(&f)[0];
    assert_eq!(sl[0].len(), 21);
    let num = |k: usize| sl[0][k].as_ref().unwrap().number;
    assert_eq!((num(0), num(18), num(19), num(20)), (0, 18, 20, 0));
    assert_eq!(sl[0][19].as_ref().unwrap().line.name, "c21");
    assert_eq!(
        sl[0][20].as_ref().unwrap().line,
        f.surfaces[0].sections[1].controls[0]
    );
    assert_eq!(sl[1].len(), 1);
    // c05: nothing written after section 1, so its 21st entry is empty.
    let f = read("c05_21_then_none.avl");
    let sl = &control_slots(&f)[0];
    assert_eq!(sl[0].len(), 21);
    assert!(sl[0][20].is_none());
    assert!(sl[1].is_empty());
    // c09: the Wing's section 1 has 22 lines of c01; its 21st entry is the
    // Wing's own section-2 line (c02), its 22nd what the Fin left in
    // section place 2, slot 2 (also c02, with the Fin's data).
    let f = read("c09_stale_slots.avl");
    let sl = &control_slots(&f)[1];
    assert_eq!(sl[0].len(), 22);
    let e21 = sl[0][20].as_ref().unwrap();
    let e22 = sl[0][21].as_ref().unwrap();
    assert_eq!((e21.number, e22.number), (1, 1));
    assert_eq!(e21.line, f.surfaces[1].sections[1].controls[0]);
    assert_eq!(e22.line, f.surfaces[0].sections[1].controls[1]);
    assert_eq!(e22.line.gain, 2.5);
    // d05: the 21st entry is section 2's weight 3, not the 21st line's 21.
    let f = read("d05_alias_weight.avl");
    let sl = &design_slots(&f)[0];
    assert_eq!(sl[0][19].as_ref().unwrap().line.weight, 21.0);
    assert_eq!(sl[0][20].as_ref().unwrap().line.weight, 3.0);
    // d06: the 22nd entry is the Fin's section-2 g2 line (weight -4).
    let f = read("d06_stale_slots.avl");
    let sl = &design_slots(&f)[1];
    let e = sl[0][21].as_ref().unwrap();
    assert_eq!((e.number, e.line.weight), (1, -4.0));
}

fn file_with(lines_per_section: &[usize], names: &[u8]) -> String {
    let mut s = String::from("T\n0.0\n0 0 0.0\n4.0 1.0 4.0\n0.25 0 0\nSURFACE\nW\n4 1.0 4 1.0\n");
    let mut k = 0;
    for (i, &n) in lines_per_section.iter().enumerate() {
        s += &format!("SECTION\n0 {i} 0 1 0\n");
        for _ in 0..n {
            let name = names[k % names.len()];
            s += &format!("CONTROL\nc{name} {}.5 0.7 0 0 0 1\n", k + 1);
            s += &format!("DESIGN\ng{name} {}.25\n", k + 1);
            k += 1;
        }
    }
    s
}

proptest! {
    /// Up to 20 lines per section, the slots are the section's own lines
    /// with their numbers, and there is no warning.
    #[test]
    fn up_to_twenty_lines_slots_are_the_lines(
        counts in prop::collection::vec(0usize..=ICONX, 2..5),
        names in prop::collection::vec(0u8..12, 1..8),
    ) {
        let f = parse_avl_in(&file_with(&counts, &names), std::path::Path::new(".")).unwrap();
        let cs = control_slots(&f);
        let cn = control_numbers(&f);
        let ds = design_slots(&f);
        let dn = design_numbers(&f);
        for (isec, sec) in f.surfaces[0].sections.iter().enumerate() {
            prop_assert_eq!(cs[0][isec].len(), sec.controls.len());
            for (j, c) in sec.controls.iter().enumerate() {
                let e = cs[0][isec][j].as_ref().unwrap();
                prop_assert_eq!(&e.line, c);
                prop_assert_eq!(e.number, cn[0][isec][j]);
            }
            for (j, d) in sec.designs.iter().enumerate() {
                let e = ds[0][isec][j].as_ref().unwrap();
                prop_assert_eq!(&e.line, d);
                prop_assert_eq!(e.number, dn[0][isec][j]);
            }
        }
        prop_assert!(iconx_warnings(&f).is_empty());
    }

    /// Over 20 lines in a section: slot 20 holds the section's last line,
    /// entries 1-19 its first lines, and entry 20 + k is the next section's
    /// entry k (or empty past what was written).
    #[test]
    fn over_twenty_lines_alias_the_next_section(
        first in 21usize..30,
        second in 0usize..=ICONX,
        names in prop::collection::vec(0u8..12, 1..8),
    ) {
        let f = parse_avl_in(&file_with(&[first, second], &names), std::path::Path::new(".")).unwrap();
        let cs = &control_slots(&f)[0];
        let secs = &f.surfaces[0].sections;
        prop_assert_eq!(cs[0].len(), first);
        for (e, c) in cs[0].iter().zip(&secs[0].controls).take(19) {
            prop_assert_eq!(&e.as_ref().unwrap().line, c);
        }
        prop_assert_eq!(&cs[0][19].as_ref().unwrap().line, &secs[0].controls[first - 1]);
        for (k, e) in cs[0].iter().enumerate().skip(20) {
            match secs[1].controls.get(k - 20) {
                Some(c) => prop_assert_eq!(&e.as_ref().unwrap().line, c),
                None => prop_assert!(e.is_none()),
            }
        }
        let w = iconx_warnings(&f);
        prop_assert_eq!(w.len(), 2);
        prop_assert_eq!(w[0].line, secs[0].line);
    }
}
