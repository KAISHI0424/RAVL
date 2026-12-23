//! T2045: `Mesh::from_avl` refuses a file past AVL's control (`NDMAX` =
//! 30) or design (`NGMAX` = 20) variable limits with the loader's error
//! (AVL's MAKESURF stop), at the surface where AVL stops, and builds a
//! file at the limit.

use std::path::Path;
use volar_geom::input::{
    NDMAX, NGMAX, check_variable_limits, load_avl_bytes, too_many_controls_message,
    too_many_designs_message,
};
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

/// Two surfaces of `n1` and `n2` sections, one new variable per section
/// (`CONTROL` or `DESIGN`).
fn file(kind: &str, n1: usize, n2: usize) -> String {
    let mut s = String::from("L\n0.0\n0 0 0.0\n4.0 1.0 4.0\n0.0 0.0 0.0\n");
    let mut k = 0;
    for (name, n, y0) in [("A", n1, 0.0), ("B", n2, 2.0)] {
        s += &format!("SURFACE\n{name}\n2 1.0\n");
        for i in 0..n {
            let y = y0 + 2.0 * i as f64 / (n - 1) as f64;
            k += 1;
            s += &format!("SECTION\n0.0 {y} 0.0 1.0 0.0 1 0.0\n");
            if kind == "control" {
                s += &format!("CONTROL\nc{k:02} 1.0 0.7 0.0 1.0 0.0 1.0\n");
            } else {
                s += &format!("DESIGN\nd{k:02} 1.0\n");
            }
        }
    }
    s
}

#[test]
fn past_either_limit_the_mesh_is_refused_with_the_loaders_error() {
    for (kind, limit) in [("control", NDMAX), ("design", NGMAX)] {
        let half = limit / 2;
        for (n1, n2) in [
            (half, limit - half),
            (half, limit - half + 1),
            (half + 3, limit),
        ] {
            let n = n1 + n2;
            let text = file(kind, n1, n2);
            let f = parse_avl(&text).unwrap();
            let built = Mesh::from_avl(&f, Path::new("."), false);
            let loaded = load_avl_bytes(text.as_bytes(), Path::new("."));
            if n <= limit {
                let m = built.unwrap();
                let got = if kind == "control" {
                    m.n_controls
                } else {
                    m.n_designs
                };
                assert_eq!(got, n, "{kind} {n}");
                assert!(loaded.is_ok());
                assert!(check_variable_limits(&f).is_ok());
                continue;
            }
            let message = if kind == "control" {
                too_many_controls_message(n)
            } else {
                too_many_designs_message(n)
            };
            let want = format!(
                "surface 'B': the file has declared {n} {kind} variables by here, over \
                 AVL's limit of {limit}; AVL 3.52 prints \"{message}\" and stops"
            );
            assert_eq!(built.unwrap_err().0, want, "{kind} {n1}+{n2}");
            let l = loaded.unwrap_err();
            assert_eq!(l.message, want);
            let e = check_variable_limits(&f).unwrap_err();
            assert_eq!(e.message, want);
            // Surface B's line, as the loader gives it (its Nchord line).
            let b = text.lines().position(|l| l == "B").unwrap();
            assert_eq!((e.line, l.line), (b + 2, b + 2), "{kind}");
        }
    }
}

#[test]
fn the_first_surface_past_the_limit_is_named() {
    // All 21 designs on surface A: AVL stops at A.
    let f = parse_avl(&file("design", 21, 2)).unwrap();
    let e = Mesh::from_avl(&f, Path::new("."), false).unwrap_err();
    assert!(
        e.0.starts_with("surface 'A': the file has declared 21 design"),
        "{}",
        e.0
    );
}
