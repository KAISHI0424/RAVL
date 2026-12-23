//! T2088: the wing's downwash at the tail near the ground.
//!
//! The wing-tail pair of T2085 (flat AR 8 wing of chord 0.25, flat AR 4
//! tail of chord 0.2 and span 0.8 four wing chords behind at the same
//! height, elevator 0) over AVL's ground plane at wing h/c 0.25 and 1
//! and in free air. From AVL's surface loads at α = ±1°: the tail's lift
//! slope in the pair over that of the tail alone at the same height,
//! `1 − dε/dα` (the tail's own upwash on the wing changes it only to
//! second order).
//!
//! Theory: the wing's span load from the image lifting line
//! (`analytic::image_lifting_line_span_load`, combined section: the 2D
//! plate over the same ground sets the slope, the line at AR/k) cut into
//! horseshoes on its quarter-chord line, with their images of opposite
//! circulation `2h` below over the ground (`analytic::horseshoe_upwash`);
//! the downwash at the tail's three-quarter chord line, sampled midway
//! between the wing's trailing legs (the wake sheet passes through the
//! tail's plane) and interpolated, is a section-angle change in the
//! tail's own image lifting line (`analytic::ground_lifting_line`,
//! combined section).
//!
//! Findings:
//! - In free air `dε/dα` at the tail is 0.289 (AVL) against 0.313 in
//!   the model, 8% high; `1 − dε/dα` 0.711 against 0.687 (3.4%).
//! - The ground cuts the downwash: AVL's `dε/dα` is 0.109 at h/c 1
//!   (model 0.136) and only 0.0002 at h/c 0.25 (model 0.035). In the
//!   `1 − dε/dα` form the model is within 3.1% at h/c 1 (the row's
//!   10% holds) and 3.5% at 0.25, but the downwash itself is 25% high
//!   at h/c 1 and, at h/c 0.25, almost entirely the model's: there the
//!   tail sits in the wake sheet only `h` above the ground, and AVL's
//!   lattice tail feels the sheet and its image cancel along its whole
//!   chord, which one sampled line misses.
//! - The model is converged in its horseshoe count (200 and 400 give
//!   the same values to 1e-4).

use std::f64::consts::PI;
use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{
    ground_lifting_line, horseshoe_upwash, image_lifting_line_span_load, plate_flap_2d,
};

const C_W: f64 = 0.25;
const C_T: f64 = 0.2;
const B_T: f64 = 0.8;
const X_T: f64 = 1.0;
const NC: usize = 8;

/// The tail's lift slope (surface loads, central difference at α = ±1°)
/// with or without the wing, ground `hc` wing chords below.
fn tail_slope(hc: Option<f64>, with_wing: bool) -> f64 {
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
        solve(&f, &mesh, &op, &[]).unwrap().surfaces[tail].cl
    };
    (at(1.0) - at(-1.0)) / 2f64.to_radians()
}

/// The 2D plate's slope over 2π, ground `h_over_c` chords below.
fn k_of(h_over_c: Option<f64>) -> f64 {
    let img = h_over_c.map(|h| (-h, -1.0));
    let (e, zeros) = (1e-3, [0.0; NC]);
    (plate_flap_2d(&zeros, 0.0, e, img) - plate_flap_2d(&zeros, 0.0, -e, img))
        / (2.0 * e)
        / (2.0 * PI)
}

/// The model's `1 − dε/dα` at the tail, ground `hc` wing chords below.
fn model(hc: Option<f64>) -> f64 {
    let n = 200;
    let kw = k_of(hc);
    let hb = hc.map_or(1e6, |h| h * C_W / 2.0);
    // Wing span 2: y = η; Γ (V = 1, α = 1 rad) = 2 Γ/(V b).
    let load = image_lifting_line_span_load(|_| 1.0, 2.0 / C_W / kw, hb, -1.0, |_| 1.0, n);
    let edges: Vec<f64> = (0..=n).map(|k| -(PI * k as f64 / n as f64).cos()).collect();
    let xw = C_W / 4.0;
    let zi = hc.map(|h| -2.0 * h * C_W);
    let down = |y: f64| -> f64 {
        let p = [X_T + 0.75 * C_T, y, 0.0];
        -load
            .iter()
            .enumerate()
            .map(|(j, &(_, g))| {
                let (a, b) = ([xw, edges[j], 0.0], [xw, edges[j + 1], 0.0]);
                let own = horseshoe_upwash(a, b, p);
                let img = zi.map_or(0.0, |z| horseshoe_upwash([xw, a[1], z], [xw, b[1], z], p));
                2.0 * g * (own - img)
            })
            .sum::<f64>()
    };
    // Sample midway between trailing legs, inside the tail's span.
    let samples: Vec<(f64, f64)> = load
        .iter()
        .map(|&(y, _)| y)
        .filter(|y| y.abs() <= B_T / 2.0 + 0.05)
        .map(|y| (y, down(y)))
        .collect();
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
fn downwash_at_the_tail_near_the_ground() {
    // (h/c, AVL 1 − dε/dα, model)
    let want = [
        (Some(0.25), 0.9998, 0.9647),
        (Some(1.0), 0.8915, 0.8638),
        (None, 0.7111, 0.6868),
    ];
    for (hc, w_avl, w_model) in want {
        let ratio = tail_slope(hc, true) / tail_slope(hc, false);
        let m = model(hc);
        println!("h/c {hc:?}: 1 - de/da AVL {ratio:.4}, model {m:.4}");
        assert!(
            (ratio - w_avl).abs() < 2e-4 && (m - w_model).abs() < 2e-4,
            "{hc:?}: {ratio} {m}"
        );
        // The row: within 10% at h/c 1 (it holds at every height).
        assert!((m / ratio - 1.0).abs() < 0.1, "{hc:?}");
    }
}
