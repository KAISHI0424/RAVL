//! T2089: the downwash along the tail's chord near the ground.
//!
//! T2088's pair and model, with the wing's downwash at the tail taken
//! along the tail's chord rather than on its three-quarter chord line:
//! at the quarter, half and three-quarter chord lines alone, and
//! chord-averaged with thin-airfoil weights (the effective angle of a
//! varying downwash, `(1/π) ∫ ε(θ) (1 − cos θ) dθ`, `x = (c/2)(1 − cos θ)`,
//! midpoint rule in θ), against AVL's `1 − dε/dα` at h/c 0.25 and 1 and
//! in free air.
//!
//! Findings:
//! - The downwash barely changes along the tail chord: the model's
//!   `dε/dα` at c/4, c/2 and 3c/4 is 0.3195, 0.3162, 0.3132 in free air,
//!   0.1406, 0.1382, 0.1362 at h/c 1 and 0.0359, 0.0356, 0.0353 at 0.25;
//!   the chord-weighted value (0.3134, 0.1364, 0.0354) is the
//!   three-quarter chord line's to 0.2%.
//! - So the chordwise variation does not close T2088's gap: AVL's
//!   `dε/dα` is 0.2889, 0.1085 and 0.0002. The chord-weighted model is
//!   8.5% high in free air and 25.7% at h/c 1 (the row's 25% just
//!   fails; recorded), and the near-ground gap stays.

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

/// The model's `1 − dε/dα` at the tail, ground `hc` wing chords below,
/// with the downwash averaged over the tail chord fractions and weights
/// `at`.
fn model(hc: Option<f64>, at: &[(f64, f64)]) -> f64 {
    let n = 200;
    let kw = k_of(hc);
    let hb = hc.map_or(1e6, |h| h * C_W / 2.0);
    // Wing span 2: y = η; Γ (V = 1, α = 1 rad) = 2 Γ/(V b).
    let load = image_lifting_line_span_load(|_| 1.0, 2.0 / C_W / kw, hb, -1.0, |_| 1.0, n);
    let edges: Vec<f64> = (0..=n).map(|k| -(PI * k as f64 / n as f64).cos()).collect();
    let xw = C_W / 4.0;
    let zi = hc.map(|h| -2.0 * h * C_W);
    let down_at = |x: f64, y: f64| -> f64 {
        let p = [x, y, 0.0];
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
    let down = |y: f64| -> f64 { at.iter().map(|&(f, w)| w * down_at(X_T + f * C_T, y)).sum() };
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

/// Thin-airfoil chord weights: `m` midpoints in θ, `x/c = (1 − cos θ)/2`,
/// weight `(1 − cos θ)/m` (they sum to 1).
fn thin_airfoil_weights(m: usize) -> Vec<(f64, f64)> {
    (0..m)
        .map(|k| {
            let th = (k as f64 + 0.5) * PI / m as f64;
            ((1.0 - th.cos()) / 2.0, (1.0 - th.cos()) / m as f64)
        })
        .collect()
}

#[test]
fn downwash_along_the_tail_chord() {
    let weights = thin_airfoil_weights(16);
    assert!((weights.iter().map(|w| w.1).sum::<f64>() - 1.0).abs() < 1e-12);
    // (h/c, AVL dε/dα, model at c/4, c/2, 3c/4, chord-weighted)
    let want = [
        (Some(0.25), 0.0002, [0.0359, 0.0356, 0.0353, 0.0354]),
        (Some(1.0), 0.1085, [0.1406, 0.1382, 0.1362, 0.1364]),
        (None, 0.2889, [0.3195, 0.3162, 0.3132, 0.3134]),
    ];
    for (hc, w_avl, w_model) in want {
        let ratio = tail_slope(hc, true) / tail_slope(hc, false);
        let lines: Vec<f64> = [0.25, 0.5, 0.75]
            .iter()
            .map(|&f| 1.0 - model(hc, &[(f, 1.0)]))
            .collect();
        let chord = 1.0 - model(hc, &weights);
        println!(
            "h/c {hc:?}: de/da AVL {:.4}; model at c/4 {:.4}, c/2 {:.4}, 3c/4 {:.4}, chord-weighted {chord:.4}",
            1.0 - ratio,
            lines[0],
            lines[1],
            lines[2]
        );
        assert!((1.0 - ratio - w_avl).abs() < 2e-4, "{hc:?}: {ratio}");
        for (g, w) in lines.iter().chain([&chord]).zip(w_model) {
            assert!((g - w).abs() < 2e-4, "{hc:?}: {lines:?} {chord}");
        }
        // Chordwise variation is small: the chord-weighted value is the
        // three-quarter chord line's to 0.5%.
        assert!((chord / lines[2] - 1.0).abs() < 5e-3, "{hc:?}");
    }
}
