//! T465: a two-dimensional flat plate near a free surface. The T460
//! tunnel (a wing of chord 1 from AVL's `IYsym = 1` plane to a wall at
//! y = 1, the far wall's N image pairs as one more surface to
//! y = 1 + 2N) at height `h/c` 0.25 to 2 from AVL's `IZsym = −1` plane
//! (a constant-pressure boundary: images of the same sign), against a
//! converged 2D discrete-vortex plate with that image
//! ([`free_surface_flat_plate_2d`], 400 panels): `cl_α`, `cm_c/4,α` and
//! the second-order lift `cl_αα`. Slopes from α = ±0.02 rad: the odd part
//! gives `cl_α`, `cm_α`, the even part `cl_αα`.
//!
//! Findings (16 chordwise vortices, 1 strip per unit span):
//! - The surface cuts the 2D lift slope ×0.73 at h/c 0.25, ×0.85 at 0.5,
//!   ×0.95 at 1, ×0.985 at 2, and moves the load forward (`cm_α` +0.128
//!   at 0.25); the image speeds the flow up, so `cl_αα > 0`.
//! - The span gap of T460 doubles instead of vanishing (the trailing
//!   legs' images add their downwash): `(1 − ratio) N` is 0.37 to 0.49,
//!   so the row's "within 1% at N 16" does not hold (2.3-3.1% short).
//!   Richardson in 1/N from N 8 and 16 is within 0.03% to 0.3% of the 2D
//!   `cl_α`, 0.3% to 1.2% of `cm_α` up to h/c 1 (3.4% at 2, where cm_α is
//!   only 0.012) and 0.5% of `cl_αα`.
//! - Alone (no images) the wing has half the 2D slope.

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::free_surface_flat_plate_2d;

const HEIGHTS: [f64; 4] = [0.25, 0.5, 1.0, 2.0];
const ALPHA: f64 = 0.02;

/// Wing [0, 1] at z = 0 plus `n` far-wall image pairs, free surface at
/// z = −h.
fn tunnel(h: f64, n: u32, nc: u32) -> String {
    let sec = |y: f64, m: u32| format!("SECTION\n0.0 {y} 0.0 1.0 0.0 {m} 0.0\n");
    let mut s = format!(
        "T\n0.0\n1 -1 {}\n1.0 1.0 2.0\n0.25 0.0 0.0\nSURFACE\nTest\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
        -h,
        sec(0.0, 1),
        sec(1.0, 1)
    );
    if n > 0 {
        let m = 2 * n;
        s += &format!(
            "SURFACE\nImages\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
            sec(1.0, m),
            sec(1.0 + 2.0 * f64::from(n), m)
        );
    }
    s
}

/// `Test` surface `(cl_α, cm_α, cl_αα)`.
fn lattice(h: f64, n: u32, nc: u32) -> (f64, f64, f64) {
    let f = parse_avl(&tunnel(h, n, nc)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let at = |alpha: f64| {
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
    };
    let (clp, cmp) = at(ALPHA);
    let (clm, cmm) = at(-ALPHA);
    (
        (clp - clm) / (2.0 * ALPHA),
        (cmp - cmm) / (2.0 * ALPHA),
        (clp + clm) / (2.0 * ALPHA * ALPHA),
    )
}

#[test]
fn plate_near_free_surface_matches_2d_reference() {
    println!("  h/c   N   cl_a/ref    cm_a/ref   cl_aa/ref  (ref cl_a/2pi, cm_a, cl_aa)");
    let mut last_slope = 0.0;
    for h in HEIGHTS {
        let (cl, cm, claa) = free_surface_flat_plate_2d(h, 400);
        assert!(
            cl > last_slope && cl < 2.0 * PI && cm > 0.0 && claa > 0.0,
            "{h}"
        );
        last_slope = cl;
        let mut rows = Vec::new();
        for n in [0, 8, 16] {
            let (a, m, aa) = lattice(h, n, 16);
            let r = (a / cl, m / cm, aa / claa);
            println!(
                "{h:5} {n:3} {:11.6} {:11.6} {:11.6}  ({:.5}, {cm:.5}, {claa:.5})",
                r.0,
                r.1,
                r.2,
                cl / (2.0 * PI)
            );
            rows.push(r);
        }
        let (alone, n8, n16) = (rows[0], rows[1], rows[2]);
        assert!((0.45..0.55).contains(&alone.0), "{h}: alone {}", alone.0);
        // The span gap is about twice T460's 0.25/N.
        for (n, r) in [(8.0, n8), (16.0, n16)] {
            let gap = (1.0 - r.0) * n;
            assert!((0.35..0.52).contains(&gap), "{h}: N {n} gap {gap}");
        }
        assert!(n16.0 < 0.98, "{h}: N 16 is not within 1%: {}", n16.0);
        let rich = |a: f64, b: f64| 2.0 * b - a;
        let (rc, rm, raa) = (rich(n8.0, n16.0), rich(n8.1, n16.1), rich(n8.2, n16.2));
        println!("      Richardson {rc:.5} {rm:.5} {raa:.5}");
        assert!((rc - 1.0).abs() < 4e-3, "{h}: Richardson cl_a {rc}");
        let cm_tol = if h <= 1.0 { 0.015 } else { 0.04 };
        assert!((rm - 1.0).abs() < cm_tol, "{h}: Richardson cm_a {rm}");
        assert!((raa - 1.0).abs() < 6e-3, "{h}: Richardson cl_aa {raa}");
    }
}
