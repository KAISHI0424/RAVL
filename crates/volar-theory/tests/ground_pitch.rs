//! T455: ground effect on the pitch derivatives of a flat rectangular
//! wing (AR 6, the wing of T417) through AVL's `IZsym = 1` image plane,
//! at h/b 0.05 to 4 above the ground, reference point at the quarter
//! chord.
//!
//! Findings (lattice, mesh-converged to 1e-4):
//! - `CL_α` rises (×1.58 at h/b 0.05, ×1.25 at 0.1, ×1.07 at 0.25,
//!   ×1.025 at 0.5); against Helmbold's slope at Wieselsberger's
//!   effective aspect ratio AR/(1 − σ) (T417's σ) within 5% at h/b 0.25
//!   and 0.5. Far from the ground the excess falls as `(b/h)²` (the
//!   image of the trailing vortices): ×3.9 from h/b 1 to 2, ×4.0 from 2
//!   to 4.
//! - The aerodynamic centre moves aft as the ground nears (from 1.1% c
//!   ahead of the quarter chord in free air to 2.2% c behind it at
//!   h/b 0.05): ground effect stabilises.
//! - `Cm_q` grows (more damping: ×1.35 at h/b 0.05, ×1.11 at 0.1, +1.6%
//!   at 0.25, +0.23% at 0.5) and returns to free air much faster than
//!   `CL_α` (+0.013% at h/b 1, then within 1e-4, a hair under the free
//!   value): it comes from the chordwise curvature of the flow, which
//!   only the near image sees.
//! - `CL_q/CL_α` (1.022 in free air, the T446 value) falls to 0.957 at
//!   h/b 0.05.

use std::path::Path;

use volar_aero::{
    OperatingPoint, force_derivatives, moment_derivatives, references, solve, stability_rates,
    vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::helmbold_lift_slope;

const AR: f64 = 6.0;
const HEIGHTS: [f64; 7] = [0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 4.0];

/// Half wing (y symmetry) of span 2, chord 2/AR, untwisted, `h` above
/// the plane z = −h (`izsym` 1) or in free air (`izsym` 0).
fn wing(izsym: i32, h: f64) -> String {
    let c = 2.0 / AR;
    format!(
        "W\n0.0\n1 {izsym} {zsym}\n{} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n8 1.0 16 -2.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 1.0 0.0 {c} 0.0\n",
        2.0 * c,
        c / 4.0,
        zsym = -h
    )
}

/// `(CL_α, CL_q, Cm_α, Cm_q)` at α = 0.
fn derivatives(text: &str) -> (f64, f64, f64, f64) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, 0.0, -1.0);
    let refs = references(&f.header);
    let v = vinfab(0.0, 0.0);
    let fd = force_derivatives(&s.totals, &v, &rates, refs);
    let md = moment_derivatives(&s.totals, &v, &rates, 0.0, -1.0, refs);
    (fd.cl.alpha, fd.cl.q, md.cm.alpha, md.cm.q)
}

/// Wieselsberger's induced-drag factor 1 − σ (T417; small h/b).
fn sigma(hb: f64) -> f64 {
    (1.0 - 1.32 * hb) / (1.05 + 7.4 * hb)
}

#[test]
fn ground_effect_on_pitch_derivatives() {
    let (a0, q0, ma0, mq0) = derivatives(&wing(0, 0.0));
    assert!(
        (q0 / a0 - 1.0224).abs() < 1e-3,
        "free air CL_q/CL_α {}",
        q0 / a0
    );
    let free_ac = -ma0 / a0;
    let mut rows = Vec::new();
    for h in HEIGHTS {
        // Span 2: h/b = h/2.
        let (a, q, ma, mq) = derivatives(&wing(1, 2.0 * h));
        rows.push((h, a / a0, mq / mq0, -ma / a, q / a));
    }
    // Monotone towards free air: lift slope and damping fall, the
    // aerodynamic centre moves forward, CL_q/CL_α rises.
    for w in rows.windows(2) {
        let ((h1, a1, m1, x1, r1), (h2, a2, m2, x2, r2)) = (w[0], w[1]);
        assert!(a1 > a2 && a2 > 1.0, "{h1} {h2}: CL_α {a1} {a2}");
        if h2 <= 1.0 {
            assert!(m1 > m2, "{h1} {h2}: Cm_q {m1} {m2}");
        }
        assert!(x1 > x2 && x2 > free_ac, "{h1} {h2}: x_ac {x1} {x2}");
        assert!(
            r1 < r2 && r2 < q0 / a0 + 1e-4,
            "{h1} {h2}: CL_q/CL_α {r1} {r2}"
        );
    }
    // Close to the ground.
    let (_, a, m, x, r) = rows[0];
    assert!(
        (a - 1.5796).abs() < 2e-3 && (m - 1.3451).abs() < 2e-3,
        "{a} {m}"
    );
    assert!(
        (x - 0.0217).abs() < 5e-4 && (r - 0.9565).abs() < 1e-3,
        "{x} {r}"
    );
    // Image-wing lift slope within 5% at h/b 0.25 and 0.5.
    for &(h, a, ..) in &rows[2..4] {
        let est = helmbold_lift_slope(AR / (1.0 - sigma(h)), 1.0) / helmbold_lift_slope(AR, 1.0);
        assert!((a / est - 1.0).abs() < 0.05, "h/b {h}: {a} against {est}");
    }
    // Far field: the lift-slope excess falls as (b/h)², Cm_q's faster.
    let excess = |k: usize| rows[k].1 - 1.0;
    let fall = excess(5) / excess(6);
    assert!(fall > 3.6 && fall < 4.1, "{fall}");
    assert!(rows[3].2 - 1.0 > 2e-3, "{rows:?}");
    for &(h, _, m, ..) in &rows[5..] {
        assert!((m - 1.0).abs() < 1e-4, "h/b {h}: Cm_q {m}");
    }
}
