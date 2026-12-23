//! T416: pitch damping and the neutral point of a wing plus tail. A
//! rectangular wing (AR 6, span 2, chord c) and a rectangular tail (AR
//! 5.3, chord 0.45 c) at tail arms `l_t/c` 3, 4, 5 (wing quarter chord,
//! the reference point, to the tail's quarter chord), 0.3 and 0.6 wing
//! chords above the wing plane, at α = 0.
//!
//! Estimates (Etkin & Reid, *Dynamics of Flight*, sections 2.3 and 5.5;
//! Nelson, *Flight Stability and Automatic Control*, section 2.4):
//! - `Cm_q ≈ −2 a_t V_H l_t/c`, `V_H = S_t l_t/(S c)`, with the tail's
//!   lifting-line slope `a_t` ([`lifting_line_lift_slope`]);
//! - `Xnp = (x_w a_w + a_t (S_t/S)(1 − dε/dα) x_t)/(a_w + a_t (S_t/S)(1 −
//!   dε/dα))` with `x_w = c/4`, `x_t` the tail's quarter chord, lifting-
//!   line slopes, and `dε/dα` the span-weighted lifting-line downwash at
//!   the tail (T433, [`lifting_line_downwash`]).
//!
//! Findings (8 chordwise vortices, 32 strips per half wing):
//! - Tail off, `Xnp` = 0.239 c, 1.1% of the chord ahead of c/4 (T424).
//! - `Cm_q` is 1.6% to 5.4% below Etkin's estimate (the row's 15% holds):
//!   lifting line overestimates the tail's slope by 8%, while the
//!   estimate leaves out the wing's own damping (−0.71, 2-5% of the
//!   total); the shortfall grows with the arm. With the lattice's tail
//!   slope plus the wing's own `Cm_q` the lattice is 0.6% to 1.4% above
//!   (the tail's own damping about its quarter chord, T445).
//! - `Xnp` is 1.2% to 2.3% of the chord ahead of the estimate (the row's
//!   5% holds), more for the lower tail; the higher tail moves it aft by
//!   0.017 to 0.027 c and damps 0.4-0.7% more.

use std::path::Path;

use volar_aero::{
    OperatingPoint, force_derivatives, moment_derivatives, references, solve, stability_rates,
    vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{lifting_line_downwash, lifting_line_lift_slope, lifting_line_load};

const AR: f64 = 6.0;
/// Wing chord (span 2).
const C: f64 = 2.0 / AR;
const TAIL_CHORD: f64 = 0.15;
const TAIL_SEMISPAN: f64 = 0.4;
const ARMS: [f64; 3] = [3.0, 4.0, 5.0];
const HEIGHTS: [f64; 2] = [0.3, 0.6];

fn file(xt: f64, h: f64, wing: bool, tail: bool) -> String {
    let mut s = format!(
        "T\n0.0\n0 0 0.0\n{} {C} 2.0\n{} 0.0 0.0\n",
        2.0 * C,
        C / 4.0
    );
    if wing {
        s += &format!(
            "SURFACE\nWing\n8 1.0 32 1.0\nYDUPLICATE\n0.0\n\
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

/// `(CL_α, Cm_α, Cm_q)` at α = 0, reference point at the wing's quarter chord.
fn derivatives(text: &str) -> (f64, f64, f64) {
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
    (fd.cl.alpha, md.cm.alpha, md.cm.q)
}

fn weighted_downwash(xt: f64, z: f64) -> f64 {
    let tail_ar = 2.0 * TAIL_SEMISPAN / TAIL_CHORD;
    let eps = |eta: f64| {
        let p = [
            (xt + TAIL_CHORD / 4.0 - C / 4.0) / 2.0,
            eta * TAIL_SEMISPAN / 2.0,
            z / 2.0,
        ];
        lifting_line_downwash(|_| 1.0, AR, p, 100, 401)
    };
    let (with, _) = lifting_line_load(|_| 1.0, tail_ar, eps, 40);
    let (alone, _) = lifting_line_load(|_| 1.0, tail_ar, |_| 1.0, 40);
    with / alone
}

#[test]
fn pitch_damping_and_neutral_point_against_estimates() {
    let s_w = 2.0 * C;
    let s_t = 2.0 * TAIL_SEMISPAN * TAIL_CHORD;
    let tail_ar = 2.0 * TAIL_SEMISPAN / TAIL_CHORD;
    // Tail off: the wing's own aerodynamic centre (T424: 0.238 c at AR 6).
    let (wing_cla, wing_cma, wing_cmq) = derivatives(&file(0.0, 0.0, true, false));
    let x_wing = 0.25 - wing_cma / wing_cla;
    println!("tail off: Xnp {x_wing:.4} c, Cm_q {wing_cmq:.4}");
    assert!((x_wing - 0.25).abs() < 0.02, "tail-off Xnp {x_wing}");
    assert!((0.235..0.242).contains(&x_wing), "tail-off Xnp {x_wing}");
    let a_w = lifting_line_lift_slope(|_| 1.0, AR, 60);
    let a_t = lifting_line_lift_slope(|_| 1.0, tail_ar, 60);
    let (tail_cla, _, _) = derivatives(&file(0.0, 0.0, false, true));
    let a_t_lattice = tail_cla * s_w / s_t;
    // Lifting line overestimates both slopes by about 0.5/AR.
    println!(
        "CL_a lattice/LL: wing {:.4}, tail {:.4}",
        wing_cla / a_w,
        a_t_lattice / a_t
    );
    assert!((0.91..0.94).contains(&(wing_cla / a_w)));
    assert!((0.91..0.94).contains(&(a_t_lattice / a_t)));
    println!("  h/c  l_t/c   Cmq/est   Cmq/(lattice a_t + wing)   Xnp/c   est/c   d(eps)/d(alpha)");
    let mut by_height = Vec::new();
    for h in HEIGHTS {
        for arm in ARMS {
            let xt = C / 4.0 + arm * C - TAIL_CHORD / 4.0;
            let (cla, cma, cmq) = derivatives(&file(xt, h * C, true, true));
            let xnp = 0.25 - cma / cla;
            let v_h = s_t * arm / s_w;
            let estimate = -2.0 * a_t * v_h * arm;
            let hybrid = -2.0 * a_t_lattice * v_h * arm + wing_cmq;
            let eps = weighted_downwash(xt, h * C);
            let k = a_t * s_t / s_w * (1.0 - eps);
            let x_est = (0.25 * a_w + k * (xt + TAIL_CHORD / 4.0) / C) / (a_w + k);
            println!(
                "{h:5} {arm:6} {:9.4} {:16.4} {:17.4} {x_est:7.4} {eps:9.4}",
                cmq / estimate,
                cmq / hybrid,
                xnp
            );
            // The row's bands: 15% (Cm_q) and 5% of the chord (Xnp).
            assert!((cmq / estimate - 1.0).abs() < 0.15, "{h} {arm}: Cm_q");
            assert!((xnp - x_est).abs() < 0.05, "{h} {arm}: Xnp");
            // Measured: Cm_q 1.6% to 5.4% below Etkin's estimate with the
            // lifting-line a_t; Xnp 1.2 to 2.3% of the chord ahead.
            assert!((0.94..0.99).contains(&(cmq / estimate)), "{h} {arm}");
            assert!((1.0..1.02).contains(&(cmq / hybrid)), "{h} {arm}");
            assert!((-0.025..-0.010).contains(&(xnp - x_est)), "{h} {arm}");
            by_height.push((cmq / estimate, xnp));
        }
    }
    // The higher tail sees less downwash: neutral point aft, more damping.
    for (low, high) in by_height[..3].iter().zip(&by_height[3..]) {
        assert!(high.0 > low.0 && high.1 > low.1, "{by_height:?}");
    }
}
