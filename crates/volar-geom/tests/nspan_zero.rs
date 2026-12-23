//! T224: `volar check` warns about AVL's empty section intervals. With no
//! surface `Nspanwise`, an interval whose first section has `Nspan` 0 (or
//! none) gets no strips, and the surface has a gap there. The 15
//! `nspan-zero` scenario files were run through the reference AVL (LOAD,
//! OPER, X, FS; log `nspan-zero.txt`): VOLAR's strips must be AVL's (count,
//! and each FS row's Xle, Yle, Zle and Chord as AVL prints them), and the
//! warnings must name exactly the intervals that are apart in the y-z plane
//! but hold none of AVL's strips.

use std::collections::BTreeMap;

use volar_geom::input::{empty_interval_warnings, load_avl_bytes};
use volar_geom::placement::surface_intervals;
use volar_geom::strips::surface_strips;
use volar_testdata::workspace_root;

#[derive(Default)]
struct Log {
    strips: usize,
    /// FS rows: Xle, Yle, Zle, Chord as printed.
    rows: Vec<[String; 4]>,
}

fn log() -> BTreeMap<String, Log> {
    let text =
        std::fs::read_to_string(workspace_root().join("tests/data/avl-quirks/nspan-zero.txt"))
            .unwrap()
            .replace("\r\n", "\n");
    let mut out: BTreeMap<String, Log> = BTreeMap::new();
    for l in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = l.split_whitespace().collect();
        let e = out.entry(f[0].to_string()).or_default();
        match f[1] {
            "strips" => e.strips = f[2].parse().unwrap(),
            "strip" => {
                assert_eq!(f[2].parse::<usize>().unwrap(), e.rows.len() + 1, "{l}");
                e.rows.push([f[3], f[4], f[5], f[6]].map(String::from));
            }
            _ => panic!("{l}"),
        }
    }
    out
}

fn fmt4(v: f64) -> String {
    format!("{v:.4}")
}

#[test]
fn warnings_mark_exactly_avls_empty_intervals() {
    let dir = workspace_root().join("tests/data/avl-quirks/nspan-zero");
    let log = log();
    assert_eq!(log.len(), 15);
    let (mut warned, mut rows_checked) = (0, 0);
    for (name, avl) in &log {
        let path = dir.join(format!("{name}.avl"));
        let file = load_avl_bytes(&std::fs::read(&path).unwrap(), &dir).unwrap();
        // VOLAR's strips: AVL's count, images included, and AVL's FS rows
        // for each surface from the file (an image's rows follow it).
        let mut total = 0;
        let mut row = 0;
        let mut expected_lines = Vec::new();
        for s in &file.surfaces {
            let strips = surface_strips(s).unwrap();
            for st in &strips {
                let want = &avl.rows[row];
                let got = [st.le.x, st.le.y, st.le.z, st.chord].map(fmt4);
                assert_eq!(&got, want, "{name} {} strip {}", s.name, row + 1);
                row += 1;
                rows_checked += 1;
            }
            let n_image = if s.y_duplicate.is_some() {
                strips.len()
            } else {
                0
            };
            row += n_image;
            total += strips.len() + n_image;
            // Expected from AVL's rows alone: an interval apart in y-z
            // with none of this surface's strip rows inside it.
            let mine = &avl.rows[row - n_image - strips.len()..row - n_image];
            for (k, iv) in surface_intervals(s).iter().enumerate() {
                let (a, b) = (iv.left.le, iv.right.le);
                let inside = mine.iter().any(|r| {
                    let (y, z) = (r[1].parse::<f64>().unwrap(), r[2].parse::<f64>().unwrap());
                    let within =
                        |v: f64, p: f64, q: f64| v >= p.min(q) - 1e-4 && v <= p.max(q) + 1e-4;
                    within(y, a.y, b.y)
                        && within(z, a.z, b.z)
                        && (y - a.y).hypot(z - a.z) > 1e-4
                        && (y - b.y).hypot(z - b.z) > 1e-4
                });
                if iv.width > 0.0 && !inside {
                    expected_lines.push(s.sections[k].line);
                }
            }
        }
        assert_eq!(total, avl.strips, "{name}");
        assert_eq!(row, avl.rows.len(), "{name}");
        let ws = empty_interval_warnings(&file);
        let lines: Vec<usize> = ws.iter().map(|w| w.line).collect();
        assert_eq!(lines, expected_lines, "{name}");
        // load_avl_bytes carries them, in line order with the others.
        for w in &ws {
            assert!(file.warnings.contains(w), "{name}");
        }
        warned += ws.len();
    }
    assert_eq!(warned, 13);
    assert_eq!(rows_checked, 50);
}

#[test]
fn warning_text() {
    let dir = workspace_root().join("tests/data/avl-quirks/nspan-zero");
    let read = |n: &str| load_avl_bytes(&std::fs::read(dir.join(n)).unwrap(), &dir).unwrap();
    let ws = empty_interval_warnings(&read("z02_middle.avl"));
    assert_eq!(ws.len(), 1);
    assert_eq!(ws[0].line, 12);
    assert_eq!(
        ws[0].message,
        "surface 'Wing' has no Nspanwise and section 2 has Nspan 0: AVL 3.52 builds no strips \
         between sections 2 and 3, leaving a gap 1 wide in the surface"
    );
    // The gap's width is after SCALE and TRANSLATE.
    let ws = empty_interval_warnings(&read("z12_scaled.avl"));
    assert_eq!(ws.len(), 1);
    assert!(
        ws[0]
            .message
            .ends_with("leaving a gap 2.5 wide in the surface"),
        "{}",
        ws[0].message
    );
    // Nspan 0.998 reads as 0 (AVL's INT(x + 0.001)); 0.999 as 1.
    let ws = empty_interval_warnings(&read("z15_fraction.avl"));
    assert_eq!(ws.len(), 1);
    assert!(ws[0].message.contains("section 1 has Nspan 0"));
}

/// No sample file gets the warning.
#[test]
fn no_sample_has_an_empty_interval() {
    let dir = workspace_root().join("reference/avl-3.52/runs");
    let mut n = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "avl") {
            let file = load_avl_bytes(&std::fs::read(&p).unwrap(), &dir).unwrap();
            assert!(empty_interval_warnings(&file).is_empty(), "{}", p.display());
            n += 1;
        }
    }
    assert_eq!(n, 55);
}
