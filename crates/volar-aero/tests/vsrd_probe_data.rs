//! T144: the VSRD probe data (`tests/data/probes/vsrd.txt`, probe `vsrd`) is
//! complete and consistent, ready for the port of AVL's body influence.
//!
//! Each geometry is run with every pair of symmetry flags. The images enter
//! VSRD's sum multiplied by the flags (`FYSYM`, `FZSYM`, `FYSYM*FZSYM`), so
//! AVL's own results must combine linearly across the setups; that checks
//! the data and the column layout without porting anything yet.

use std::collections::BTreeMap;

use volar_testdata::workspace_root;

#[derive(Debug, Default, Clone, PartialEq)]
struct Setup {
    head: Vec<String>,
    nodes: Vec<String>,
    controls: Vec<String>,
    /// (control point, freestream component) -> velocity
    w: BTreeMap<(usize, usize), [f64; 3]>,
}

fn setups() -> BTreeMap<usize, Setup> {
    let text = std::fs::read_to_string(workspace_root().join("tests/data/probes/vsrd.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut out: BTreeMap<usize, Setup> = BTreeMap::new();
    for row in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = row.split_whitespace().collect();
        let s: usize = f[1].parse().unwrap();
        let e = out.entry(s).or_default();
        match f[0] {
            "S" => e.head = f[2..].iter().map(|x| x.to_string()).collect(),
            "B" | "N" | "Q" => e.nodes.push(f[2..].join(" ")),
            "C" => e.controls.push(f[2..].join(" ")),
            "W" => {
                let v: Vec<f64> = f[4..].iter().map(|x| x.parse().unwrap()).collect();
                assert_eq!(v.len(), 3, "{row}");
                let key = (f[2].parse().unwrap(), f[3].parse().unwrap());
                assert!(e.w.insert(key, [v[0], v[1], v[2]]).is_none(), "{row}");
            }
            _ => panic!("unknown row {row}"),
        }
    }
    out
}

/// Setup number of geometry `g` (1, 2), BETM index `b` (1, 2) and symmetry
/// pair `p` (1..7: (0,0) (1,0) (-1,0) (0,1) (0,-1) (1,1) (-1,-1)).
fn id(g: usize, b: usize, p: usize) -> usize {
    (g - 1) * 14 + (b - 1) * 7 + p
}

#[test]
fn every_setup_is_complete_and_finite() {
    let s = setups();
    assert_eq!(s.len(), 30);
    for (k, v) in &s {
        let nc: usize = v.head[7].parse().unwrap();
        let nu: usize = v.head[8].parse().unwrap();
        assert_eq!((nc, nu), (4, 6), "setup {k}");
        assert_eq!(v.w.len(), nc * nu, "setup {k}");
        assert!(v.w.values().flatten().all(|x| x.is_finite()), "setup {k}");
        assert!(v.w.values().flatten().any(|&x| x != 0.0), "setup {k}");
    }
    // The flags, BETM and SRCORE are as the probe describes.
    let flags = ["0 0", "1 0", "-1 0", "0 1", "0 -1", "1 1", "-1 -1"];
    for g in 1..=2 {
        for (b, betm) in [
            (1, "1.0000000000000000E+000"),
            (2, "5.9999999999999998E-001"),
        ] {
            for (p, fl) in flags.iter().enumerate() {
                let h = &s[&id(g, b, p + 1)].head;
                assert_eq!(format!("{} {}", h[1], h[3]), *fl);
                assert_eq!(h[5], betm);
                assert_eq!(h[0], g.to_string());
            }
        }
    }
    assert_eq!(s[&29].head[6], "0.0000000000000000E+000");
    assert_eq!(s[&30].head[6], "-1.0000000000000001E-001");
}

#[test]
fn a_geometry_is_the_same_in_all_its_setups() {
    let s = setups();
    for g in 1..=2 {
        let first = &s[&id(g, 1, 1)];
        for b in 1..=2 {
            for p in 1..=7 {
                let v = &s[&id(g, b, p)];
                assert_eq!((&v.nodes, &v.controls), (&first.nodes, &first.controls));
            }
        }
    }
    assert_eq!(s[&29].nodes, s[&1].nodes);
    assert_eq!(s[&30].controls, s[&1].controls);
}

#[test]
fn images_add_up_linearly() {
    // W(fy, fz) = W0 + fy Y + fz Z + fy fz YZ for the same geometry and BETM.
    let s = setups();
    let mut checked = 0;
    for g in 1..=2 {
        for b in 1..=2 {
            let w = |p: usize| &s[&id(g, b, p)].w;
            let scale = (1..=7)
                .flat_map(|p| w(p).values().flatten().copied().collect::<Vec<_>>())
                .fold(0.0_f64, |m, x| m.max(x.abs()));
            for key in w(1).keys() {
                for k in 0..3 {
                    let at = |p: usize| w(p)[key][k];
                    let (w0, yp, ym, zp, zm, pp, mm) =
                        (at(1), at(2), at(3), at(4), at(5), at(6), at(7));
                    let tol = 1e-13 * scale;
                    assert!(
                        (yp + ym - 2.0 * w0).abs() <= tol,
                        "g{g} b{b} {key:?} {k}: y images"
                    );
                    assert!(
                        (zp + zm - 2.0 * w0).abs() <= tol,
                        "g{g} b{b} {key:?} {k}: z images"
                    );
                    assert!(
                        ((pp - mm) - ((yp - ym) + (zp - zm))).abs() <= tol,
                        "g{g} b{b} {key:?} {k}: both images"
                    );
                    // The images do change the result.
                    assert!((yp - w0).abs() > 1e-6 * scale || (zp - w0).abs() > 1e-6 * scale);
                    checked += 1;
                }
            }
        }
    }
    assert_eq!(checked, 2 * 2 * 4 * 6 * 3);
}
