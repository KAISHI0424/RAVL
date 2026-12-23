//! Spacing checks (theory plan G2): AVL's vortex spacings against their
//! analytic definitions, and the chordwise spacing against thin-airfoil
//! theory for a flat plate.
//!
//! AVL's documentation (lines 1076 to 1115) defines the spacing parameter:
//! 0 or ±3 equal, ±1 cosine, 2 sine (packed at the start), -2 minus sine
//! (packed at the end), blended in between, and says -sine from root to tip
//! "is equivalent to a cosine distribution across the whole span".

use std::f64::consts::PI;

use volar_geom::spacing::{cspacer, spacer};
use volar_theory::analytic::point_vortex_velocity;

/// AVL's `SPACER` uses pi truncated to 3.1415926535 (`sgutil.f`).
#[allow(clippy::approx_constant)] // deliberately AVL's truncated value
const AVL_PI: f64 = 3.1415926535;

fn frac(k: usize, n: usize) -> f64 {
    k as f64 / (n - 1) as f64
}

/// The analytic node positions for the integer spacing parameters, with a
/// given value of pi.
fn analytic(n: usize, p: i32, pi: f64) -> Vec<f64> {
    (0..n)
        .map(|k| {
            let f = frac(k, n);
            match p {
                0 | 3 | -3 => f,
                1 | -1 => 0.5 * (1.0 - (pi * f).cos()),
                2 => 1.0 - (0.5 * pi * f).cos(),
                -2 => (0.5 * pi * f).sin(),
                _ => unreachable!(),
            }
        })
        .collect()
}

#[test]
fn spacer_integer_parameters_are_the_documented_distributions() {
    for n in [2, 3, 5, 10, 33, 100] {
        for p in [-3, -2, -1, 0, 1, 2, 3] {
            let got = spacer(n, f64::from(p));
            // Same formula with AVL's pi: equal to round-off.
            let avl = analytic(n, p, AVL_PI);
            // True pi: off only by AVL's truncation, 9e-11 in pi.
            let exact = analytic(n, p, PI);
            for k in 0..n {
                assert!(
                    (got[k] - avl[k]).abs() <= 2e-16,
                    "n {n}, p {p}, k {k}: {:e} vs {:e}",
                    got[k],
                    avl[k]
                );
                assert!(
                    (got[k] - exact[k]).abs() <= 1e-10,
                    "n {n}, p {p}, k {k}: {:e} vs exact {:e}",
                    got[k],
                    exact[k]
                );
            }
            assert_eq!(got[0], 0.0);
        }
    }
}

#[test]
fn spacer_blends_linearly_between_integer_parameters() {
    let n = 17;
    for lo in [-3, -2, -1, 0, 1, 2] {
        for w in [0.1, 0.25, 0.5, 0.9] {
            let p = f64::from(lo) + w;
            // Blends go between neighbours of the same sign: the sign of p
            // picks sine or minus sine, so (-1, 0) blends -1 and 0.
            let (a, b) = (analytic(n, lo, AVL_PI), analytic(n, lo + 1, AVL_PI));
            let (a, b, wb) = if p < 0.0 {
                // |p| between |lo + 1| and |lo|: weight of |lo| is |p| - |lo + 1|.
                let wa = p.abs() - f64::from((lo + 1).abs());
                (a, b, 1.0 - wa)
            } else {
                (a, b, w)
            };
            let got = spacer(n, p);
            for k in 0..n {
                let want = (1.0 - wb) * a[k] + wb * b[k];
                assert!(
                    (got[k] - want).abs() <= 1e-15,
                    "p {p}, k {k}: {} vs {want}",
                    got[k]
                );
            }
        }
    }
}

#[test]
fn sine_packs_at_the_start_and_minus_sine_at_the_end() {
    let n = 12;
    let gaps = |x: &[f64]| x.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>();
    let s = gaps(&spacer(n, 2.0));
    let m = gaps(&spacer(n, -2.0));
    assert!(s.windows(2).all(|w| w[1] > w[0]), "sine gaps grow: {s:?}");
    assert!(
        m.windows(2).all(|w| w[1] < w[0]),
        "minus-sine gaps shrink: {m:?}"
    );
}

/// AVL's documentation: -sine from root to tip "is equivalent to a cosine
/// distribution across the whole span". Mirrored about the root, n minus-sine
/// points are the 2n - 1 cosine points on [-1, 1].
#[test]
fn minus_sine_on_a_half_span_is_cosine_on_the_whole_span() {
    for n in [2, 4, 9, 30] {
        let half = spacer(n, -2.0);
        let full = spacer(2 * n - 1, 1.0);
        for k in 0..n {
            // Cosine node n - 1 + k on [0, 1], mapped to [-1, 1].
            let y = 2.0 * full[n - 1 + k] - 1.0;
            // Not to round-off: AVL's truncated pi leaves the cosine nodes
            // 4.5e-11 off symmetric (cos(AVL_PI / 2) = 4.5e-11).
            assert!(
                (half[k] - y).abs() <= 1e-10,
                "n {n}, k {k}: {} vs {y}",
                half[k]
            );
        }
    }
}

#[test]
fn cspacer_uniform_puts_vortex_and_control_points_at_quarter_and_three_quarter() {
    for n in [1, 2, 7, 50] {
        let s = cspacer(n, 0.0, 1.0);
        for i in 0..n {
            let x0 = i as f64 / n as f64;
            let d = 1.0 / n as f64;
            assert!((s.edges[i] - x0).abs() <= 1e-15);
            assert!((s.vortex[i] - (x0 + 0.25 * d)).abs() <= 1e-15);
            assert!((s.source[i] - (x0 + 0.5 * d)).abs() <= 1e-15);
            assert!((s.control[i] - (x0 + 0.75 * d)).abs() <= 1e-15);
        }
        assert_eq!(s.edges[n], 1.0);
    }
}

#[test]
fn cspacer_cosine_points_are_equally_spaced_in_angle() {
    // x = (1 - cos t) / 2: each panel spans 4 equal steps of
    // dt = pi / (4n + 2); the vortex is 1 step in, the control point 3.
    for n in [1, 3, 10, 40] {
        let s = cspacer(n, 1.0, 1.0);
        let dt = PI / (4 * n + 2) as f64;
        let angle = |x: f64| (1.0 - 2.0 * x).acos();
        for i in 0..n {
            let t0 = (4 * i + 1) as f64 * dt;
            assert!(
                (angle(s.vortex[i]) - (t0 + dt)).abs() <= 1e-12,
                "n {n} i {i}"
            );
            assert!(
                (angle(s.control[i]) - (t0 + 3.0 * dt)).abs() <= 1e-12,
                "n {n} i {i}"
            );
        }
    }
}

/// Solve a small dense system by Gaussian elimination with partial pivoting.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n)
            .max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))
            .unwrap();
        a.swap(c, p);
        b.swap(c, p);
        let bc = b[c];
        let (top, rest) = a.split_at_mut(c + 1);
        let pivot = &top[c];
        for (row, br) in rest.iter_mut().zip(b[c + 1..].iter_mut()) {
            let f = row[c] / pivot[c];
            for (x, p) in row[c..].iter_mut().zip(&pivot[c..]) {
                *x -= f * p;
            }
            *br -= f * bc;
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let s: f64 = (r + 1..n).map(|k| a[r][k] * x[k]).sum();
        x[r] = (b[r] - s) / a[r][r];
    }
    x
}

/// 2-D discrete-vortex flat plate of unit chord at angle alpha in unit
/// speed, with vortices and control points where `cspacer` puts them:
/// returns (cl, cm about the leading edge, nose up positive).
fn flat_plate(n: usize, cspace: f64, alpha: f64) -> (f64, f64) {
    let s = cspacer(n, cspace, 1.0);
    // Normal velocity at control point i from vortex j (plate along x,
    // clockwise circulation positive, as for lift with flow in +x):
    // w = point_vortex_velocity(-gamma, ...)[1].
    let a: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| point_vortex_velocity(-1.0, s.control[i] - s.vortex[j], 0.0)[1])
                .collect()
        })
        .collect();
    // Flow tangency: induced w cancels the freestream's -alpha... w + alpha = 0
    // in small-angle form, freestream normal component sin(alpha) ~ alpha.
    let g = solve(a, vec![-alpha; n]);
    // Kutta-Joukowski: lift per span = rho V gamma, cl = 2 sum(gamma).
    let cl = 2.0 * g.iter().sum::<f64>();
    let cm = -2.0 * g.iter().zip(&s.vortex).map(|(g, x)| g * x).sum::<f64>();
    (cl, cm)
}

/// Thin-airfoil theory for a flat plate (Anderson, Fundamentals of
/// Aerodynamics, 6th ed., section 4.7): cl = 2 pi alpha and
/// cm_le = -pi alpha / 2 (centre of pressure at the quarter chord). With
/// AVL's chordwise spacing the discrete-vortex plate gets the lift exactly
/// for any panel count and spacing, and the moment exactly for blends of
/// equal and cosine spacing; with sine spacing the moment converges as 1/n².
#[test]
fn flat_plate_with_avl_spacing_meets_thin_airfoil_theory() {
    let alpha = 0.05;
    let cl_theory = 2.0 * PI * alpha;
    let cm_theory = -PI * alpha / 2.0;
    for cspace in [0.0, 0.3, 0.5, 1.0, -1.0, 1.5, 2.0, -2.0, 2.5, 3.0] {
        let mut last_cm_err = f64::INFINITY;
        for n in [1, 2, 3, 5, 8, 13, 21, 34] {
            let (cl, cm) = flat_plate(n, cspace, alpha);
            assert!(
                (cl / cl_theory - 1.0).abs() <= 1e-12,
                "cspace {cspace}, n {n}: cl {cl} vs {cl_theory}"
            );
            let cm_err = (cm / cm_theory - 1.0).abs();
            let exact_moment = cspace.abs() <= 1.0 || cspace.abs() == 3.0;
            if exact_moment {
                assert!(
                    cm_err <= 1e-12,
                    "cspace {cspace}, n {n}: cm error {cm_err:e}"
                );
            } else {
                // Sine part: converges as 1/n² (pure sine: error n² about 0.24 to 0.30).
                assert!(
                    cm_err < last_cm_err,
                    "cspace {cspace}, n {n}: cm error {cm_err:e}"
                );
                assert!(
                    cm_err <= 0.35 / (n * n) as f64,
                    "cspace {cspace}, n {n}: cm error {cm_err:e}"
                );
                last_cm_err = cm_err;
            }
        }
    }
}
