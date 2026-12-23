//! T194: what AVL 3.52 does with a body's `BFILE X1 X2` range. AVL reads the
//! numbers into `XFMIN`/`XFMAX` (clamped to 0..1) and clears `LRANGE(ISURF)`
//! for a partial range, as for a section's airfoil, but the body block never
//! uses them: GETCAM gets the whole shape. And `ISURF` is 0 while a body is
//! active, so the flag it clears is outside the surfaces (see
//! `Surface::full_range` in `volar-io`); no surface's CPOM is affected.
//!
//! Scenario files `tests/data/avl-quirks/brange/` (a pod behind a wing, with
//! no range, full, partial, front half, a point, reversed, beyond 0..1, one
//! number, text, a comment, and two BFILE lines) were run through the
//! reference AVL at 5 degrees (`brange.txt`): every body row (length, area,
//! volume and the six force coefficients) is the same whatever the range, and
//! CPOM works for all. VOLAR keeps the range as written and ignores it, so its
//! thread-line length equals AVL's for each file.

use std::collections::BTreeMap;

use volar_geom::airfoil::{BODY_STATIONS, body_thread_line};
use volar_io::avl::{BodyShape, parse_avl_in, read_body_shapes};
use volar_testdata::workspace_root;

fn read(path: &std::path::Path) -> String {
    std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

/// A BFILE line as written: its range and its file.
type Bfile = (Option<[f64; 2]>, &'static str);

/// Each scenario's BFILE lines, in order.
const CASES: &[(&str, &[Bfile])] = &[
    ("r01_none", &[(None, "pod.dat")]),
    ("r02_full", &[(Some([0.0, 1.0]), "pod.dat")]),
    ("r03_partial", &[(Some([0.2, 0.8]), "pod.dat")]),
    ("r04_front", &[(Some([0.0, 0.5]), "pod.dat")]),
    ("r05_point", &[(Some([0.5, 0.5]), "pod.dat")]),
    ("r06_reversed", &[(Some([0.8, 0.2]), "pod.dat")]),
    ("r07_clamped", &[(Some([-1.0, 2.0]), "pod.dat")]),
    ("r08_one_number", &[(None, "pod.dat")]),
    ("r09_text", &[(None, "pod.dat")]),
    ("r10_comment", &[(Some([0.2, 0.8]), "pod.dat")]),
    (
        "r11_two_bfiles",
        &[
            (Some([0.2, 0.8]), "pod.dat"),
            (Some([0.1, 0.4]), "pod2.dat"),
        ],
    ),
];

#[test]
fn the_range_changes_nothing_in_avl_or_volar() {
    let dir = workspace_root().join("tests/data/avl-quirks/brange");
    let log = read(&workspace_root().join("tests/data/avl-quirks/brange.txt"));
    let mut rows: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut cpom: BTreeMap<&str, &str> = BTreeMap::new();
    for line in log.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split(' ').collect();
        match f[1] {
            "body" => {
                assert!(rows.insert(f[0], f[2..].to_vec()).is_none(), "{line}");
            }
            "cpom" => {
                cpom.insert(f[0], f[2]);
            }
            _ => panic!("bad line: {line}"),
        }
    }
    assert_eq!(rows.len(), CASES.len());
    let first = rows["r01_none"].clone();
    assert_eq!(first[0], "1");
    assert_eq!(first[10], "Pod");

    for (name, bfiles) in CASES {
        let file = parse_avl_in(&read(&dir.join(format!("{name}.avl"))), &dir)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(file.bodies.len(), 1, "{name}");
        let body = &file.bodies[0];
        let written: Vec<(Option<[f64; 2]>, &str)> = body
            .files
            .iter()
            .map(|f| (f.x_range, f.path.as_str()))
            .collect();
        assert_eq!(written, bfiles.to_vec(), "{name}: BFILE lines as written");

        // AVL: CPOM works, so no surface lost its full range.
        assert_eq!(cpom[name], "full", "{name}");
        assert!(file.surfaces.iter().all(|s| s.full_range), "{name}");

        // AVL: the same body whatever the range; only the second file of
        // r11 (a longer pod) changes it.
        let avl = &rows[name];
        if *name == "r11_two_bfiles" {
            assert_eq!(avl[1], "6.000000");
        } else {
            assert_eq!(*avl, first, "{name}: AVL's body row depends on the range");
        }

        // VOLAR: the thread line of the last file, range ignored, has AVL's length.
        let shapes = read_body_shapes(&file, &dir);
        let BodyShape::Shape(c) = &shapes[0] else {
            panic!("{name}: {:?}", shapes[0])
        };
        let (x, y): (Vec<f64>, Vec<f64>) = c.points.iter().map(|p| (p[0], p[1])).unzip();
        let t = body_thread_line(&x, &y).unwrap();
        let length = t.x[BODY_STATIONS - 1] - t.x[0];
        assert_eq!(format!("{length:.6}"), avl[1], "{name}: length");
    }
}
