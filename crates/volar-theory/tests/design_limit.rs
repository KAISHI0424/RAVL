//! T2007: AVL's design-variable limit (`NGMAX` = 20, `ADIMEN.INC`) seen
//! from a theory check that needs one variable per section (T2006).
//!
//! A two-surface wing (surfaces A and B, one strip per interval) with one
//! `DESIGN` variable per section, `n1 + n2` = 20 to 25 variables, each
//! with gain 1 (degree per unit).
//!
//! AVL (ainput.f INPUT, amake.f MAKESURF): INPUT counts every new name
//! and stores it in slot `MIN(NDESIGN, NGMAX)`; MAKESURF checks
//! `NDESIGN > NGMAX` before it builds each surface and stops with "***
//! Too many design variables.  Increase NGMAX to n". So AVL never runs
//! such a file: no variable is merged silently, it refuses the whole
//! file at the first surface built after the count passes 20.
//!
//! Findings (pinned):
//! - `volar_geom::input::load_avl_bytes` (what `volar check` and the CLI
//!   use) refuses where AVL stops, at surface B, with AVL's count and
//!   text (21 to 25), and loads 20.
//! - The library path (`parse_avl` then `Mesh::from_avl`) used to copy
//!   INPUT's slots, merging every variable past the 20th into the 20th
//!   slot (a mesh AVL never builds). Since T2045 it refuses such files
//!   with the loader's error, and builds 20 as before: each variable
//!   drives its own section's two strips and every strip's gains sum to
//!   one degree.

use std::path::Path;
use volar_geom::input::{NGMAX, load_avl_bytes, too_many_designs_message};
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

/// Two surfaces of `n1` and `n2` sections, one design variable each.
fn file(n1: usize, n2: usize) -> String {
    let mut s = String::from("D\n0.0\n0 0 0.0\n4.0 1.0 4.0\n0.0 0.0 0.0\n");
    let mut k = 0;
    for (name, n, y0) in [("A", n1, 0.0), ("B", n2, 2.0)] {
        s += &format!("SURFACE\n{name}\n2 1.0\n");
        for i in 0..n {
            let y = y0 + 2.0 * i as f64 / (n - 1) as f64;
            k += 1;
            s += &format!("SECTION\n0.0 {y} 0.0 1.0 0.0 1 0.0\nDESIGN\nd{k:02} 1.0\n");
        }
    }
    s
}

#[test]
fn design_variable_limit() {
    let deg = 1f64.to_radians();
    for (n1, n2) in [(10, 10), (10, 11), (11, 11), (12, 13), (20, 2)] {
        let n = n1 + n2;
        let text = file(n1, n2);
        let loaded = load_avl_bytes(text.as_bytes(), Path::new("."));
        if n <= NGMAX {
            assert_eq!(loaded.unwrap().design_names().len(), n);
        } else {
            let e = loaded.unwrap_err();
            let want = format!(
                "surface 'B': the file has declared {n} design variables by here, over AVL's \
                 limit of {NGMAX}; AVL 3.52 prints \"{}\" and stops",
                too_many_designs_message(n)
            );
            assert_eq!(e.message, want);
        }
        let f = parse_avl(&text).unwrap();
        let built = Mesh::from_avl(&f, Path::new("."), false);
        if n > NGMAX {
            // T2045: the library refuses what the loader refuses, word for word.
            let e = built.unwrap_err();
            let l = load_avl_bytes(text.as_bytes(), Path::new(".")).unwrap_err();
            assert_eq!(e.0, l.message, "{n1}+{n2}");
            continue;
        }
        let mesh = built.unwrap();
        assert_eq!(mesh.n_designs, n, "{n1}+{n2}");
        // Each strip's gains sum to one degree; each variable touches at
        // most the two strips next to its section, in its own pattern.
        let mut patterns: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (j, st) in mesh.strips.iter().enumerate() {
            assert_eq!(st.incidence_g.len(), n);
            let sum: f64 = st.incidence_g.iter().sum();
            assert!((sum - deg).abs() < 1e-15, "{j}: {sum}");
            for (k, g) in st.incidence_g.iter().enumerate() {
                if g.abs() > 0.0 {
                    patterns[k].push(j);
                }
            }
        }
        for (k, p) in patterns.iter().enumerate() {
            assert!(!p.is_empty() && p.len() <= 2, "{k}: {p:?}");
        }
        for a in 0..n {
            for b in a + 1..n {
                assert_ne!(patterns[a], patterns[b], "{a} {b}");
            }
        }
        println!(
            "{n1}+{n2} = {n}: loader and library load {} variables",
            mesh.n_designs
        );
    }
}
