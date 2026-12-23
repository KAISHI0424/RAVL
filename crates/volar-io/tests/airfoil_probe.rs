//! T173: the inline coordinates of an `AIRFOIL` keyword, read by VOLAR's
//! [`airfoil_points`] exactly as AVL reads them, on every block of the probe
//! input (`tools/probes/data/airfoil_blocks.txt`, probe `airfoil`, which runs
//! AVL's own coordinate loop from `ainput.f` on each block): the points, the
//! line read next as a keyword (or the end of the file), AVL's stop on 300
//! points or more, and its runtime errors.

use std::collections::BTreeMap;

use volar_io::avl::{airfoil_points, parse_avl};
use volar_io::coords::AVL_MAX_POINTS;
use volar_io::lexer::significant_lines;
use volar_testdata::workspace_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap()
        .replace("\r\n", "\n")
}

/// What the probe printed for one block.
#[derive(Debug, Default)]
struct AvlBlock {
    /// `R K NB`: the loop ended normally with this many points.
    n_points: Option<usize>,
    points: Vec<[f64; 2]>,
    /// `T K ILINE [text]`: the line AVL reads next as a keyword.
    next: Option<(usize, String)>,
    /// `E K ILINE`: the file ended after `ILINE` lines.
    eof: Option<usize>,
    /// `D K`: the child finished (no `D`: AVL stopped).
    done: bool,
    /// AVL's "Airfoil array overflow" message, with its loop index `I`.
    overflow: Option<usize>,
}

fn probe_blocks(probe: &str) -> BTreeMap<usize, AvlBlock> {
    let mut blocks: BTreeMap<usize, AvlBlock> = BTreeMap::new();
    let mut current = 0;
    let num = |s: &str| s.parse::<usize>().unwrap();
    for row in probe.lines().filter(|r| !r.starts_with('#')) {
        if let Some(i) = row
            .trim()
            .strip_prefix("*** AINPUT: Airfoil array overflow.  Increase IBX to")
        {
            blocks.get_mut(&current).unwrap().overflow = Some(num(i.trim()));
            continue;
        }
        let mut parts = row.splitn(4, ' ');
        let tag = parts.next().unwrap();
        let k = num(parts.next().unwrap());
        if tag == "S" {
            assert!(blocks.insert(k, AvlBlock::default()).is_none());
            current = k;
            continue;
        }
        assert_eq!(k, current, "{row:?}");
        let b = blocks.get_mut(&k).unwrap();
        match tag {
            "R" => b.n_points = Some(num(parts.next().unwrap())),
            "P" => {
                let i = num(parts.next().unwrap());
                assert_eq!(i, b.points.len() + 1);
                let xy: Vec<f64> = parts
                    .next()
                    .unwrap()
                    .split_whitespace()
                    .map(|v| v.parse().unwrap())
                    .collect();
                b.points.push([xy[0], xy[1]]);
            }
            "T" => {
                let iline = num(parts.next().unwrap());
                let text = parts.next().unwrap();
                let text = text.strip_prefix('[').unwrap().strip_suffix(']').unwrap();
                b.next = Some((iline, text.to_string()));
            }
            "E" => b.eof = Some(num(parts.next().unwrap())),
            "D" => b.done = true,
            _ => panic!("unknown probe row {row:?}"),
        }
    }
    blocks
}

/// The blocks of the probe input, as text.
fn input_blocks(input: &str) -> Vec<String> {
    let mut blocks: Vec<String> = Vec::new();
    for line in input.lines() {
        if line == "@@@@ BLOCK" {
            blocks.push(String::new());
        } else {
            let b = blocks.last_mut().unwrap();
            b.push_str(line);
            b.push('\n');
        }
    }
    blocks
}

/// Same value, or both NaN.
fn same(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

/// The value the probe puts in `RINPUT` before each block.
const STALE: f64 = -999.0;

#[test]
fn matches_avl_on_every_probe_block() {
    let input = read("tools/probes/data/airfoil_blocks.txt");
    let blocks = input_blocks(&input);
    let avl = probe_blocks(&read("tests/data/probes/airfoil.txt"));
    assert_eq!(avl.len(), blocks.len());
    assert!(blocks.len() >= 200, "{} blocks", blocks.len());

    let (mut normal, mut stale, mut overflow, mut crash) = (0, 0, 0, 0);
    for (k, text) in blocks.iter().enumerate() {
        let k = k + 1;
        let a = &avl[&k];
        let lines: Vec<_> = significant_lines(text).collect();
        let ours = airfoil_points(&lines);
        let what = format!("block {k}: {text:?}");
        if let Some(i) = a.overflow {
            // AVL stopped: "Airfoil array overflow", I = points + 1.
            let p = ours.unwrap_or_else(|e| panic!("{what}: {e}"));
            assert!(p.len() >= AVL_MAX_POINTS, "{what}");
            assert_eq!(i, p.len() + 1, "{what}");
            assert!(!a.done && a.n_points.is_none(), "{what}");
            overflow += 1;
        } else if !a.done {
            // A Fortran runtime error in AVL's READ.
            let e = ours.expect_err(&what);
            assert!(e.message.contains("runtime error"), "{what}: {e}");
            assert!(a.n_points.is_none(), "{what}");
            crash += 1;
        } else if a.points.iter().flatten().any(|&v| v == STALE) {
            // A null field before any value in the block: AVL keeps a value
            // from an earlier keyword, VOLAR reports it.
            let e = ours.expect_err(&what);
            assert!(e.message.contains("empty field"), "{what}: {e}");
            stale += 1;
        } else {
            let p = ours.unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(a.n_points, Some(a.points.len()), "{what}");
            assert_eq!(p.len(), a.points.len(), "{what}");
            for (r, f) in p.iter().zip(&a.points) {
                assert!(
                    same(r[0], f[0]) && same(r[1], f[1]),
                    "{what}: {r:?} vs {f:?}"
                );
            }
            match (&a.next, a.eof) {
                (Some((iline, t)), None) => {
                    let l = lines[p.len()];
                    assert_eq!((l.number, l.text), (*iline, t.as_str()), "{what}");
                }
                (None, Some(n)) => {
                    assert_eq!(p.len(), lines.len(), "{what}");
                    assert_eq!(n, text.lines().count(), "{what}");
                }
                _ => panic!("{what}: no next line and no end of file"),
            }
            normal += 1;
        }
    }
    // Every outcome is covered.
    assert!(normal >= 150, "{normal} normal blocks");
    assert!(stale >= 2, "{stale} stale blocks");
    assert_eq!(overflow, 2);
    assert!(crash >= 2, "{crash} crashed blocks");
}

#[test]
fn the_parser_uses_the_points_and_reads_the_next_line_as_a_keyword() {
    let head = "Test\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nWing\n4 1.0\nSECTION\n0 0 0 1 0\n";
    let src = format!("{head}AIRFOIL\n1 0\n0.5,,\n0 0 ! c\nSECTION\n0 1 0 1 0\n");
    let f = parse_avl(&src).unwrap();
    let s = &f.surfaces[0];
    assert_eq!(s.sections.len(), 2);
    let spec = s.sections[0].airfoil.as_ref().unwrap();
    assert_eq!(
        spec.shape,
        volar_io::avl::Airfoil::Coordinates(vec![[1.0, 0.0], [0.5, 0.0], [0.0, 0.0]])
    );
    assert!(f.warnings.is_empty(), "{:?}", f.warnings);

    // A null on the first line, and AVL's runtime errors, are errors here.
    let e = parse_avl(&format!("{head}AIRFOIL\n,1\n")).unwrap_err();
    assert!(e.to_string().contains("empty field"), "{e}");
    let e = parse_avl(&format!("{head}AIRFOIL\n1 0\n1 ,\n")).unwrap_err();
    assert!(e.to_string().contains("runtime error"), "{e}");

    // 300 points or more: AVL stops, VOLAR reads them all and warns.
    let pts = |n: usize| (0..n).map(|i| format!("{i} 0\n")).collect::<String>();
    let f = parse_avl(&format!("{head}AIRFOIL\n{}SECTION\n0 1 0 1 0\n", pts(299))).unwrap();
    assert!(f.warnings.is_empty(), "{:?}", f.warnings);
    let f = parse_avl(&format!("{head}AIRFOIL\n{}SECTION\n0 1 0 1 0\n", pts(300))).unwrap();
    assert_eq!(f.warnings.len(), 1);
    assert_eq!(f.warnings[0].line, 11);
    assert_eq!(
        f.warnings[0].message,
        "AIRFOIL has 300 points; AVL 3.52 stops on 300 or more (\"*** AINPUT: Airfoil array \
         overflow.  Increase IBX to         301\"), VOLAR reads them all"
    );
}
