//! T2107: a lifting-surface estimate of the fin's ground gain.
//!
//! The fin of T2105 (chord 0.2, height 0.3: aspect ratio 1.5) with AVL's
//! ground plane 0, 0.05, 0.1, 0.25 and 0.5 fin heights below its root.
//! The image lifting line's gain (T2104) is turned into an effective
//! aspect ratio (the aspect ratio whose Fourier lifting-line slope is
//! that many times the fin's own, `analytic::lifting_line_lift_slope`),
//! and Helmbold's slope at it over Helmbold's at 1.5
//! (`analytic::helmbold_lift_slope`) is the estimate of AVL's gain.
//!
//! Findings:
//! - The Helmbold estimate is high at every gap: +2.9% standing on the
//!   ground (effective aspect ratio 2.98), +3.4% at a gap of 0.05 fin
//!   heights (the row's 3% fails there, recorded), +2.8% at 0.1, +1.7%
//!   at 0.25 and +1.0% at 0.5.
//! - The plain image lifting line is closer once there is a gap (1.2%,
//!   0.5%, 0.0% and 0.1% from AVL at 0.05 to 0.5) but 10.9% low at gap
//!   0. Helmbold's form only helps where the fin and its image join into
//!   one low-aspect-ratio surface; with a gap the line's own estimate of
//!   the image's small effect is better than lifting it onto Helmbold's
//!   curve, which overstates the rise of a low-aspect-ratio slope.

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{helmbold_lift_slope, lifting_line_lift_slope};

const C_W: f64 = 0.25;
const C_F: f64 = 0.2;
const H_F: f64 = 0.3;
const X_F: f64 = 1.0;
const NC: usize = 8;

/// The fin alone's `CY_β` per radian, ground `gap` fin heights below
/// its root (None: free air).
fn cy_beta(gap: Option<f64>) -> f64 {
    let header = match gap {
        Some(g) => format!("0 1 {}", -g * H_F),
        None => "0 0 0.0".to_string(),
    };
    let text = format!(
        "F\n0.0\n{header}\n{} {C_W} 2.0\n{} 0.0 0.0\n\
         SURFACE\nFin\n{NC} 0.0 16 1.0\nSECTION\n{X_F} 0.0 0.0 {C_F} 0.0\nSECTION\n{X_F} 0.0 {H_F} {C_F} 0.0\n",
        2.0 * C_W,
        0.25 * C_W,
    );
    let file = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&file, Path::new("."), false).unwrap();
    let at = |beta: f64| {
        let op = OperatingPoint {
            alpha: 0.0,
            beta,
            wrot: Vec3::ZERO,
            delcon: vec![],
            mach: 0.0,
            xyz_ref: file.header.xyz_ref,
            cdref: 0.0,
        };
        solve(&file, &mesh, &op, &[]).unwrap().totals.loads.cy
    };
    (at(0.01) - at(-0.01)) / 0.02
}

/// The fin's side force (per unit sideslip, arbitrary units) from a
/// discrete lifting line of `n` horseshoes on the fin, with its mirror
/// image across a ground `h` below the root (None: free air).
fn fin_line(h: Option<f64>, n: usize) -> f64 {
    let z0 = h.unwrap_or(0.0);
    let edges: Vec<f64> = (0..=n)
        .map(|k| z0 + H_F * (1.0 - (PI * k as f64 / n as f64).cos()) / 2.0)
        .collect();
    let mids: Vec<f64> = (0..n).map(|k| 0.5 * (edges[k] + edges[k + 1])).collect();
    let leg = |zc: f64, zl: f64| 1.0 / (zc - zl);
    let mut a = vec![vec![0.0; n + 1]; n];
    let half = PI * C_F; // a0 c/2
    for (i, row) in a.iter_mut().enumerate() {
        let zc = mids[i];
        for (j, cell) in row.iter_mut().take(n).enumerate() {
            let mut k = leg(zc, edges[j]) - leg(zc, edges[j + 1]);
            if h.is_some() {
                k += leg(zc, -edges[j + 1]) - leg(zc, -edges[j]);
            }
            *cell = half * k / (4.0 * PI);
        }
        row[i] += 1.0;
        row[n] = half;
    }
    let gamma = solve_dense(a);
    gamma
        .iter()
        .enumerate()
        .map(|(k, g)| g * (edges[k + 1] - edges[k]))
        .sum()
}

/// Gaussian elimination with partial pivoting on the augmented matrix.
fn solve_dense(mut a: Vec<Vec<f64>>) -> Vec<f64> {
    let n = a.len();
    for c in 0..n {
        let p = (c..n)
            .max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))
            .unwrap();
        a.swap(c, p);
        let pivot = a[c].clone();
        for row in a.iter_mut().skip(c + 1) {
            let f = row[c] / pivot[c];
            for (x, y) in row.iter_mut().zip(&pivot).skip(c) {
                *x -= f * y;
            }
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|j| a[i][j] * x[j]).sum();
        x[i] = (a[i][n] - s) / a[i][i];
    }
    x
}

/// The aspect ratio whose lifting-line slope is `gain` times the fin's.
fn effective_ar(gain: f64) -> f64 {
    let own = lifting_line_lift_slope(|_| 1.0, H_F / C_F, 60);
    let (mut lo, mut hi) = (H_F / C_F, 4.0 * H_F / C_F);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if lifting_line_lift_slope(|_| 1.0, mid, 60) / own < gain {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

#[test]
fn fin_ground_gain_from_an_effective_aspect_ratio() {
    let free = cy_beta(None);
    let free_line = fin_line(None, 200);
    let own = helmbold_lift_slope(H_F / C_F, 1.0);
    // (gap, AVL gain, image line, effective AR, Helmbold estimate)
    let want = [
        (0.0, 1.5558, 1.3866, 2.9841, 1.6008),
        (0.05, 1.1240, 1.1102, 1.8241, 1.1626),
        (0.1, 1.0835, 1.0776, 1.7220, 1.1136),
        (0.25, 1.0397, 1.0398, 1.6105, 1.0577),
        (0.5, 1.0184, 1.0198, 1.5540, 1.0285),
    ];
    for (gap, w_gain, w_line, w_ar, w_est) in want {
        let gain = cy_beta(Some(gap)) / free;
        let line = fin_line(Some(gap * H_F), 200) / free_line;
        let ar = effective_ar(line);
        let est = helmbold_lift_slope(ar, 1.0) / own;
        println!(
            "gap {gap}: AVL gain {gain:.4}, image line {line:.4}, effective AR {ar:.4}, Helmbold estimate {est:.4} ({:+.2}%)",
            (est / gain - 1.0) * 100.0
        );
        let got = [gain, line, ar, est];
        for (g, w) in got.iter().zip([w_gain, w_line, w_ar, w_est]) {
            assert!((g - w).abs() < 2e-4, "{gap}: {got:?}");
        }
        // Helmbold high everywhere, by under 3.5% (measured).
        assert!(est > gain && est / gain - 1.0 < 0.035, "{gap}");
    }
}
