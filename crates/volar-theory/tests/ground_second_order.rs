//! T2040: the second-order lift and moment of a wing in ground effect
//! over a range of α.
//!
//! The flat rectangular AR 8 half wing of T2038 (span 2, 8 chordwise
//! vortices, 24 strips per side, moments about the quarter chord) at
//! h/c = 0.25 and 1 over AVL's ground plane. `CL_α`, `CL_αα`, `Cm_α` and
//! `Cm_αα` from α = ±0.005 (odd and even parts), then CL and Cm at α =
//! 0.02 to 0.15 against the quadratic `CL_α α + CL_αα α²`.
//!
//! Theory: the 2D plate over the ground
//! (`analytic::ground_flat_plate_2d`) and its second-order lift and
//! moment (`analytic::ground_flat_plate_2d_second_order`, new): each
//! vortex's extra force `2 Γ_i u_i` from the images' slowing `u_i` acts
//! at its own station.
//!
//! Findings:
//! - `CL_αα / CL_α²` is within 2% of the plate's at h/c = 0.25 and 16%
//!   below it at h/c = 1, where the trailing images weigh more.
//! - The quadratic holds within 0.2% of the lift up to α = 0.1 at
//!   h/c = 0.25 and 0.3% at h/c = 1 (0.35% and 0.65% at α = 0.15). The
//!   second-order part reaches 10% of the lift at α ≈ 0.105 at
//!   h/c = 0.25; at h/c = 1 it is only 2.5% at α = 0.15.
//! - The second-order load acts within 0.01 c of the quarter chord
//!   (0.004 c behind it at h/c = 0.25, where the plate's is 0.009 c
//!   behind), so `Cm_αα` about c/4 is small: the α² term takes lift close
//!   to c/4. At h/c = 0.25, where the linear load's centre is at 0.28 c,
//!   this moves the whole load's centre slightly aft as α grows (T2032:
//!   0.2794 c at α = 0.001, 0.2803 c at 0.05).

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{ground_flat_plate_2d, ground_flat_plate_2d_second_order};

const AR: f64 = 8.0;

/// `(CL, Cm about c/4)` at `alpha`, ground `h` below the wing.
fn run(h: f64, alpha: f64) -> (f64, f64) {
    let c = 2.0 / AR;
    let text = format!(
        "W\n0.0\n1 1 {}\n{} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n8 1.0 24 -2.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 1.0 0.0 {c} 0.0\n",
        -h,
        2.0 * c,
        0.25 * c
    );
    let f = parse_avl(&text).unwrap();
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
    let l = solve(&f, &mesh, &op, &[]).unwrap().totals.loads;
    (l.cl, l.cm.y)
}

#[test]
fn second_order_ground_lift_over_alpha() {
    for (hc, ratio_band, fit_tol) in [(0.25, (0.97, 1.03), 0.002), (1.0, (0.8, 0.88), 0.003)] {
        let h = hc * 2.0 / AR;
        let e = 0.005;
        let (p, m) = (run(h, e), run(h, -e));
        let (a, b) = ((p.0 - m.0) / (2.0 * e), (p.0 + m.0) / (2.0 * e * e));
        let mb = (p.1 + m.1) / (2.0 * e * e);
        let (cla, _, _) = ground_flat_plate_2d(hc, 8);
        let (c2, m2) = ground_flat_plate_2d_second_order(hc, 8);
        let q = (b / (a * a)) / (c2 / (cla * cla));
        println!(
            "h/c {hc}: CL_a {a:.4} CL_aa {b:.4} Cm_aa {mb:.5}; CL_aa/CL_a^2 over 2D {q:.4}; \
             second-order centre {:.4} c from c/4 (2D {:.4})",
            -mb / b,
            -m2 / c2
        );
        assert!(b < 0.0, "{b}");
        assert!(q > ratio_band.0 && q < ratio_band.1, "{q}");
        assert!((mb / b).abs() < 0.01 && (m2 / c2).abs() < 0.01, "{mb} {m2}");
        let mut last = 0.0;
        for al in [0.02, 0.05, 0.1, 0.15] {
            let (cl, _) = run(h, al);
            let err = cl / (a * al + b * al * al) - 1.0;
            let share = b * al / a;
            println!(
                "  alpha {al}: CL {cl:.5}, quadratic error {err:.5}, second-order share {share:.4}"
            );
            assert!(err < 0.0 && err.abs() > last, "{err} {last}");
            last = err.abs();
            if al <= 0.1 {
                assert!(err.abs() < fit_tol, "{err}");
            } else {
                assert!(err.abs() < 2.5 * fit_tol, "{err}");
            }
        }
        // Where the second-order part reaches 10% of the lift.
        let a10 = 0.1 * a / -b;
        println!("  10% at alpha {a10:.4}");
        if hc < 0.5 {
            assert!(a10 > 0.1 && a10 < 0.11, "{a10}");
        } else {
            assert!(a10 > 0.5, "{a10}");
        }
    }
}
