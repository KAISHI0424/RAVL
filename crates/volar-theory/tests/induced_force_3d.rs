//! T491: the induced part of AVL's near-field force in 3D. A flat AR 6
//! rectangular wing (span 2, chord 1/3, 24 half-span strips, 4 chordwise
//! vortices) from α = 0.05 to 0.3 rad.
//!
//! Findings:
//! - The circulation of a flat wing is `A sin α` exactly (the right-hand
//!   side is the free stream's normal part, and there is no camber term
//!   `B cos α`): the Trefftz-plane CL over sin α is constant to 1e-12.
//! - The near-field CL falls below `A sin α` by a remainder that is cubic
//!   in α. It equals the Trefftz estimate `−CD_ff sin α` (the induced
//!   angle `CD_ff / CL_ff` times CL, tilted by α, because AVL's wake and
//!   so the induced force follow the body x axis) to a constant 3.7e-5 at
//!   every α (spread below 1e-9), far inside the row's 10%. The 3.7e-5 is
//!   the near-field drag sitting above the Trefftz drag on this mesh
//!   (T470's planform gap, below 1e-4 on rectangles). The remainder is
//!   cubic in sin α to 1e-13. This is the 3D form of T470's
//!   `CL_near = CL_ff − CD_ff sin α`; the remainder is 0.057% of CL at
//!   α = 0.05 and 2.0% at 0.3. A = 4.2139 per radian.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const WING: &str = "W\n0.0\n1 0 0.0\n0.6667 0.3333 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n\
4 1.0 24 1.0\nSECTION\n0.0 0.0 0.0 0.3333333333333333 0.0\n\
SECTION\n0.0 1.0 0.0 0.3333333333333333 0.0\n";

/// `(CL_near, CL_ff, CD_ff)` at `alpha` (radians).
fn loads(alpha: f64) -> (f64, f64, f64) {
    let f = parse_avl(WING).unwrap();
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
    (
        s.totals.loads.cl,
        s.far_field.value.cl,
        s.far_field.value.cd,
    )
}

const ALPHAS: [f64; 6] = [0.05, 0.1, 0.15, 0.2, 0.25, 0.3];

#[test]
fn flat_wing_circulation_is_a_sine() {
    let (_, cl0, _) = loads(ALPHAS[0]);
    let a = cl0 / ALPHAS[0].sin();
    for alpha in ALPHAS {
        let (_, clff, _) = loads(alpha);
        let rel = clff / (a * alpha.sin()) - 1.0;
        println!("alpha {alpha}: A {:.12} rel {rel:.2e}", clff / alpha.sin());
        assert!(rel.abs() < 1e-12, "alpha {alpha}: {clff} vs A sin");
    }
    // A thin AR 6 wing: the lift slope is a bit below 2πAR/(AR+2).
    assert!((4.0..4.6).contains(&a), "A = {a}");
}

#[test]
fn near_field_remainder_is_the_trefftz_induced_angle() {
    let (_, cl0, _) = loads(ALPHAS[0]);
    let a = cl0 / ALPHAS[0].sin();
    let mut previous: Option<(f64, f64)> = None;
    let mut first: Option<f64> = None;
    for alpha in ALPHAS {
        let (cl, _, cdff) = loads(alpha);
        let remainder = cl - a * alpha.sin();
        let estimate = -cdff * alpha.sin();
        let rel = remainder / estimate - 1.0;
        println!(
            "alpha {alpha}: CL {cl:.9} remainder {remainder:.3e} ({:.3}% of CL) \
             estimate {estimate:.3e} rel {rel:.2e}",
            100.0 * remainder.abs() / cl
        );
        assert!(remainder < 0.0, "alpha {alpha}: {remainder}");
        // A constant 3.7e-5: the rectangle's near-field induced drag sits
        // that far above the Trefftz plane's on this mesh (T470's
        // planform gap, below 1e-4 on rectangles).
        assert!(
            (0.0..1e-4).contains(&rel),
            "alpha {alpha}: {remainder} vs {estimate}"
        );
        let r0 = *first.get_or_insert(rel);
        assert!((rel - r0).abs() < 1e-9, "alpha {alpha}: rel {rel} vs {r0}");
        // Cubic in sin α (CD_ff ~ CL² ~ sin² α).
        if let Some((s0, r0)) = previous {
            let k = (remainder / r0) / (alpha.sin() / s0).powi(3) - 1.0;
            assert!(k.abs() < 1e-12, "alpha {alpha}: not cubic, {k}");
        }
        previous = Some((alpha.sin(), remainder));
    }
}
