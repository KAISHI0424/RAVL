//! T2091: the tail downwash with AVL's own wing load.
//!
//! T2088's pair (flat AR 8 wing, AR 4 tail four wing chords behind at
//! the same height) and its horseshoe downwash model, but fed with AVL's
//! own wing circulation: each wing strip's `Γ = c cl/2` per radian
//! (`strips[j].cnc`, α ±1°, in the pair), one horseshoe per strip from
//! its left to its right edge on the quarter-chord line (mirrored to the
//! left half), with images of opposite circulation `2h` below over the
//! ground. The downwash at the tail's three-quarter chord line, sampled
//! midway between trailing legs, enters the tail's image lifting line
//! as in T2088. At h/c 0.25 and 1 and in free air.
//!
//! Findings:
//! - AVL's own wing load does not close T2088's gap, it widens it: with
//!   it the model gives `1 − dε/dα` 0.676 in free air, 0.849 at h/c 1
//!   and 0.952 at 0.25 (image lifting line load: 0.687, 0.864, 0.965;
//!   AVL 0.711, 0.892, 1.000), although the lattice wing's total
//!   circulation is the lower one in free air (its lift slope is below
//!   the lifting line's); its span shape, not compared here, must shed
//!   more of it inboard of the tail's span.
//! - So the wing's load is not the cause. What is left is how the
//!   downwash is felt in the tail's plane, through which the wing's
//!   wake sheet passes (T2092 lifts the tail off that plane).

use std::f64::consts::PI;
use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{ground_lifting_line, horseshoe_upwash, plate_flap_2d};

const C_W: f64 = 0.25;
const C_T: f64 = 0.2;
const B_T: f64 = 0.8;
const X_T: f64 = 1.0;
const NC: usize = 8;

/// The tail's lift slope (surface loads, central difference at α = ±1°)
/// with or without the wing, ground `hc` wing chords below, and the
/// wing strips' `(y_left, y_right, Γ per radian)`.
fn tail_slope(hc: Option<f64>, with_wing: bool) -> (f64, Vec<(f64, f64, f64)>) {
    let header = match hc {
        Some(h) => format!("1 1 {}", -h * C_W),
        None => "1 0 0.0".to_string(),
    };
    let wing = format!(
        "SURFACE\nWing\n{NC} 0.0 24 -2.0\nSECTION\n0.0 0.0 0.0 {C_W} 0.0\nSECTION\n0.0 1.0 0.0 {C_W} 0.0\n"
    );
    let text = format!(
        "WT\n0.0\n{header}\n{} {C_W} 2.0\n{} 0.0 0.0\n{}\
         SURFACE\nTail\n{NC} 0.0 12 -2.0\nSECTION\n{X_T} 0.0 0.0 {C_T} 0.0\nSECTION\n{X_T} {} 0.0 {C_T} 0.0\n",
        2.0 * C_W,
        0.25 * C_W,
        if with_wing { wing.as_str() } else { "" },
        B_T / 2.0
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let tail = usize::from(with_wing);
    let at = |a: f64| {
        let op = OperatingPoint {
            alpha: a.to_radians(),
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let s = solve(&f, &mesh, &op, &[]).unwrap();
        let cnc: Vec<f64> = s.strips.iter().map(|t| t.cnc).collect();
        (s.surfaces[tail].cl, cnc)
    };
    let ((p, pc), (m, mc)) = (at(1.0), at(-1.0));
    let d = 2f64.to_radians();
    let wing = if with_wing {
        (0..24)
            .map(|j| {
                let st = &mesh.strips[j];
                (st.le_left.y, st.le_right.y, (pc[j] - mc[j]) / d / 2.0)
            })
            .collect()
    } else {
        vec![]
    };
    ((p - m) / d, wing)
}

/// The 2D plate's slope over 2π, ground `h_over_c` chords below.
fn k_of(h_over_c: Option<f64>) -> f64 {
    let img = h_over_c.map(|h| (-h, -1.0));
    let (e, zeros) = (1e-3, [0.0; NC]);
    (plate_flap_2d(&zeros, 0.0, e, img) - plate_flap_2d(&zeros, 0.0, -e, img))
        / (2.0 * e)
        / (2.0 * PI)
}

/// The model's `1 − dε/dα` at the tail with the wing load `wing`,
/// ground `hc` wing chords below.
fn model(hc: Option<f64>, wing: &[(f64, f64, f64)]) -> f64 {
    let n = 200;
    let xw = C_W / 4.0;
    let zi = hc.map(|h| -2.0 * h * C_W);
    // Both halves: the left half mirrors the right with the same Γ.
    let mut legs: Vec<(f64, f64, f64)> = wing.to_vec();
    legs.extend(wing.iter().map(|&(l, r, g)| (-r, -l, g)));
    let down = |y: f64| -> f64 {
        let p = [X_T + 0.75 * C_T, y, 0.0];
        -legs
            .iter()
            .map(|&(l, r, g)| {
                let own = horseshoe_upwash([xw, l, 0.0], [xw, r, 0.0], p);
                let img = zi.map_or(0.0, |z| horseshoe_upwash([xw, l, z], [xw, r, z], p));
                g * (own - img)
            })
            .sum::<f64>()
    };
    // Sample at the wing strips' middles (between trailing legs).
    let mut samples: Vec<(f64, f64)> = legs
        .iter()
        .map(|&(l, r, _)| 0.5 * (l + r))
        .filter(|y| y.abs() <= B_T / 2.0 + 0.1)
        .map(|y| (y, down(y)))
        .collect();
    samples.sort_by(|a, b| a.0.total_cmp(&b.0));
    let eps = |eta: f64| {
        let y = eta * B_T / 2.0;
        let i = samples
            .partition_point(|s| s.0 < y)
            .clamp(1, samples.len() - 1);
        let ((y0, e0), (y1, e1)) = (samples[i - 1], samples[i]);
        e0 + (e1 - e0) * (y - y0) / (y1 - y0)
    };
    let kt = k_of(hc.map(|h| h * C_W / C_T));
    let ar_t = B_T / C_T / kt;
    let hbt = hc.map_or(1e6, |h| h * C_W / B_T);
    ground_lifting_line(|_| 1.0, ar_t, hbt, |eta| 1.0 - eps(eta), n).0
        / ground_lifting_line(|_| 1.0, ar_t, hbt, |_| 1.0, n).0
}

#[test]
fn tail_downwash_with_avls_wing_load() {
    // (h/c, AVL, model with AVL's load, half-span Σ Γ Δy)
    let want = [
        (Some(0.25), 0.9998, 0.9519, 0.97765),
        (Some(1.0), 0.8915, 0.8486, 0.65210),
        (None, 0.7111, 0.6761, 0.57829),
    ];
    for (hc, w_avl, w_model, w_total) in want {
        let ((pair, wing), (alone, _)) = (tail_slope(hc, true), tail_slope(hc, false));
        let ratio = pair / alone;
        let m = model(hc, &wing);
        let total: f64 = wing.iter().map(|&(l, r, g)| g * (r - l)).sum();
        println!(
            "h/c {hc:?}: 1 - de/da AVL {ratio:.4}, model with AVL load {m:.4}; wing half-span sum G dy {total:.5}"
        );
        assert!(
            (ratio - w_avl).abs() < 2e-4
                && (m - w_model).abs() < 2e-4
                && (total - w_total).abs() < 2e-5,
            "{hc:?}: {ratio} {m} {total}"
        );
        // AVL's load leaves the model further below AVL than T2088's.
        assert!(ratio - m > 0.03, "{hc:?}");
    }
}
