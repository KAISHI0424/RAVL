//! T2094: the neutral point of a wing-tail pair near the ground.
//!
//! The pair of T2085 (flat AR 8 wing of chord 0.25; flat AR 4 tail of
//! chord 0.2 and span 0.8, 4 wing chords behind), elevator 0, the tail
//! raised one wing chord off the wing's plane (T2092: there the downwash
//! model holds), over AVL's ground plane at wing h/c 0.25 and 1 and in
//! free air. AVL's neutral point `x_np = x_ref − (Cm_α/CL_α) c` from the
//! pair's totals at α = ±1°, against the build-up
//! `x_np = (x_ac,w a_w + x_ac,t a_t)/(a_w + a_t)`:
//! - each surface's aerodynamic centre `x_ac` and slope from AVL runs
//!   of that surface alone at the same place;
//! - the tail's slope times `1 − dε/dα`, either AVL's (the tail's slope
//!   in the pair over alone) or T2092's image-horseshoe model.
//!
//! Findings:
//! - AVL's neutral point is 0.854 c behind the wing's leading edge in
//!   free air, 0.890 c at h/c 1 and 0.777 c at 0.25: the ground first
//!   moves it aft (the downwash at the tail falls, `1 − dε/dα` 0.734 to
//!   0.859) and then forward, as the wing's slope grows far more than
//!   the tail's (×1.70 against ×1.05 at h/c 0.25; the tail sits 1.25
//!   wing chords up) even though the wing's own centre moves aft (0.242 c
//!   to 0.279 c, T2032).
//! - The build-up with AVL's own `1 − dε/dα` is within 0.004 c at
//!   every height (0.0007 c at h/c 0.25); with T2092's model of it,
//!   within 0.006 c (the row's 0.02 c holds).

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

const ZT: f64 = 1.0;

/// `(CL_α, Cm_α, tail CL_α)` per radian from α = ±1° (surface loads for
/// the tail; Cm about the wing's quarter chord, over c = 0.25), with the
/// wing and/or the tail, ground `hc` wing chords below the wing.
fn slopes(hc: Option<f64>, wing: bool, tail: bool) -> (f64, f64, f64) {
    let header = match hc {
        Some(h) => format!("1 1 {}", -h * C_W),
        None => "1 0 0.0".to_string(),
    };
    let w = format!(
        "SURFACE\nWing\n{NC} 0.0 24 -2.0\nSECTION\n0.0 0.0 0.0 {C_W} 0.0\nSECTION\n0.0 1.0 0.0 {C_W} 0.0\n"
    );
    let t = format!(
        "SURFACE\nTail\n{NC} 0.0 12 -2.0\nSECTION\n{X_T} 0.0 {z} {C_T} 0.0\nSECTION\n{X_T} {} {z} {C_T} 0.0\n",
        B_T / 2.0,
        z = ZT * C_W
    );
    let text = format!(
        "WT\n0.0\n{header}\n{} {C_W} 2.0\n{} 0.0 0.0\n{}{}",
        2.0 * C_W,
        0.25 * C_W,
        if wing { w.as_str() } else { "" },
        if tail { t.as_str() } else { "" }
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let ti = usize::from(wing);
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
        let tcl = if tail { s.surfaces[ti].cl } else { 0.0 };
        (s.totals.loads.cl, s.totals.loads.cm.y, tcl)
    };
    let (p, m) = (at(1.0), at(-1.0));
    let d = 2f64.to_radians();
    ((p.0 - m.0) / d, (p.1 - m.1) / d, (p.2 - m.2) / d)
}

/// The 2D plate's slope over 2π, ground `h_over_c` chords below.
fn k_of(h_over_c: Option<f64>) -> f64 {
    let img = h_over_c.map(|h| (-h, -1.0));
    let (e, zeros) = (1e-3, [0.0; NC]);
    (plate_flap_2d(&zeros, 0.0, e, img) - plate_flap_2d(&zeros, 0.0, -e, img))
        / (2.0 * e)
        / (2.0 * PI)
}

/// T2092's model of `1 − dε/dα` at the tail, `ZT` wing chords above the
/// wing, ground `hc` wing chords below the wing.
fn model(hc: Option<f64>) -> f64 {
    let zt = ZT;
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
fn neutral_point_near_the_ground() {
    let xref = 0.25 * C_W;
    // (h/c, AVL x_np/c, build-up with AVL's and with the model's 1 − dε/dα)
    let want = [
        (Some(0.25), 0.7771, 0.7778, 0.7797),
        (Some(1.0), 0.8904, 0.8934, 0.8959),
        (None, 0.8541, 0.8579, 0.8582),
    ];
    for (hc, w_np, w_avl, w_model) in want {
        let (cla, cma, tail_in_pair) = slopes(hc, true, true);
        let np = xref - cma / cla * C_W;
        let (aw, mw, _) = slopes(hc, true, false);
        let (at, mt, tail_alone) = slopes(hc, false, true);
        let (xw, xt) = (xref - mw / aw * C_W, xref - mt / at * C_W);
        // Surface loads on both sides (half-model with `IYsym` 1).
        let ratio_avl = tail_in_pair / tail_alone;
        let build = |r: f64| (xw * aw + xt * at * r) / (aw + at * r);
        let (np_avl, np_model) = (build(ratio_avl), build(model(hc)));
        println!(
            "h/c {hc:?}: x_np/c AVL {:.4}; build-up with AVL's 1-de/da {:.4} ({ratio_avl:.4}), with the model's {:.4} ({:.4}); x_ac wing {:.4} tail {:.4}; slopes alone wing {aw:.4} tail {at:.4}",
            np / C_W,
            np_avl / C_W,
            np_model / C_W,
            model(hc),
            xw / C_W,
            xt / C_W
        );
        let got = [np / C_W, np_avl / C_W, np_model / C_W];
        for (g, w) in got.iter().zip([w_np, w_avl, w_model]) {
            assert!((g - w).abs() < 2e-4, "{hc:?}: {got:?}");
        }
        assert!((np_avl - np).abs() / C_W < 0.005, "{hc:?}");
        // The row: the build-up within 0.02 wing chords.
        assert!((np_model - np).abs() / C_W < 0.02, "{hc:?}");
    }
}
