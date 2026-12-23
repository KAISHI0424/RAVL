//! T2090: the spanwise downwash at the tail near the ground.
//!
//! T2088's pair and model, strip by strip: AVL's tail strip lift slope
//! (`strips[j].cnc`, α ±1°) in the pair over that of the tail alone at
//! the same height, against the model's tail span load (the tail's own
//! image lifting line, `analytic::image_lifting_line_span_load`, combined
//! section) with section angle `1 − ε(y)` over that with 1, at each
//! strip's middle. At h/c 0.25 and 1 and in free air.
//!
//! Findings:
//! - The gap is not local: along the whole tail span the model's ratio
//!   sits below AVL's by a nearly even 0.022 to 0.033 in free air (root
//!   0.715 against 0.694, tip 0.700 against 0.668), 0.024 to 0.036 at
//!   h/c 1 and 0.031 to 0.047 at h/c 0.25. Both fall from root to tip
//!   at about the same rate (AVL 0.015, model 0.025 in free air).
//! - At h/c 0.25 AVL's inboard tail strips gain lift from the wing
//!   (ratio 1.0016 at the root: a slight upwash), its tip strips lose
//!   0.6%; the model keeps a 3% to 5% downwash everywhere.
//! - An even offset points at the wing's total circulation (the wing's
//!   lattice lift, not its span shape) or at the near-wake geometry, not
//!   at the tail's sampling (T2089).

use std::f64::consts::PI;
use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{horseshoe_upwash, image_lifting_line_span_load, plate_flap_2d};

const C_W: f64 = 0.25;
const C_T: f64 = 0.2;
const B_T: f64 = 0.8;
const X_T: f64 = 1.0;
const NC: usize = 8;

/// The tail strips' `(y, slope of c cl)` (central difference at α = ±1°)
/// with or without the wing, ground `hc` wing chords below.
fn tail_strips(hc: Option<f64>, with_wing: bool) -> Vec<(f64, f64)> {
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
    let first = if with_wing { 24 } else { 0 };
    let at = |a: f64| -> Vec<f64> {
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
        s.strips[first..first + 12].iter().map(|t| t.cnc).collect()
    };
    let (p, m) = (at(1.0), at(-1.0));
    assert_eq!(mesh.strips.len(), first + 12);
    (0..12)
        .map(|j| {
            (
                mesh.strips[first + j].le.y,
                (p[j] - m[j]) / 2f64.to_radians(),
            )
        })
        .collect()
}

/// The 2D plate's slope over 2π, ground `h_over_c` chords below.
fn k_of(h_over_c: Option<f64>) -> f64 {
    let img = h_over_c.map(|h| (-h, -1.0));
    let (e, zeros) = (1e-3, [0.0; NC]);
    (plate_flap_2d(&zeros, 0.0, e, img) - plate_flap_2d(&zeros, 0.0, -e, img))
        / (2.0 * e)
        / (2.0 * PI)
}

/// The model's tail span-load ratio at each `y`, ground `hc` wing
/// chords below.
fn model(hc: Option<f64>, ys: &[f64]) -> Vec<f64> {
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
    let with = image_lifting_line_span_load(|_| 1.0, ar_t, hbt, -1.0, |eta| 1.0 - eps(eta), n);
    let without = image_lifting_line_span_load(|_| 1.0, ar_t, hbt, -1.0, |_| 1.0, n);
    let ratio: Vec<(f64, f64)> = with
        .iter()
        .zip(&without)
        .map(|(a, b)| (a.0 * B_T / 2.0, a.1 / b.1))
        .collect();
    ys.iter()
        .map(|&y| {
            let i = ratio.partition_point(|s| s.0 < y).clamp(1, ratio.len() - 1);
            let ((y0, r0), (y1, r1)) = (ratio[i - 1], ratio[i]);
            r0 + (r1 - r0) * (y - y0) / (y1 - y0)
        })
        .collect()
}

#[test]
fn spanwise_downwash_at_the_tail() {
    // (h/c, AVL and model at the root and tip strips)
    let want = [
        (Some(0.25), [1.0016, 0.9704, 0.9939, 0.9472]),
        (Some(1.0), [0.8974, 0.8730, 0.8748, 0.8387]),
        (None, [0.7152, 0.6937, 0.7002, 0.6684]),
    ];
    for (hc, w) in want {
        let (pair, alone) = (tail_strips(hc, true), tail_strips(hc, false));
        let ys: Vec<f64> = alone.iter().map(|s| s.0).collect();
        let m = model(hc, &ys);
        for ((p, a), m) in pair.iter().zip(&alone).zip(&m) {
            println!(
                "h/c {hc:?} y {:.4}: AVL {:.4}, model {m:.4}",
                a.0,
                p.1 / a.1
            );
        }
        let avl: Vec<f64> = pair.iter().zip(&alone).map(|(p, a)| p.1 / a.1).collect();
        let got = [avl[0], m[0], avl[11], m[11]];
        for (g, w) in got.iter().zip(w) {
            assert!((g - w).abs() < 2e-4, "{hc:?}: {got:?}");
        }
        // The model sits below AVL on every strip, by 0.02 to 0.05.
        for (a, m) in avl.iter().zip(&m) {
            assert!(a - m > 0.02 && a - m < 0.05, "{hc:?}: {a} {m}");
        }
    }
}
