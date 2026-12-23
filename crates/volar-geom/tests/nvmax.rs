//! T242: AVL's 5000-vortex arrays (`NVMAX`). Every `nvmax` scenario file was
//! loaded by the reference AVL (log `nvmax.txt`): where AVL stops in SDUPL
//! ("Vortex array overflow", or "Strip array overflow" when that check comes
//! first), VOLAR refuses the file quoting the same message; where AVL loads
//! it, VOLAR's strip and vortex counts (images included) are AVL's, and VOLAR
//! warns exactly when a count is over its limit (AVL's MAKESURF then writes
//! past its arrays without a check).

use proptest::prelude::*;
use volar_geom::input::{
    NSMAX, NVMAX, load_avl_bytes, sdupl_strip_overflow_message, sdupl_vortex_overflow_message,
};
use volar_geom::strips::surface_strips;
use volar_testdata::workspace_root;

const OVER_V: &str = "-vortex arrays: AVL 3.52 builds them past its arrays without a check";
const OVER_S: &str = "-strip arrays: AVL 3.52 builds them past its arrays without a check";

fn counts(file: &volar_io::avl::AvlFile) -> (usize, usize) {
    file.surfaces.iter().fold((0, 0), |(ns, nv), s| {
        let n = surface_strips(s).unwrap().len();
        let k = if s.y_duplicate.is_some() { 2 } else { 1 };
        let nvc = s.n_chord.clamp(0, 50) as usize;
        (ns + k * n, nv + k * n * nvc)
    })
}

#[test]
fn vortex_limit_like_avl() {
    let root = workspace_root().join("tests/data/avl-quirks");
    let dir = root.join("nvmax");
    let log = std::fs::read_to_string(root.join("nvmax.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "avl"))
        .map(|p| p.file_stem().unwrap().to_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names.len(), 17);
    let (mut vstops, mut sstops, mut vwarned, mut swarned, mut fine) = (0, 0, 0, 0, 0);
    for name in &names {
        let field = |key: &str| {
            log.lines()
                .find_map(|l| l.strip_prefix(&format!("{name} {key} ")))
                .map(str::to_string)
        };
        let said: Vec<&str> = log
            .lines()
            .filter_map(|l| l.strip_prefix(&format!("{name} say SDUPL")))
            .collect();
        let got = load_avl_bytes(
            &std::fs::read(dir.join(format!("{name}.avl"))).unwrap(),
            &dir,
        );
        if !said.is_empty() {
            assert_eq!(said.len(), 1, "{name}");
            assert_eq!(field("strips"), None, "{name}");
            let msg = format!("SDUPL{}", said[0]);
            if msg == sdupl_vortex_overflow_message() {
                vstops += 1;
            } else {
                assert_eq!(msg, sdupl_strip_overflow_message(), "{name}");
                sstops += 1;
            }
            let e = got.expect_err(name);
            assert!(
                e.message.ends_with(&format!("\"{msg}\" and stops")),
                "{name}: {}",
                e.message
            );
            continue;
        }
        let file = got.unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let (ns, nv) = counts(&file);
        assert_eq!(Some(ns.to_string()), field("strips"), "{name}");
        // AVL prints the vortex count as I4: **** past 9999.
        let shown = if nv > 9999 {
            "****".to_string()
        } else {
            nv.to_string()
        };
        assert_eq!(Some(shown), field("vortices"), "{name}");
        let n_warn = |t: &str| {
            file.warnings
                .iter()
                .filter(|w| w.message.contains(t))
                .count()
        };
        assert_eq!(n_warn(OVER_V), usize::from(nv > NVMAX), "{name}");
        assert_eq!(n_warn(OVER_S), usize::from(ns > NSMAX), "{name}");
        vwarned += usize::from(nv > NVMAX);
        swarned += usize::from(ns > NSMAX);
        fine += usize::from(nv <= NVMAX && ns <= NSMAX);
    }
    assert_eq!((vstops, sstops, vwarned, swarned, fine), (5, 2, 4, 1, 6));
}

#[test]
fn texts_and_lines() {
    let dir = workspace_root().join("tests/data/avl-quirks/nvmax");
    let read = |n: &str| load_avl_bytes(&std::fs::read(dir.join(n)).unwrap(), &dir);
    assert_eq!(
        sdupl_vortex_overflow_message(),
        "SDUPL: Vortex array overflow. Increase NVMAX currently         5000"
    );
    let e = read("b02_ydup_5100.avl").unwrap_err();
    assert_eq!((e.line, e.column), (8, 1));
    assert_eq!(
        e.message,
        "surface 'Wing': its YDUPLICATE image would bring the vortices to 5100, over AVL's limit \
         of 5000; AVL 3.52 prints \"SDUPL: Vortex array overflow. Increase NVMAX currently         \
         5000\" and stops"
    );
    // Nchordwise past KCMAX counts as 50.
    let e = read("b06_kcmax_capped_over.avl").unwrap_err();
    assert!(
        e.message.contains("bring the vortices to 5100,"),
        "{}",
        e.message
    );
    // The same image strip trips both checks: AVL checks strips first.
    let e = read("b09_tie_strips_first.avl").unwrap_err();
    assert_eq!(e.line, 15);
    assert!(
        e.message.contains("bring the strips to 520,")
            && e.message.contains(&sdupl_strip_overflow_message()),
        "{}",
        e.message
    );
    let e = read("b10_vortices_stop_first.avl").unwrap_err();
    assert!(
        e.message.contains("bring the vortices to 5280,"),
        "{}",
        e.message
    );
    let f = read("b11_two_surfaces_5001.avl").unwrap();
    let w: Vec<_> = f
        .warnings
        .iter()
        .filter(|w| w.message.contains(OVER_V))
        .collect();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].line, 15);
    assert_eq!(
        w[0].message,
        "surface 'Tail' brings the vortices to 5001, over AVL's 5000-vortex arrays: AVL 3.52 \
         builds them past its arrays without a check, so its results for this file can't be \
         trusted"
    );
    // Each limit warns once, on the surface that first passes it: the wing
    // alone has 6000 vortices, the tail brings the strips to 501.
    let f = read("b13_both_over.avl").unwrap();
    let w: Vec<_> = f
        .warnings
        .iter()
        .filter(|w| w.message.contains(OVER_V) || w.message.contains(OVER_S))
        .map(|w| (w.line, w.message.as_str()))
        .collect();
    assert_eq!(w.len(), 2);
    assert_eq!((w[0].0, w[1].0), (8, 15));
    assert!(
        w[0].1
            .starts_with("surface 'Wing' brings the vortices to 6000,"),
        "{}",
        w[0].1
    );
    assert!(
        w[1].1
            .starts_with("surface 'Tail' brings the strips to 501,"),
        "{}",
        w[1].1
    );
}

/// No sample comes near the vortex limit.
#[test]
fn samples_are_within_the_limit() {
    let dir = workspace_root().join("reference/avl-3.52/runs");
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "avl") {
            let f = load_avl_bytes(&std::fs::read(&p).unwrap(), &dir).unwrap();
            assert!(
                !f.warnings.iter().any(|w| w.message.contains(OVER_V)),
                "{}",
                p.display()
            );
        }
    }
}

/// AVL's loops, one strip and one vortex at a time (MAKESURF adds a
/// surface's strips without a check; SDUPL checks NSTRIP after each image
/// strip and NVOR after each of its vortices): the stop AVL reaches, if any.
fn avl_loops(surfaces: &[(i32, usize, bool)]) -> Option<&'static str> {
    let (mut nstrip, mut nvor) = (0usize, 0usize);
    for &(nc, ns, ydup) in surfaces {
        let nvc = nc.clamp(0, 50) as usize;
        nstrip += ns;
        nvor += ns * nvc;
        if ydup {
            for _ in 0..ns {
                nstrip += 1;
                if nstrip > NSMAX {
                    return Some("strips");
                }
                for _ in 0..nvc {
                    nvor += 1;
                    if nvor > NVMAX {
                        return Some("vortices");
                    }
                }
            }
        }
    }
    None
}

fn avl_text(surfaces: &[(i32, usize, bool)]) -> String {
    let mut t = String::from("P\n0.0\n0 0 0.0\n10.0 1.0 10.0\n0.25 0.0 0.0\n");
    for (i, &(nc, ns, ydup)) in surfaces.iter().enumerate() {
        t += &format!("SURFACE\nS{i}\n{nc} 1.0 {ns} 1.0\n");
        if ydup {
            t += "YDUPLICATE\n0.0\n";
        }
        let x = 3.0 * i as f64;
        t += &format!("SECTION\n{x} 0.5 0 1 0\nSECTION\n{} 5.5 0 0.5 0\n", x + 0.2);
    }
    t
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]
    /// VOLAR refuses a file exactly when AVL's loops stop, naming the same
    /// array, and otherwise warns exactly when a count passes its limit.
    #[test]
    fn stops_match_avl_loops(
        surfaces in prop::collection::vec((-2i32..=70, 1usize..=260, any::<bool>()), 1..=3)
    ) {
        let dir = workspace_root();
        let got = load_avl_bytes(avl_text(&surfaces).as_bytes(), &dir);
        match avl_loops(&surfaces) {
            Some(what) => {
                let e = got.expect_err("AVL stops");
                let msg = if what == "strips" {
                    sdupl_strip_overflow_message()
                } else {
                    sdupl_vortex_overflow_message()
                };
                prop_assert!(e.message.contains(&format!("bring the {what} to ")), "{}", e.message);
                prop_assert!(e.message.ends_with(&format!("\"{msg}\" and stops")), "{}", e.message);
            }
            None => {
                let f = got.unwrap();
                let (ns, nv) = counts(&f);
                let n_warn = |t: &str| f.warnings.iter().filter(|w| w.message.contains(t)).count();
                prop_assert_eq!(n_warn(OVER_V), usize::from(nv > NVMAX));
                prop_assert_eq!(n_warn(OVER_S), usize::from(ns > NSMAX));
            }
        }
    }
}
