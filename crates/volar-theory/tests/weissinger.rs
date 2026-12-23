//! T473: AVL with one chordwise vortex is Weissinger's 3/4-chord method.
//! Flat half wings (span 2, `IYsym = 1`, equal strips, `Nchord 1`) against
//! [`weissinger_circulation`] (one horseshoe per strip, bound along the
//! quarter-chord line, tangency at the three-quarter chord, exact
//! Biot-Savart): the strips' spanloading `c cl` from central differences
//! at α = ±0.01 rad, `(cnc(+α) − cnc(−α))/(2 sin α cos α)`, equals `2Γ`.
//!
//! Findings:
//! - The two agree to 2e-15 once the reference uses AVL's `PI4INV`
//!   (0.079577472 for 1/(4π)): every load is `1/(4π PI4INV)` = 1 − 5.7e-9
//!   of the exact Weissinger value, the same factor on every strip,
//!   because AVL's whole influence matrix carries it. The vortex core
//!   (1e-4 strip width, Leishman's model) changes nothing at the 1e-15
//!   level. The odd part in α removes the induced-velocity term of the
//!   force (even in α) exactly.
//! - Sweep moves the load outboard: the peak of `Γ` sits at the root
//!   strip, the 6th and the 8th of 16 for 0°, 30° and 45° (equal chords
//!   0.35), and the root load drops to 82% and 66% of the unswept one.
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::weissinger_circulation;

fn wing(cr: f64, xt: f64, ct: f64, n: usize) -> String {
    format!(
        "W\n0.0\n1 0 0.0\n{} {cr} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n1 0.0 {n} 0.0\nCOMPONENT\n1\n\
         SECTION\n0.0 0.0 0.0 {cr} 0.0\nSECTION\n{xt} 1.0 0.0 {ct} 0.0\n",
        cr + ct
    )
}

fn cnc(text: &str, alpha_deg: f64) -> Vec<f64> {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: alpha_deg,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    s.strips.iter().map(|st| st.cnc).collect()
}

/// 1/(4π AVL's PI4INV): the factor on every AVL load.
fn avl_factor() -> f64 {
    1.0 / (0.079577472 * 4.0 * std::f64::consts::PI)
}

/// `(c cl from AVL / 2Γ)` per strip.
fn ratios(cr: f64, xt: f64, ct: f64, n: usize) -> Vec<f64> {
    let g = weissinger_circulation(1.0, cr, xt, ct, n);
    let a = 0.01f64;
    let text = wing(cr, xt, ct, n);
    let (p, m) = (cnc(&text, a), cnc(&text, -a));
    assert_eq!(p.len(), n);
    (0..n)
        .map(|i| (p[i] - m[i]) / (2.0 * a.sin() * a.cos()) / (2.0 * g[i]))
        .collect()
}

#[test]
fn one_chordwise_vortex_is_weissinger() {
    let k = avl_factor();
    assert!((k - 1.0 + 5.7e-9).abs() < 1e-10, "{k}");
    for (cr, xt, ct) in [
        (0.35, 0.0, 0.35),
        (0.35, 0.5774, 0.35),
        (0.35, 1.0, 0.35),
        (0.5, 0.3, 0.2),
        (0.6, -0.4, 0.3),
    ] {
        for n in [8, 16, 24] {
            let r = ratios(cr, xt, ct, n);
            let worst = r.iter().map(|x| (x / k - 1.0).abs()).fold(0.0, f64::max);
            println!("cr {cr} x_tip {xt} ct {ct} n {n}: worst {worst:.1e}");
            assert!(worst < 1e-12, "{cr} {xt} {ct} {n}: {r:?}");
        }
    }
}

#[test]
fn sweep_moves_the_load_outboard() {
    let peak = |xt: f64| {
        let g = weissinger_circulation(1.0, 0.35, xt, 0.35, 16);
        let (i, _) = g
            .iter()
            .enumerate()
            .fold((0, f64::MIN), |b, (i, &v)| if v > b.1 { (i, v) } else { b });
        println!("x_tip {xt}: peak at strip {i}, {g:.4?}");
        i
    };
    let (p0, p30, p45) = (peak(0.0), peak(0.5774), peak(1.0));
    assert!(p0 < p30 && p30 < p45, "{p0} {p30} {p45}");
}
