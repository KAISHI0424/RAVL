//! T2095: the neutral point of a wing-tail pair under a free surface.
//!
//! The pair of T2094 (flat AR 8 wing; flat AR 4 tail 4 wing chords
//! behind and one wing chord above it), elevator 0, below AVL's
//! constant-pressure plane (`IZsym` −1) with the tail at depth/c 0.25
//! and 1 (wing chords; the plane 1.25 and 2 wing chords above the wing)
//! and in free air. AVL's `x_np = x_ref − (Cm_α/CL_α) c` against the
//! build-up `x_np = (x_ac,w a_w + x_ac,t a_t r)/(a_w + a_t r)` from each
//! surface alone at the same place and AVL's `r = 1 − dε/dα` (the tail's
//! surface slope in the pair over alone).
//!
//! Findings:
//! - The surface moves the neutral point forward a long way: 0.854 c in
//!   free air, 0.755 c with the tail one chord deep and 0.630 c at a
//!   quarter chord. The same-sign images raise the downwash at the tail
//!   (`1 − dε/dα` 0.734 → 0.611 → 0.552) and cut the tail's own slope
//!   (×0.93 and ×0.74 of free air) more than the wing's (×0.95, ×0.92).
//! - The build-up from each surface alone and AVL's `1 − dε/dα` is
//!   within 0.0023 c and 0.0033 c (the row's 0.01 c holds).

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const C_W: f64 = 0.25;
const C_T: f64 = 0.2;
const B_T: f64 = 0.8;
const X_T: f64 = 1.0;
const NC: usize = 8;

const ZT: f64 = 1.0;

/// `(CL_α, Cm_α, tail CL_α)` per radian from α = ±1° (surface loads for
/// the tail; Cm about the wing's quarter chord, over c = 0.25), with the
/// wing and/or the tail, free surface `hc` wing chords above the tail.
fn slopes(hc: Option<f64>, wing: bool, tail: bool) -> (f64, f64, f64) {
    let header = match hc {
        Some(d) => format!("1 -1 {}", (ZT + d) * C_W),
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

#[test]
fn neutral_point_under_a_free_surface() {
    let xref = 0.25 * C_W;
    // (depth/c, AVL x_np/c, build-up with AVL's 1 − dε/dα)
    let want = [
        (Some(0.25), 0.6298, 0.6321),
        (Some(1.0), 0.7545, 0.7578),
        (None, 0.8541, 0.8579),
    ];
    for (hc, w_np, w_avl) in want {
        let (cla, cma, tail_in_pair) = slopes(hc, true, true);
        let np = xref - cma / cla * C_W;
        let (aw, mw, _) = slopes(hc, true, false);
        let (at, mt, tail_alone) = slopes(hc, false, true);
        let (xw, xt) = (xref - mw / aw * C_W, xref - mt / at * C_W);
        // Surface loads on both sides (half-model with `IYsym` 1).
        let ratio_avl = tail_in_pair / tail_alone;
        let build = |r: f64| (xw * aw + xt * at * r) / (aw + at * r);
        let np_avl = build(ratio_avl);
        println!(
            "depth/c {hc:?}: x_np/c AVL {:.4}; build-up {:.4} (1-de/da {ratio_avl:.4}); x_ac wing {:.4} tail {:.4}; slopes alone wing {aw:.4} tail {at:.4}",
            np / C_W,
            np_avl / C_W,
            xw / C_W,
            xt / C_W
        );
        let got = [np / C_W, np_avl / C_W];
        for (g, w) in got.iter().zip([w_np, w_avl]) {
            assert!((g - w).abs() < 2e-4, "{hc:?}: {got:?}");
        }
        // The row: the build-up within 0.01 wing chords.
        assert!((np_avl - np).abs() / C_W < 0.01, "{hc:?}");
    }
}
