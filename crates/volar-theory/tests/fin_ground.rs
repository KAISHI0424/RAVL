//! T2104: sideslip derivatives of a wing-fin pair near the ground.
//!
//! A flat rectangular AR 8 wing (span 2, chord 0.25, both halves) and a
//! vertical fin (chord 0.2, height 0.3: aspect ratio 1.5 on its own) whose
//! quarter chord is 4.2 wing chords behind the wing's and whose root
//! lies in the wing's plane, all in one `COMPONENT`, over AVL's ground
//! plane (`IZsym` 1) at wing h/c 0.25 and 1 and in free air. `CY_β` and
//! `Cn_β` (α = 0, β = ±0.01, about the wing's quarter chord) of the pair,
//! of the fin alone and of the wing alone.
//!
//! Theory: a fin over the ground meets its mirror image root to root
//! across a gap `2h`; a discrete lifting line of the fin and its image
//! (the image carries the same circulation along z, so the pair is a
//! wing of span `2(h + h_f)` with a gap of `2h` and a load only on the
//! fin; `a0 = 2π`) gives the fin's ground gain, tending to a fin of
//! twice the aspect ratio as `h → 0`.
//!
//! Findings:
//! - The wing, three chords ahead of the fin and flat, adds nothing to
//!   the sideslip derivatives at α = 0: the pair equals the sum of its
//!   parts to 0.02% in `CY_β` and `Cn_β` at every height (it is no end
//!   plate for a fin that far behind, unlike T434's tail at the root).
//! - The ground raises the fin's `CY_β` ×1.0471 at wing h/c 0.25 (the
//!   fin root 0.0625 above the ground, about a fifth of the fin height)
//!   and ×1.0093 at h/c 1. The fin with its image across the gap gives
//!   ×1.0465 and ×1.0105, within 0.06% and 0.12%; as a rise over free
//!   air within 1.3% and 13% (the row's 15% holds). At zero gap the
//!   image line is a fin of twice the aspect
//!   ratio (checked against the Fourier lifting line within 1%).

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::lifting_line_lift_slope;

const C_W: f64 = 0.25;
const C_F: f64 = 0.2;
const H_F: f64 = 0.3;
const X_F: f64 = 1.0;
const NC: usize = 8;

/// `(CY_β, Cn_β)` per radian (geometry-axis `cm.z`, sign as AVL prints
/// it) with the wing and/or the fin, ground `hc` wing chords below.
fn derivatives(hc: Option<f64>, wing: bool, fin: bool) -> (f64, f64) {
    let header = match hc {
        Some(h) => format!("0 1 {}", -h * C_W),
        None => "0 0 0.0".to_string(),
    };
    let w = format!(
        "SURFACE\nWing\n{NC} 0.0 24 -2.0\nCOMPONENT\n1\nYDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 {C_W} 0.0\nSECTION\n0.0 1.0 0.0 {C_W} 0.0\n"
    );
    let f = format!(
        "SURFACE\nFin\n{NC} 0.0 16 1.0\nCOMPONENT\n1\nSECTION\n{X_F} 0.0 0.0 {C_F} 0.0\nSECTION\n{X_F} 0.0 {H_F} {C_F} 0.0\n"
    );
    let text = format!(
        "WF\n0.0\n{header}\n{} {C_W} 2.0\n{} 0.0 0.0\n{}{}",
        2.0 * C_W,
        0.25 * C_W,
        if wing { w.as_str() } else { "" },
        if fin { f.as_str() } else { "" }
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
        let t = solve(&file, &mesh, &op, &[]).unwrap().totals.loads;
        (t.cy, t.cm.z)
    };
    let (p, m) = (at(0.01), at(-0.01));
    ((p.0 - m.0) / 0.02, (p.1 - m.1) / 0.02)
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

#[test]
fn wing_fin_sideslip_near_the_ground() {
    let (fy0, fn0) = derivatives(None, false, true);
    let free_line = fin_line(None, 200);
    println!("free air: fin alone CY_b {fy0:.5} Cn_b {fn0:.5}");
    assert!(
        (fy0 + 0.24250).abs() < 2e-5 && (fn0 + 0.11841).abs() < 2e-5,
        "{fy0} {fn0}"
    );
    // Zero gap: a fin of twice the aspect ratio.
    let touching = fin_line(Some(0.0), 200) / free_line;
    let want_touching = lifting_line_lift_slope(|_| 1.0, 2.0 * H_F / C_F, 60)
        / lifting_line_lift_slope(|_| 1.0, H_F / C_F, 60);
    println!("zero gap: image line {touching:.4}, Fourier lifting line {want_touching:.4}");
    assert!(
        (touching / want_touching - 1.0).abs() < 0.01,
        "{touching} {want_touching}"
    );
    // (h/c, fin ground gain AVL, image line)
    let want = [
        (Some(0.25), 1.0 + 0.0471, 1.0465),
        (Some(1.0), 1.0093, 1.0105),
        (None, 1.0, 1.0),
    ];
    for (hc, w_gain, w_model) in want {
        let (py, pn) = derivatives(hc, true, true);
        let (wy, wn) = derivatives(hc, true, false);
        let (fy, fnn) = derivatives(hc, false, true);
        let model = hc.map_or(1.0, |h| fin_line(Some(h * C_W), 200) / free_line);
        println!(
            "h/c {hc:?}: CY_b pair {py:.5} parts {:.5}; Cn_b pair {pn:.5} parts {:.5}; fin ground gain {:.4}, image line {model:.4}",
            wy + fy,
            wn + fnn,
            fy / fy0
        );
        assert!(
            (py / (wy + fy) - 1.0).abs() < 3e-4 && (pn / (wn + fnn) - 1.0).abs() < 3e-4,
            "{hc:?}"
        );
        assert!(
            (fy / fy0 - w_gain).abs() < 2e-4 && (model - w_model).abs() < 2e-4,
            "{hc:?}: {} {model}",
            fy / fy0
        );
        // The row: the image-fin model within 15% of the fin's ground gain
        // (as a gain over 1, it is within 0.2%).
        assert!(
            ((model - 1.0) - (fy / fy0 - 1.0)).abs() < 0.15 * (fy / fy0 - 1.0).abs().max(1e-3),
            "{hc:?}"
        );
    }
}
