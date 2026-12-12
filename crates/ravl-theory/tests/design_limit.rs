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
//! - `ravl_geom::input::load_avl_bytes` (what `ravl check` and the CLI
//!   use) refuses where AVL stops, at surface B, with AVL's count and
//!   text (21 to 25), and loads 20.
//! - The library path (`parse_avl` then `Mesh::from_avl`) does not stop:
//!   it copies INPUT's slots, so every variable past the 20th lands in
//!   the 20th slot. That slot then drives its own section and every
//!   later one (2 to 6 strips here), while variables 21 to 25 are
//!   declared (`Mesh::n_designs` counts them) but have no gain on any
//!   strip. The gains of every strip still sum to one degree. This is a
//!   silent merge that AVL itself never shows, because it stops first;
//!   T2006 kept to 20 variables for that reason. Row T2045 asks the
//!   library to refuse such files as the loader does.

use ravl_geom::input::{NGMAX, load_avl_bytes, too_many_designs_message};
use ravl_geom::mesh::Mesh;
use ravl_io::avl::parse_avl;
use std::path::Path;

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
        let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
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
        for (k, p) in patterns.iter().enumerate().skip(NGMAX - 2) {
            println!("  {n1}+{n2} variable {}: strips {p:?}", k + 1);
        }
        for (k, p) in patterns.iter().enumerate() {
            if k < NGMAX - 1 {
                assert!(!p.is_empty() && p.len() <= 2, "{k}: {p:?}");
            } else if k >= NGMAX {
                // Past the limit: declared, but with no gain anywhere.
                assert!(p.is_empty(), "{k}: {p:?}");
            }
        }
        // The 20th slot drives its own section and every later one.
        let want = if (n1, n2) == (20, 2) {
            2
        } else {
            n - NGMAX + 1
        };
        assert_eq!(patterns[NGMAX - 1].len(), want.max(1), "{n1}+{n2}");
        for a in 0..n.min(NGMAX) {
            for b in a + 1..n.min(NGMAX) {
                assert_ne!(patterns[a], patterns[b], "{a} {b}");
            }
        }

        println!(
            "{n1}+{n2} = {n}: loader {}, library keeps {} variables",
            if n <= NGMAX { "loads" } else { "refuses at B" },
            mesh.n_designs
        );
    }
}
