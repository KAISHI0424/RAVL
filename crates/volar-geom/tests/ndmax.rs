//! T249: AVL's control and design variable limits (`NDMAX` 30, `NGMAX` 20).
//! Every `ndmax` scenario file was loaded by the reference AVL (log
//! `ndmax.txt`). INPUT declares names in file order into slots capped at the
//! limit (a new name past it overwrites the last slot, so the name that slot
//! held counts again when repeated); MAKESURF stops on the first surface it
//! builds once either count is over its limit, controls first. Names of 16
//! characters never match (each is a new control); a design name matches a
//! known name's first characters.
//!
//! VOLAR refuses exactly where AVL stops, with its count and text, and loads
//! the rest with AVL's control and design counts.

use proptest::prelude::*;
use volar_geom::input::{
    NDMAX, NGMAX, load_avl_bytes, too_many_controls_message, too_many_designs_message,
};
use volar_testdata::workspace_root;

#[test]
fn variable_limits_like_avl() {
    let root = workspace_root().join("tests/data/avl-quirks");
    let dir = root.join("ndmax");
    let log = std::fs::read_to_string(root.join("ndmax.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "avl"))
        .map(|p| p.file_stem().unwrap().to_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names.len(), 13);
    let (mut control_stops, mut design_stops, mut loaded) = (0, 0, 0);
    for name in &names {
        let field = |key: &str| {
            log.lines()
                .find_map(|l| l.strip_prefix(&format!("{name} {key} ")))
        };
        let got = load_avl_bytes(
            &std::fs::read(dir.join(format!("{name}.avl"))).unwrap(),
            &dir,
        );
        if let Some(msg) = field("say") {
            let e = got.expect_err(name);
            assert!(
                e.message.ends_with(&format!("\"{msg}\" and stops")),
                "{name}: {}",
                e.message
            );
            let n: usize = msg.rsplit(' ').next().unwrap().parse().unwrap();
            if msg.contains("control") {
                assert_eq!(msg, too_many_controls_message(n));
                assert!(n > NDMAX);
                control_stops += 1;
            } else {
                assert_eq!(msg, too_many_designs_message(n));
                assert!(n > NGMAX);
                design_stops += 1;
            }
            continue;
        }
        let file = got.unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let count = |k: &str| field(k).unwrap().parse::<usize>().unwrap();
        assert_eq!(file.control_names().len(), count("controls"), "{name}");
        assert_eq!(file.design_names().len(), count("designs"), "{name}");
        loaded += 1;
    }
    assert_eq!((control_stops, design_stops, loaded), (8, 1, 4));
}

#[test]
fn texts_and_lines() {
    let dir = workspace_root().join("tests/data/avl-quirks/ndmax");
    let read = |n: &str| load_avl_bytes(&std::fs::read(dir.join(n)).unwrap(), &dir);
    assert_eq!(
        too_many_controls_message(31),
        "*** Too many control variables.  Increase NDMAX to          31"
    );
    assert_eq!(
        too_many_designs_message(21),
        "*** Too many design variables.  Increase NGMAX to          21"
    );
    // Stops on surface S3's Nchordwise line, not on the CONTROL line.
    let e = read("v10_over_in_third.avl").unwrap_err();
    assert_eq!((e.line, e.column), (82, 1));
    assert_eq!(
        e.message,
        format!(
            "surface 'S3': the file has declared 31 control variables by here, over AVL's limit \
             of 30; AVL 3.52 prints \"{}\" and stops",
            too_many_controls_message(31)
        )
    );
    let e = read("v08_designs_21.avl").unwrap_err();
    assert_eq!(e.line, 35);
    assert!(
        e.message
            .starts_with("surface 'S2': the file has declared 21 design variables")
    );
}

/// No sample comes near the limits.
#[test]
fn samples_load() {
    let dir = workspace_root().join("reference/avl-3.52/runs");
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "avl") {
            let f = load_avl_bytes(&std::fs::read(&p).unwrap(), &dir).unwrap();
            assert!(f.control_names().len() <= NDMAX && f.design_names().len() <= NGMAX);
        }
    }
}

/// AVL's lookup with its fixed arrays, written out separately: `DNAME(NDMAX)`
/// slots, `DO N = 1, NCONTROL` (a slot past the array never matches), a new
/// name into slot `MIN(NCONTROL, NDMAX)`. Returns NCONTROL after each name.
fn avl_controls(names: &[String]) -> Vec<usize> {
    let mut dname: [Option<&str>; NDMAX] = [None; NDMAX];
    let mut ncontrol = 0;
    let mut out = Vec::new();
    for name in names {
        let mut found = false;
        for n in 1..=ncontrol {
            if n <= NDMAX
                && let Some(k) = dname[n - 1]
                && k.len() < 16
                && k == name
            {
                found = true;
                break;
            }
        }
        if !found {
            ncontrol += 1;
            dname[ncontrol.min(NDMAX) - 1] = Some(name);
        }
        out.push(ncontrol);
    }
    out
}

fn control_file(per_surface: &[Vec<String>]) -> String {
    let mut t = String::from("P\n0.0\n0 0 0.0\n10.0 1.0 10.0\n0.25 0.0 0.0\n");
    for (i, names) in per_surface.iter().enumerate() {
        t += &format!("SURFACE\nS{i}\n2 1.0 4 1.0\nSECTION\n{} 0 0 1 0\n", 3 * i);
        for n in names {
            t += &format!("CONTROL\n{n} 1.0 0.7 0 0 0 1.0\n");
        }
        t += &format!("SECTION\n{} 1 0 1 0\n", 3 * i);
    }
    t
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]
    /// VOLAR refuses exactly when AVL's count after some surface is over 30,
    /// at the first such surface with AVL's count, and otherwise loads with
    /// that many control variables. Names come from a small pool (repeats,
    /// 15- and 16-character names) so overflows and repeats are common.
    #[test]
    fn controls_follow_avls_arrays(
        picks in prop::collection::vec(prop::collection::vec(0usize..48, 0..14), 1..5)
    ) {
        let pool: Vec<String> = (0..48)
            .map(|i| match i {
                0..=39 => format!("c{i}"),
                40..=43 => "L".repeat(14) + &i.to_string()[1..],
                _ => "F".repeat(16),
            })
            .collect();
        let per_surface: Vec<Vec<String>> = picks
            .iter()
            .map(|s| s.iter().map(|&i| pool[i].clone()).collect())
            .collect();
        let all: Vec<String> = per_surface.iter().flatten().cloned().collect();
        let counts = avl_controls(&all);
        // AVL's count when it builds each surface.
        let mut at = 0;
        let mut stop = None;
        for (i, s) in per_surface.iter().enumerate() {
            at += s.len();
            let n = if at == 0 { 0 } else { counts[at - 1] };
            if n > NDMAX {
                stop = Some((i, n));
                break;
            }
        }
        let got = load_avl_bytes(control_file(&per_surface).as_bytes(), &workspace_root());
        match stop {
            Some((i, n)) => {
                let e = got.expect_err("AVL stops");
                let head = format!("surface 'S{i}': the file has declared {n} control");
                prop_assert!(e.message.starts_with(&head), "{}", e.message);
            }
            None => {
                let f = got.unwrap();
                prop_assert_eq!(f.control_names().len(), counts.last().copied().unwrap_or(0));
            }
        }
    }
}
