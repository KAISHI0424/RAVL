//! T462: a plain flap in the two-dimensional limit between walls. The
//! T460 tunnel (a wing of chord 1 from AVL's `IYsym = 1` plane to a wall
//! at y = 1, the far wall's N image pairs as one more surface to
//! y = 1 + 2N, every strip flapped) with a full-span `CONTROL` hinged at
//! 0.7 and 0.8 chord, against thin-airfoil flap theory: effectiveness
//! `dα_L0/dδ = −(π − θ_f + sin θ_f)/π` ([`flap_effectiveness`]),
//! `dcl/dδ = −2π dα_L0/dδ` and `dcm_c/4/dδ = −sin θ_f (1 − cos θ_f)/2`.
//! The `Test` surface's derivatives come from central differences at
//! δ = ±0.5° (exact for AVL's quadratic loads, T282) and α = 0, 0.05 rad.
//!
//! Findings (1 strip per unit span):
//! - The effectiveness `(dcl/dδ)/cl_α` hardly depends on the images:
//!   from N = 4 on it moves less than 0.1%. It is 1.6%, 2.3% short with
//!   32 chordwise vortices (hinge 0.7, 0.8), 1.0%, 1.4% with 64 (the
//!   hinge is a slope jump, roughly first order in the spacing, as T431
//!   found at AR 200); first-order Richardson from 32 and 64 is within
//!   0.6% of theory.
//! - `dcl/dδ` itself carries cl_α's `0.25/N` gap (T460): 5.0%, 5.4% short
//!   at N = 8, so the row's "within 3% from N 8" holds for the
//!   effectiveness and cm_δ, not the raw lift derivative (3% needs about
//!   N = 32 and 64 vortices).
//! - `cm_δ` is 0.3% beyond (0.7) and 0.9% short (0.8) at N 8 with 32
//!   vortices, 0.2% and 0.5% with 64. Alone (no images) it is 9-10% short.
//! - Two strips per unit span change nothing above 2e-4 once images are
//!   present (probe).

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::flap_effectiveness;

const HINGES: [f64; 2] = [0.7, 0.8];

/// Wing [0, 1] plus `n` far-wall image pairs, flap hinged at `xh`.
fn tunnel(xh: f64, n: u32, nc: u32) -> String {
    let sec = |y: f64, m: u32| {
        format!("SECTION\n0.0 {y} 0.0 1.0 0.0 {m} 0.0\nCONTROL\nflap 1.0 {xh} 0.0 0.0 0.0 1.0\n")
    };
    let mut s = format!(
        "T\n0.0\n1 0 0.0\n1.0 1.0 2.0\n0.25 0.0 0.0\nSURFACE\nTest\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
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

/// `Test` surface `(effectiveness, dcl/dδ, dcm/dδ)` per radian, each over
/// its thin-airfoil value.
fn flap(xh: f64, n: u32, nc: u32) -> (f64, f64, f64) {
    let f = parse_avl(&tunnel(xh, n, nc)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let at = |alpha: f64, d: f64| {
        let op = OperatingPoint {
            alpha,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![d],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let s = solve(&f, &mesh, &op, &[]).unwrap();
        (s.surfaces[0].cl, s.surfaces[0].cm.y)
    };
    let step = 1f64.to_radians();
    let (clp, cmp) = at(0.0, 0.5);
    let (clm, cmm) = at(0.0, -0.5);
    let (cla, _) = at(0.05, 0.0);
    let (cl0, _) = at(0.0, 0.0);
    let (cld, cmd) = ((clp - clm) / step, (cmp - cmm) / step);
    let slope = (cla - cl0) / 0.05;
    let eff = flap_effectiveness(xh);
    let th = (1.0 - 2.0 * xh).acos();
    let cm_theory = -0.5 * th.sin() * (1.0 - th.cos());
    (-cld / slope / eff, cld / (-2.0 * PI * eff), cmd / cm_theory)
}

#[test]
fn flap_between_walls_matches_thin_airfoil_theory() {
    for xh in HINGES {
        println!("hinge {xh}:  N   eff/th   dcl/dd/th   dcm/dd/th");
        let rows: Vec<(f64, f64, f64)> = [0, 4, 8].iter().map(|&n| flap(xh, n, 32)).collect();
        for (n, r) in [0, 4, 8].iter().zip(&rows) {
            println!("{n:12} {:9.5} {:11.5} {:11.5}", r.0, r.1, r.2);
        }
        let (alone, n4, n8) = (rows[0], rows[1], rows[2]);
        // The row's 3% from N 8 (32 chordwise vortices).
        assert!((n8.0 - 1.0).abs() < 0.03, "{xh}: effectiveness {}", n8.0);
        assert!((n8.2 - 1.0).abs() < 0.03, "{xh}: cm_delta {}", n8.2);
        // Effectiveness short (first-order hinge error), image-independent.
        assert!(n8.0 < 0.99 && n8.0 > 0.97, "{xh}: effectiveness {}", n8.0);
        assert!(
            (n8.0 / n4.0 - 1.0).abs() < 1e-3,
            "{xh}: {} vs {}",
            n4.0,
            n8.0
        );
        // Raw dcl/ddelta keeps cl_alpha's 0.25/N gap.
        let gap = (n8.1 / n8.0 - 1.0) * 8.0;
        assert!((-0.27..-0.23).contains(&gap), "{xh}: dcl/dd gap x N {gap}");
        assert!(n8.1 < 0.96, "{xh}: dcl/dd {}", n8.1);
        // Alone the section's moment is 9-10% short.
        assert!(
            (0.88..0.92).contains(&alone.2),
            "{xh}: cm alone {}",
            alone.2
        );
    }
}

/// 64 chordwise vortices (1088 vortices): Richardson limit of the
/// effectiveness and cm_delta within 0.6%.
#[cfg(feature = "theory-slow")]
#[test]
fn flap_between_walls_refined() {
    for xh in HINGES {
        let (e32, _, _) = flap(xh, 8, 32);
        let (e64, _, m64) = flap(xh, 8, 64);
        let rich = 2.0 * e64 - e32;
        println!("hinge {xh}: eff 32 {e32:.5} 64 {e64:.5} Richardson {rich:.5}, cm {m64:.5}");
        assert!(e64 > e32 && e64 < 1.0, "{xh}: {e32} {e64}");
        assert!((rich - 1.0).abs() < 0.006, "{xh}: Richardson {rich}");
        assert!((m64 - 1.0).abs() < 0.006, "{xh}: cm_delta {m64}");
    }
}
