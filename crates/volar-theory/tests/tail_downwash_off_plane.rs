//! T2092: the tail downwash off the wake plane.
//!
//! T2088's pair and model with the tail raised `zt` wing chords above
//! the wing (0, 0.1, 0.25 and 1), in free air and over AVL's ground
//! plane at wing h/c 1 (the tail then `h + zt` above it). AVL's
//! `1 − dε/dα` (the tail's lift slope in the pair over the tail alone at
//! the same place) against the model with the downwash taken at the
//! tail's height.
//!
//! Findings:
//! - The gap of T2088 to T2091 is a wake-plane effect. Off the plane it
//!   closes: in free air AVL's `1 − dε/dα` minus the model's is 0.024
//!   with the tail in the wing's plane, 0.021 at 0.1 chord above, 0.013
//!   at 0.25 and −0.0004 at one chord (0.734 against 0.735); over the
//!   ground at h/c 1 0.028, 0.022, 0.013 and −0.004.
//! - So where the wing's flat wake sheet runs through the tail's own
//!   plane, AVL's lattice tail feels less downwash than the model's
//!   sheet sampled on one line between its trailing legs; which part of
//!   the lattice does it is not isolated here. Logged as how AVL's flat
//!   wake meets a coplanar tail (a real wake would sit off the plane),
//!   not as an error to fix.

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
fn tail_slope(hc: Option<f64>, zt: f64, with_wing: bool) -> f64 {
    let header = match hc {
        Some(h) => format!("1 1 {}", -h * C_W),
        None => "1 0 0.0".to_string(),
    };
    let wing = format!(
        "SURFACE\nWing\n{NC} 0.0 24 -2.0\nSECTION\n0.0 0.0 0.0 {C_W} 0.0\nSECTION\n0.0 1.0 0.0 {C_W} 0.0\n"
    );
    let text = format!(
        "WT\n0.0\n{header}\n{} {C_W} 2.0\n{} 0.0 0.0\n{}\
         SURFACE\nTail\n{NC} 0.0 12 -2.0\nSECTION\n{X_T} 0.0 {z} {C_T} 0.0\nSECTION\n{X_T} {} {z} {C_T} 0.0\n",
        2.0 * C_W,
        0.25 * C_W,
        if with_wing { wing.as_str() } else { "" },
        B_T / 2.0,
        z = zt * C_W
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

/// The model's `1 − dε/dα` at the tail `zt` wing chords above the wing,
/// ground `hc` wing chords below the wing.
fn model(hc: Option<f64>, zt: f64) -> f64 {
    let n = 200;
    let kw = k_of(hc);
    let hb = hc.map_or(1e6, |h| h * C_W / 2.0);
    // Wing span 2: y = η; Γ (V = 1, α = 1 rad) = 2 Γ/(V b).
    let load = image_lifting_line_span_load(|_| 1.0, 2.0 / C_W / kw, hb, -1.0, |_| 1.0, n);
    let edges: Vec<f64> = (0..=n).map(|k| -(PI * k as f64 / n as f64).cos()).collect();
    let xw = C_W / 4.0;
    let zi = hc.map(|h| -2.0 * h * C_W);
    let down = |y: f64| -> f64 {
        let p = [X_T + 0.75 * C_T, y, zt * C_W];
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
    let kt = k_of(hc.map(|h| (h + zt) * C_W / C_T));
    let ar_t = B_T / C_T / kt;
    let hbt = hc.map_or(1e6, |h| (h + zt) * C_W / B_T);
    ground_lifting_line(|_| 1.0, ar_t, hbt, |eta| 1.0 - eps(eta), n).0
        / ground_lifting_line(|_| 1.0, ar_t, hbt, |_| 1.0, n).0
}

#[test]
fn tail_downwash_off_the_wake_plane() {
    // (h/c, [(zt, AVL, model)])
    let want = [
        (
            None,
            [
                (0.0, 0.7111, 0.6868),
                (0.1, 0.7107, 0.6901),
                (0.25, 0.7090, 0.6957),
                (1.0, 0.7343, 0.7347),
            ],
        ),
        (
            Some(1.0),
            [
                (0.0, 0.8915, 0.8638),
                (0.1, 0.8839, 0.8615),
                (0.25, 0.8720, 0.8591),
                (1.0, 0.8592, 0.8631),
            ],
        ),
    ];
    for (hc, rows) in want {
        let mut last_gap = f64::INFINITY;
        for (zt, w_avl, w_model) in rows {
            let ratio = tail_slope(hc, zt, true) / tail_slope(hc, zt, false);
            let m = model(hc, zt);
            println!(
                "h/c {hc:?} zt {zt}: 1 - de/da AVL {ratio:.4}, model {m:.4}, gap {:.4}",
                ratio - m
            );
            assert!(
                (ratio - w_avl).abs() < 2e-4 && (m - w_model).abs() < 2e-4,
                "{hc:?} {zt}: {ratio} {m}"
            );
            // The gap shrinks as the tail leaves the wake plane.
            assert!(ratio - m < last_gap, "{hc:?} {zt}");
            last_gap = ratio - m;
        }
        // One chord above, the model is AVL's within 0.5%.
        assert!(last_gap.abs() < 5e-3, "{hc:?}: {last_gap}");
    }
}
