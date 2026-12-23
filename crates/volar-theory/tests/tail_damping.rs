//! T445: the horizontal tail's share of the pitch damping against
//! Etkin's tail-volume estimate (Etkin & Reid, *Dynamics of Flight*,
//! sec. 5.5: `ΔCm_q = −2 a_t V_H l_t/c`, per `q̂ = q c/2V`, with `a_t`
//! the tail's lift slope on its own area and `V_H = S_t l_t/(S c)`).
//!
//! A rectangular wing (AR 6, span 2, chord `c`) and a rectangular tail
//! (AR 5.3, chord 0.45 c) at tail arms `l_t/c = 3, 4, 5` (wing quarter
//! chord, the reference point, to the tail's quarter chord), 0.3 and 0.6
//! wing chords above the wing plane. `ΔCm_q` is the wing and tail's
//! `Cm_q` minus the wing's alone; `a_t` is the isolated tail's.
//!
//! Findings:
//! - The lattice is 0.6% to 1.4% above the estimate (0.3 c: 1.0064 to
//!   1.0076; 0.6 c: 1.0113 to 1.0140), converged to 0.2% between 32 and
//!   64 strips per half wing. The excess is the tail's own damping about
//!   its quarter chord less the downwash from the wing's own `CL_q`
//!   load, which falls with height; it does not shrink steadily with the
//!   arm (0.3 c: 1.0064, 1.0076, 1.0073), so the row's "improving with
//!   the tail arm" is not what the lattice shows.
//! - With the tail in the wing plane the trailing legs of the wing pass
//!   through the tail's strips and the result depends on the mesh (1.013
//!   at 32 strips, 0.935 at 64; arm 3), so that case is left out.

use std::path::Path;

use volar_aero::{
    OperatingPoint, force_derivatives, moment_derivatives, references, solve, stability_rates,
    vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const AR: f64 = 6.0;
/// Wing chord (span 2).
const C: f64 = 2.0 / AR;
const TAIL_CHORD: f64 = 0.15;
const TAIL_SEMISPAN: f64 = 0.4;

/// Wing (leading edge on x = 0, `strips` per half) and/or tail (leading
/// edge at `xt`, height `h`); reference point at the wing's quarter chord.
fn file(xt: f64, h: f64, wing: bool, tail: bool, strips: u32) -> String {
    let mut s = format!(
        "T\n0.0\n0 0 0.0\n{} {C} 2.0\n{} 0.0 0.0\n",
        2.0 * C,
        C / 4.0
    );
    if wing {
        s += &format!(
            "SURFACE\nWing\n4 1.0 {strips} 1.0\nYDUPLICATE\n0.0\n\
             SECTION\n0.0 0.0 0.0 {C} 0.0\nSECTION\n0.0 1.0 0.0 {C} 0.0\n"
        );
    }
    if tail {
        s += &format!(
            "SURFACE\nTail\n6 1.0 12 1.0\nYDUPLICATE\n0.0\n\
             SECTION\n{xt} 0.0 {h} {TAIL_CHORD} 0.0\nSECTION\n{xt} {TAIL_SEMISPAN} {h} {TAIL_CHORD} 0.0\n"
        );
    }
    s
}

/// `(CL_α, Cm_q)` from one solve at α = 0.
fn derivatives(text: &str) -> (f64, f64) {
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
    (fd.cl.alpha, md.cm.q)
}

/// Lattice `ΔCm_q` over Etkin's estimate for each (height, arm).
fn ratios(strips: u32, heights: &[f64], arms: &[f64]) -> Vec<f64> {
    let s_w = 2.0 * C;
    let s_t = 2.0 * TAIL_SEMISPAN * TAIL_CHORD;
    let tail_le = |arm: f64| C / 4.0 + arm * C - TAIL_CHORD / 4.0;
    let (_, wing_cmq) = derivatives(&file(0.0, 0.0, true, false, strips));
    let (tail_cla, _) = derivatives(&file(0.0, 0.0, false, true, strips));
    let a_t = tail_cla * s_w / s_t;
    let mut out = Vec::new();
    for &h in heights {
        for &arm in arms {
            let (_, cmq) = derivatives(&file(tail_le(arm), h * C, true, true, strips));
            let v_h = s_t * arm * C / (s_w * C);
            out.push((cmq - wing_cmq) / (-2.0 * a_t * v_h * arm));
        }
    }
    out
}

#[test]
fn tail_pitch_damping_against_tail_volume_estimate() {
    let r = ratios(32, &[0.3, 0.6], &[3.0, 4.0, 5.0]);
    // 0.3 c: 1.0064, 1.0076, 1.0073; 0.6 c: 1.0140, 1.0128, 1.0113.
    for (k, &x) in r.iter().enumerate() {
        let (lo, hi) = if k < 3 {
            (1.005, 1.009)
        } else {
            (1.010, 1.015)
        };
        assert!(x > lo && x < hi, "case {k}: ratio {x}");
    }
    // Higher tails see less of the wing's CL_q downwash.
    for (low, high) in r[..3].iter().zip(&r[3..]) {
        assert!(high > low, "{r:?}");
    }
}

/// The ratios converge with the wing's strips (32 against 64).
#[cfg(feature = "theory-slow")]
#[test]
fn tail_damping_ratio_converges_with_wing_strips() {
    let coarse = ratios(32, &[0.3, 0.6], &[3.0, 5.0]);
    let fine = ratios(64, &[0.3, 0.6], &[3.0, 5.0]);
    for (a, b) in coarse.iter().zip(&fine) {
        assert!((a - b).abs() < 2e-3, "{coarse:?} {fine:?}");
    }
}
