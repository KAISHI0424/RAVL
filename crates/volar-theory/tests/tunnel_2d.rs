//! T460: the two-dimensional limit between side walls. A wing of chord 1
//! spans a tunnel from AVL's `IYsym = 1` plane at y = 0 to a wall at
//! y = 1. The far wall's images are explicit copies: a flat untwisted
//! wing mirrors into itself, so N image pairs are one more surface
//! (`Images`, same `COMPONENT`) from y = 1 to y = 1 + 2N. The `Test`
//! surface's own loads at α = 0.05 rad are compared with thin-airfoil
//! theory: `cl = 2π sin α`, `cm_c/4 = 0`, `cdi = 0`.
//!
//! Findings (2 chordwise vortices, 4 strips per unit span):
//! - `cl/(2π sin α)` rises 0.432, 0.792, 0.880, 0.937, 0.968, 0.984,
//!   0.992 for N = 0, 1, 2, 4, 8, 16, 32: the gap is `≈ 0.25/N`, the
//!   downwash of the two far tip vortices of a wing of half span
//!   `s = 1 + 2N` (`Δα/α ≈ c/(2s)`). 1% needs N = 32 (0.79%), the row's
//!   "1-8 image pairs" are not enough (N = 8 is 3.2% short); Richardson
//!   in 1/N from N 16 and 32 gives 1 within 1e-4.
//! - Trefftz `cdi/cl²` falls as 1/N (0.142 alone, 1.26e-3 = 0.89% of it
//!   at N = 32), towards `c/(4π s)` from above (16% over at N = 4, 5% at
//!   16, 2.7% at 32).
//! - `cm_c/4` falls as 1/N² (5e-3 alone, 1.3e-6 at N = 32); with one
//!   chordwise vortex it is zero to round-off (the vortex sits at c/4).
//! - The chordwise lattice is exact for the flat plate: 2 and 4 vortices
//!   agree to 2e-5 of cl once images are present (0.14% alone); 8 strips per unit span move cl by
//!   less than 0.1% from N 4 on.

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const ALPHA: f64 = 0.05;
const PAIRS: [u32; 7] = [0, 1, 2, 4, 8, 16, 32];

/// Wing [0, 1] plus `n` far-wall image pairs, `nc` chordwise vortices,
/// `ns` strips per unit span.
fn tunnel(n: u32, nc: u32, ns: u32) -> String {
    let mut s = format!(
        "T\n0.0\n1 0 0.0\n1.0 1.0 2.0\n0.25 0.0 0.0\nSURFACE\nTest\n{nc} 1.0\nCOMPONENT\n1\n\
         SECTION\n0.0 0.0 0.0 1.0 0.0 {ns} 0.0\nSECTION\n0.0 1.0 0.0 1.0 0.0 {ns} 0.0\n"
    );
    if n > 0 {
        let m = 2 * n * ns;
        let tip = 1.0 + 2.0 * f64::from(n);
        s += &format!(
            "SURFACE\nImages\n{nc} 1.0\nCOMPONENT\n1\nSECTION\n0.0 1.0 0.0 1.0 0.0 {m} 0.0\n\
             SECTION\n0.0 {tip} 0.0 1.0 0.0 {m} 0.0\n"
        );
    }
    s
}

/// (cl/(2π sin α), cm about c/4, cd/cl²) of the `Test` surface.
fn test_loads(n: u32, nc: u32, ns: u32) -> (f64, f64, f64) {
    let f = parse_avl(&tunnel(n, nc, ns)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: ALPHA,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let l = &s.surfaces[0];
    (
        l.cl / (2.0 * PI * ALPHA.sin()),
        l.cm.y,
        l.cd / (l.cl * l.cl),
    )
}

#[test]
fn images_approach_thin_airfoil_theory() {
    let rows: Vec<(f64, f64, f64)> = PAIRS.iter().map(|&n| test_loads(n, 2, 4)).collect();
    println!("    N   cl/(2pi a)   1-ratio)*N   cm_c/4      cdi/cl^2   c/(4 pi s)");
    for (&n, &(r, cm, k)) in PAIRS.iter().zip(&rows) {
        let s = 1.0 + 2.0 * f64::from(n);
        println!(
            "{n:5} {r:12.6} {:12.4} {cm:12.3e} {k:12.4e} {:12.4e}",
            (1.0 - r) * f64::from(n),
            1.0 / (4.0 * PI * s)
        );
    }
    for w in rows.windows(2) {
        assert!(w[1].0 > w[0].0, "cl must rise with images: {rows:?}");
        assert!(w[1].1.abs() < w[0].1.abs(), "cm must fall: {rows:?}");
        assert!(w[1].2 < w[0].2, "cdi must fall: {rows:?}");
    }
    let free = rows[0];
    let last = rows[PAIRS.len() - 1];
    // The row's acceptance at N = 32.
    assert!((1.0 - last.0).abs() < 0.01, "CL_alpha {} at N 32", last.0);
    assert!(last.2 < 0.01 * free.2, "cdi/cl^2 {} vs {}", last.2, free.2);
    // N = 8 is not enough: the gap is ~0.25/N.
    assert!(rows[4].0 < 0.97, "N 8: {}", rows[4].0);
    for (i, &n) in PAIRS.iter().enumerate().skip(3) {
        let (r, cm, k) = rows[i];
        let s = 1.0 + 2.0 * f64::from(n);
        let gap = (1.0 - r) * f64::from(n);
        assert!((0.24..0.26).contains(&gap), "N {n}: (1-ratio) N = {gap}");
        let off = k * 4.0 * PI * s - 1.0;
        let next = PAIRS
            .get(i + 1)
            .map(|&m| rows[i + 1].2 * 4.0 * PI * (1.0 + 2.0 * f64::from(m)) - 1.0);
        assert!(
            off > 0.0 && next.is_none_or(|x| x < off),
            "N {n}: cdi/cl^2 off {off}, then {next:?}"
        );
        if n >= 16 {
            assert!(off < 0.06, "N {n}: cdi/cl^2 {k} vs c/(4 pi s)");
        }
        // cm falls as 1/N² once N >= 4.
        if i + 1 < PAIRS.len() {
            let ratio = cm / rows[i + 1].1;
            assert!((3.5..4.5).contains(&ratio), "N {n}: cm ratio {ratio}");
        }
    }
    // Richardson in 1/N from N 16 and 32.
    let extrapolated = 2.0 * last.0 - rows[5].0;
    println!("Richardson extrapolation of cl/(2pi a): {extrapolated:.6}");
    assert!((extrapolated - 1.0).abs() < 1e-4, "{extrapolated}");
}

#[test]
fn single_vortex_has_no_quarter_chord_moment() {
    for n in [0, 4, 16] {
        let (_, cm, _) = test_loads(n, 1, 4);
        assert!(cm.abs() < 1e-15, "N {n}: cm {cm}");
    }
}

#[test]
fn flat_plate_lattice_is_converged() {
    for n in [0, 4, 16] {
        let (r2, _, k2) = test_loads(n, 2, 4);
        let (r4, _, k4) = test_loads(n, 4, 4);
        println!("N {n}: cl ratio nc 2 {r2:.7} nc 4 {r4:.7}");
        assert!((r4 / r2 - 1.0).abs() < 2e-3, "N {n}: nc {r2} vs {r4}");
        assert!((k4 / k2 - 1.0).abs() < 2e-3, "N {n}: cdi {k2} vs {k4}");
        if n > 0 {
            assert!((r4 / r2 - 1.0).abs() < 2e-5, "N {n}: nc {r2} vs {r4}");
            let (r8, _, _) = test_loads(n, 2, 8);
            assert!((r8 / r2 - 1.0).abs() < 1e-3, "N {n}: ns {r2} vs {r8}");
        }
    }
}
