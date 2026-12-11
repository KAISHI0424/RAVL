//! T421: yaw damping `Cnr` (ST, DERMATS; per `rb/2V`) of the T419 wing
//! (flat, rectangular, AR 6, span 2, chord 1/3) with and without a flat
//! vertical fin, against the fin estimate `Cnr_fin = −2 a_v V_V l_v / b`
//! (Etkin and Reid, *Dynamics of Flight*, chapter 5), `a_v` from Helmbold at
//! the fin's geometric aspect ratio (see T419).
//!
//! Findings (6 chordwise vortices, 16 wing and 10 fin strips, α = 0.05):
//! - The flat wing alone damps yaw only through its lift: `Cnr` is exactly
//!   0 at α = 0 and quadratic in `CL` (`Cnr / CL² = −0.0190` to 0.1% from
//!   α = 0.02 to 0.1, about −0.35 `CDi`).
//! - The fin's share (fin on minus fin off) is 9% to 23% above the simple
//!   estimate, more at short arms: yaw rate makes the sidewash vary along
//!   the fin chord, which acts like camber, so the fin's angle is the one at
//!   its three-quarter chord (Pistolesi), an arm of `l_v + c_v/2`. With
//!   that arm, and the lattice's own fin `Cnb` in place of `a_v V_V`, the
//!   fin's share is within 4%.

use std::path::Path;

use ravl_aero::{OperatingPoint, moment_derivatives, references, solve, stability_rates, vinfab};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::parse_avl;
use ravl_theory::analytic::helmbold_lift_slope;

const CHORD: f64 = 1.0 / 3.0;
const SREF: f64 = 2.0 / 3.0;
const BREF: f64 = 2.0;
const XREF: f64 = CHORD / 4.0;
const FIN_CHORD: f64 = 0.2;
const ARMS: [f64; 3] = [2.0 * CHORD, 3.0 * CHORD, 4.0 * CHORD];

/// As in T419: wing plus optional fin `(aspect ratio, chord, arm)`.
fn config(fin: Option<(f64, f64, f64)>) -> String {
    let mut t = format!(
        "W\n0.0\n0 0 0.0\n{SREF} {CHORD} {BREF}\n{XREF} 0.0 0.0\nSURFACE\nWing\n6 1.0 16 -2.0\n\
         YDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 {CHORD} 0.0\nSECTION\n0.0 1.0 0.0 {CHORD} 0.0\n"
    );
    if let Some((ar_v, c_v, l_v)) = fin {
        let x = XREF + l_v - c_v / 4.0;
        let h = ar_v * c_v;
        t += &format!(
            "SURFACE\nFin\n6 1.0 10 -2.0\nSECTION\n{x} 0.0 0.0 {c_v} 0.0\nSECTION\n{x} 0.0 {h} {c_v} 0.0\n"
        );
    }
    t
}

/// `(Cnr, Cnb, CL)` at angle of attack `alpha`.
fn derivs(text: &str, alpha: f64) -> (f64, f64, f64) {
    let f = parse_avl(text).unwrap();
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
    let rates = stability_rates(Vec3::ZERO, alpha, -1.0);
    let md = moment_derivatives(
        &s.totals,
        &vinfab(alpha, 0.0),
        &rates,
        alpha,
        -1.0,
        references(&f.header),
    );
    (md.cn.r, md.cn.beta, s.totals.loads.cl)
}

#[test]
fn wing_alone_yaw_damping_is_quadratic_in_lift() {
    let (cnr0, _, _) = derivs(&config(None), 0.0);
    assert!(cnr0.abs() < 1e-15, "flat wing at alpha 0: {cnr0}");
    let per: Vec<f64> = [0.02, 0.05, 0.1]
        .iter()
        .map(|&a| {
            let (cnr, _, cl) = derivs(&config(None), a);
            assert!(cnr < 0.0, "alpha {a}: {cnr}");
            cnr / (cl * cl)
        })
        .collect();
    for p in &per {
        assert!((p / per[0] - 1.0).abs() < 1e-3, "{per:?}");
    }
    assert!((per[0] + 0.019).abs() < 1e-3, "{per:?}");
}

#[test]
fn fin_yaw_damping_against_tail_estimate() {
    let alpha = 0.05;
    let (off_r, off_b, _) = derivs(&config(None), alpha);
    for ar_v in [1.0, 1.5, 2.0] {
        let mut last = f64::INFINITY;
        for l_v in ARMS {
            let (on_r, on_b, _) = derivs(&config(Some((ar_v, FIN_CHORD, l_v))), alpha);
            let fin_r = on_r - off_r;
            let s_v = ar_v * FIN_CHORD * FIN_CHORD;
            let vv = s_v * l_v / (SREF * BREF);
            let simple = -2.0 * helmbold_lift_slope(ar_v, 1.0) * vv * l_v / BREF;
            let ratio = fin_r / simple;
            assert!(ratio > 1.05 && ratio < 1.25, "ARv {ar_v} lv {l_v}: {ratio}");
            assert!(
                ratio < last,
                "the excess falls with the arm: {ratio} after {last}"
            );
            last = ratio;
            // Three-quarter-chord arm and the lattice's own fin Cnb.
            let refined = -2.0 * (on_b - off_b) * (l_v + FIN_CHORD / 2.0) / BREF;
            let r2 = fin_r / refined;
            assert!((r2 - 1.0).abs() < 0.04, "ARv {ar_v} lv {l_v}: {r2}");
        }
    }
}
