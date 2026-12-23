//! T461: cambered sections in the two-dimensional limit between walls.
//! The T460 tunnel (a wing of chord 1 from AVL's `IYsym = 1` plane to a
//! wall at y = 1, the far wall's N image pairs as one more surface to
//! y = 1 + 2N) with NACA 2412 and 4412 camber lines (`NACA` keyword):
//! the `Test` surface's zero-lift angle `α_L0 = −cl(0)/cl_α` (cl_α from
//! α = 0 and 0.05 rad) and quarter-chord moment at α = 0 against
//! thin-airfoil theory ([`thin_airfoil`] of [`naca4_camber_slope`]):
//! α_L0 = −2.077° and −4.154°, cm_c/4 = −0.0532 and −0.1064.
//!
//! Findings (8 chordwise vortices, 2 strips per unit span):
//! - `α_L0` hardly depends on the images: the far tip vortices' downwash
//!   scales with the lift, so it lowers cl_α and cl(0) alike. Alone (no
//!   images) the wing is 12-13% beyond theory; from N = 4 on it sits 0.1% to
//!   0.4% beyond (the ATAN tilt of MAKESURF's normals, T430) and moves
//!   less than 0.1% from N 8 to 16.
//! - `cm_c/4` at α = 0 is 11% short alone, 0.09% to 0.2% beyond theory
//!   from N = 4 on. Unlike the flat plate (T460, `∝ 1/N²`), its change
//!   from α = 0 to 0.05 rad does not vanish with the images: 4.9e-3 alone,
//!   2.3e-4 at N 4, 1.4e-4 (0.26% of cm) at N 16, levelling off: the
//!   lattice is not exactly linear in camber and α together (normals
//!   tilted by ATAN of the slope).
//! - 16 chordwise vortices move `α_L0` by 0.09% and cm by 0.23%; 32 agree
//!   with 16 to 1e-4 (probe).

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{naca4_camber_slope, thin_airfoil};

const ALPHA: f64 = 0.05;
const PAIRS: [u32; 5] = [0, 2, 4, 8, 16];
/// (NACA digits, m, p).
const SECTIONS: [(&str, f64, f64); 2] = [("2412", 0.02, 0.4), ("4412", 0.04, 0.4)];

/// Wing [0, 1] plus `n` far-wall image pairs.
fn tunnel(naca: &str, n: u32, nc: u32, ns: u32) -> String {
    let sec = |y: f64, m: u32| format!("SECTION\n0.0 {y} 0.0 1.0 0.0 {m} 0.0\nNACA\n{naca}\n");
    let mut s = format!(
        "T\n0.0\n1 0 0.0\n1.0 1.0 2.0\n0.25 0.0 0.0\nSURFACE\nTest\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
        sec(0.0, ns),
        sec(1.0, ns)
    );
    if n > 0 {
        let m = 2 * n * ns;
        s += &format!(
            "SURFACE\nImages\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
            sec(1.0, m),
            sec(1.0 + 2.0 * f64::from(n), m)
        );
    }
    s
}

/// `Test` surface (cl, cm about c/4) at `alpha`.
fn loads(naca: &str, n: u32, nc: u32, ns: u32, alpha: f64) -> (f64, f64) {
    let f = parse_avl(&tunnel(naca, n, nc, ns)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    (s.surfaces[0].cl, s.surfaces[0].cm.y)
}

/// (α_L0 in radians, cm at α = 0, cm at α = 0.05).
fn section(naca: &str, n: u32, nc: u32, ns: u32) -> (f64, f64, f64) {
    let (c0, m0) = loads(naca, n, nc, ns, 0.0);
    let (c1, m1) = loads(naca, n, nc, ns, ALPHA);
    (-c0 * ALPHA / (c1 - c0), m0, m1)
}

#[test]
fn camber_between_walls_matches_thin_airfoil_theory() {
    for (naca, m, p) in SECTIONS {
        let (al0, cm) = thin_airfoil(|x| naca4_camber_slope(m, p, x), 20000);
        println!(
            "NACA {naca}: theory alpha_L0 {:.5} deg, cm {cm:.6}",
            al0.to_degrees()
        );
        println!("    N   alpha_L0/th   cm(0)/th    cm(a)-cm(0)");
        let rows: Vec<(f64, f64, f64)> = PAIRS.iter().map(|&n| section(naca, n, 8, 2)).collect();
        for (&n, &(a, m0, m1)) in PAIRS.iter().zip(&rows) {
            println!("{n:5} {:12.6} {:12.6} {:12.3e}", a / al0, m0 / cm, m1 - m0);
        }
        let alone = rows[0];
        assert!(
            alone.0 / al0 > 1.1,
            "{naca}: alone alpha_L0 {}",
            alone.0 / al0
        );
        assert!(alone.1 / cm < 0.9, "{naca}: alone cm {}", alone.1 / cm);
        for (i, &n) in PAIRS.iter().enumerate().skip(2) {
            let (a, m0, m1) = rows[i];
            assert!(
                (1.0..1.005).contains(&(a / al0)),
                "{naca} N {n}: alpha_L0 {}",
                a / al0
            );
            assert!(
                (m0 / cm - 1.0).abs() < 0.005,
                "{naca} N {n}: cm {}",
                m0 / cm
            );
            // The moment's alpha drift shrinks towards a small constant.
            let drift = m1 - m0;
            assert!(
                drift > 0.0 && drift < 0.005 * cm.abs(),
                "{naca} N {n}: drift {drift}"
            );
            if i + 1 < PAIRS.len() {
                assert!(
                    rows[i + 1].2 - rows[i + 1].1 < drift,
                    "{naca} N {n}: drift must fall"
                );
            }
        }
        let (a8, a16) = (rows[3].0, rows[4].0);
        assert!(
            (a16 / a8 - 1.0).abs() < 1e-3,
            "{naca}: alpha_L0 N 8 {a8} N 16 {a16}"
        );
    }
}

#[test]
fn chordwise_lattice_is_converged() {
    for (naca, _, _) in SECTIONS {
        let (a8, m8, _) = section(naca, 4, 8, 2);
        let (a16, m16, _) = section(naca, 4, 16, 2);
        println!(
            "NACA {naca} N 4: alpha_L0 nc 8/16 {:.6}, cm {:.6}",
            a16 / a8,
            m16 / m8
        );
        assert!((a16 / a8 - 1.0).abs() < 2e-3, "{naca}: {a8} vs {a16}");
        assert!((m16 / m8 - 1.0).abs() < 3e-3, "{naca}: {m8} vs {m16}");
    }
}

/// N = 32 pairs with 16 chordwise vortices (2064 vortices).
#[cfg(feature = "theory-slow")]
#[test]
fn camber_at_32_image_pairs() {
    for (naca, m, p) in SECTIONS {
        let (al0, cm) = thin_airfoil(|x| naca4_camber_slope(m, p, x), 20000);
        let (a, m0, _) = section(naca, 32, 16, 2);
        println!(
            "NACA {naca} N 32: alpha_L0/th {:.6}, cm/th {:.6}",
            a / al0,
            m0 / cm
        );
        assert!((a / al0 - 1.0).abs() < 0.02, "{naca}: alpha_L0 {}", a / al0);
        assert!((m0 / cm - 1.0).abs() < 0.02, "{naca}: cm {}", m0 / cm);
    }
}
