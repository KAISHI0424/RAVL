//! T463: a two-dimensional flat plate in ground effect. The T460 tunnel
//! (a wing of chord 1 from AVL's `IYsym = 1` plane to a wall at y = 1,
//! the far wall's N image pairs as one more surface to y = 1 + 2N) above
//! AVL's `IZsym = 1` ground plane at `h/c` 0.1 to 2, against a converged
//! 2D discrete-vortex plate with ground images
//! ([`ground_flat_plate_2d`], 400 panels): `cl_α`, `cm_c/4,α` and the
//! second-order lift `cl_αα` (the images slow the flow at the plate).
//! Slopes from α = ±0.02 rad: the odd part gives `cl_α`, `cm_α`, the even
//! part `cl_αα`.
//!
//! Findings (16 chordwise vortices, 1 strip per unit span):
//! - The ground raises the 2D lift slope ×2.55 at h/c 0.1, ×1.52 at 0.25,
//!   ×1.19 at 0.5, ×1.06 at 1, ×1.015 at 2, and moves the load aft
//!   (`cm_α` −0.89 at h/c 0.1).
//! - With images the lattice matches the 2D plate: within 0.25% (`cl_α`)
//!   and 1.1% (`cm_α`) at N = 8, within 0.04% and 0.1% at N = 16. The
//!   tip-vortex gap of T460 (0.25/N) shrinks to 0.0001-0.003 at N 8: the
//!   ground's images cancel the trailing legs' downwash.
//! - AVL's lift is not linear in α near the ground: its force uses the
//!   local velocity, which the images slow, so `cl` has an even part
//!   `cl_αα α²` (12% of the lift at h/c 0.1, α = 0.02 rad). At N = 16 it
//!   matches the 2D plate's `cl_αα = 2 Σ Γ u` within 0.1% up to h/c 0.5,
//!   0.25% at 1 and 0.9% at 2; it closes more slowly with the images than
//!   the slopes (3.6% short at N 8, h/c 2), being a weaker, longer-range
//!   effect.
//! - Alone (no images) the wing has half the 2D slope or less.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::ground_flat_plate_2d;

const HEIGHTS: [f64; 5] = [0.1, 0.25, 0.5, 1.0, 2.0];
const ALPHA: f64 = 0.02;

/// Wing [0, 1] at z = 0 plus `n` far-wall image pairs, ground at z = −h.
fn tunnel(h: f64, n: u32, nc: u32) -> String {
    let sec = |y: f64, m: u32| format!("SECTION\n0.0 {y} 0.0 1.0 0.0 {m} 0.0\n");
    let mut s = format!(
        "T\n0.0\n1 1 {}\n1.0 1.0 2.0\n0.25 0.0 0.0\nSURFACE\nTest\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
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
fn plate_in_ground_effect_matches_2d_reference() {
    println!("  h/c   N   cl_a/ref    cm_a/ref   cl_aa/ref  (ref cl_a/2pi, cm_a, cl_aa)");
    let mut last_slope = 2.0 * std::f64::consts::PI;
    for h in HEIGHTS {
        let (cl, cm, claa) = ground_flat_plate_2d(h, 400);
        assert!(
            cl < last_slope * 0.999 || h == HEIGHTS[0],
            "slope must fall with height"
        );
        last_slope = cl;
        let mut gaps = Vec::new();
        for n in [0, 8, 16] {
            let (a, m, aa) = lattice(h, n, 16);
            let r = (a / cl, m / cm, aa / claa);
            println!(
                "{h:5} {n:3} {:11.6} {:11.6} {:11.6}  ({:.5}, {cm:.5}, {claa:.5})",
                r.0,
                r.1,
                r.2,
                cl / (2.0 * std::f64::consts::PI)
            );
            gaps.push(r);
        }
        let (alone, n8, n16) = (gaps[0], gaps[1], gaps[2]);
        assert!(alone.0 < 0.8, "{h}: alone {}", alone.0);
        // The row's 2% at N 8, tighter at N 16, closing.
        assert!((n8.0 - 1.0).abs() < 0.003, "{h}: N 8 cl_a {}", n8.0);
        assert!((n8.1 - 1.0).abs() < 0.012, "{h}: N 8 cm_a {}", n8.1);
        assert!((n16.0 - 1.0).abs() < 5e-4, "{h}: N 16 cl_a {}", n16.0);
        assert!((n16.1 - 1.0).abs() < 1e-3, "{h}: N 16 cm_a {}", n16.1);
        assert!(
            (n16.0 - 1.0).abs() <= (n8.0 - 1.0).abs(),
            "{h}: cl_a not closing"
        );
        let tol = if h <= 0.5 { 1e-3 } else { 0.02 };
        assert!((n16.2 - 1.0).abs() < tol, "{h}: N 16 cl_aa {}", n16.2);
        assert!(
            (n16.2 - 1.0).abs() < (n8.2 - 1.0).abs(),
            "{h}: cl_aa not closing"
        );
    }
}

#[test]
fn chordwise_lattice_is_converged_near_the_ground() {
    let (cl, cm, _) = ground_flat_plate_2d(0.1, 400);
    let (a8, m8, _) = lattice(0.1, 8, 8);
    let (a16, m16, _) = lattice(0.1, 8, 16);
    println!(
        "h/c 0.1, N 8: nc 8 {:.5} {:.5}, nc 16 {:.5} {:.5}",
        a8 / cl,
        m8 / cm,
        a16 / cl,
        m16 / cm
    );
    assert!(
        (a8 / cl - 1.0).abs() < 2e-3 && (m8 / cm - 1.0).abs() < 2e-3,
        "nc 8"
    );
    assert!(
        (a16 / cl - 1.0).abs() < (a8 / cl - 1.0).abs(),
        "nc 16 closer"
    );
}
