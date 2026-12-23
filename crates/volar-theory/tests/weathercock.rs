//! T419: directional stability `Cnb` (ST, DERMATS) of a flat rectangular
//! wing (AR 6, span 2, chord 1/3) plus a flat rectangular vertical fin
//! behind it, against the fin-volume estimate `Cnb = a_v V_V`,
//! `V_V = S_v l_v / (S b)` (Etkin and Reid, *Dynamics of Flight*, chapter 5),
//! with the fin's lift slope `a_v` from Helmbold.
//!
//! Findings (6 chordwise vortices, 16 wing and 10 fin strips, α = 0.05):
//! - The fin-off flat wing has `Cnb` ≈ 1e-20: no sideslip yaw at all.
//! - With the fin's GEOMETRIC aspect ratio in Helmbold's slope the lattice
//!   lands 0.9% to 4.3% above the estimate for fin aspect ratios 1 to 2 and
//!   tail arms 2 to 4 wing chords (the residual is the wing's sidewash).
//!   The row's "twice the geometric aspect ratio" (end-plate effect) does
//!   not apply: the fin root meets no surface, so it reaches only 0.59 to
//!   0.68 of that estimate.
//! - `Cnb / V_V` is constant to 0.1% as the tail arm changes, and `Cnb`
//!   scales with fin area at a fixed fin aspect ratio.

use std::path::Path;

use volar_aero::{OperatingPoint, moment_derivatives, references, solve, stability_rates, vinfab};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::helmbold_lift_slope;

const ALPHA: f64 = 0.05;
const CHORD: f64 = 1.0 / 3.0;
const SREF: f64 = 2.0 / 3.0;
const BREF: f64 = 2.0;
/// The reference point: the wing's quarter chord.
const XREF: f64 = CHORD / 4.0;

/// Wing plus (optional) fin of aspect ratio `ar_v` and chord `c_v`, its
/// quarter chord `l_v` behind the wing's.
fn config(fin: Option<(f64, f64, f64)>) -> String {
    let mut t = format!(
        "W\n0.0\n0 0 0.0\n{SREF} {CHORD} {BREF}\n{XREF} 0.0 0.0\nSURFACE\nWing\n6 1.0 16 -2.0\n\
         YDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 {CHORD} 0.0\nSECTION\n0.0 1.0 0.0 {CHORD} 0.0\n"
    );
    if let Some((ar_v, c_v, l_v)) = fin {
        let x = XREF + l_v - c_v / 4.0;
        let h = ar_v * c_v;
        t += &format!(
            "SURFACE\nFin\n6 1.0 10 -2.0\nSECTION\n{x} 0.0 0.0 {c_v} 0.0\nSECTION\n{x} 0.0 {h} {c_v} 0.0\n"
        );
    }
    t
}

fn cnb(text: &str) -> f64 {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: ALPHA,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, ALPHA, -1.0);
    let md = moment_derivatives(
        &s.totals,
        &vinfab(ALPHA, 0.0),
        &rates,
        ALPHA,
        -1.0,
        references(&f.header),
    );
    md.cn.beta
}

/// `a_v V_V` with Helmbold's slope at `k` times the fin's aspect ratio.
fn estimate(ar_v: f64, c_v: f64, l_v: f64, k: f64) -> f64 {
    let s_v = ar_v * c_v * c_v;
    helmbold_lift_slope(k * ar_v, 1.0) * s_v * l_v / (SREF * BREF)
}

const ARMS: [f64; 3] = [2.0 * CHORD, 3.0 * CHORD, 4.0 * CHORD];

#[test]
fn fin_off_wing_has_no_weathercock_stability() {
    let off = cnb(&config(None));
    let on = cnb(&config(Some((1.0, 0.2, ARMS[0]))));
    assert!(on > 0.0, "a fin aft of the CG is stabilising: {on}");
    assert!(off.abs() < 1e-3 * on, "fin off {off} vs fin on {on}");
}

#[test]
fn cnb_against_fin_volume() {
    for ar_v in [1.0, 1.5, 2.0] {
        for l_v in ARMS {
            let got = cnb(&config(Some((ar_v, 0.2, l_v))));
            let ratio = got / estimate(ar_v, 0.2, l_v, 1.0);
            assert!((1.0..1.06).contains(&ratio), "ARv {ar_v} lv {l_v}: {ratio}");
            assert!((ratio - 1.0).abs() < 0.15, "row's 15%");
            // The end-plate estimate (twice the aspect ratio) overshoots.
            let end_plate = got / estimate(ar_v, 0.2, l_v, 2.0);
            assert!((0.55..0.72).contains(&end_plate), "ARv {ar_v}: {end_plate}");
        }
    }
}

#[test]
fn cnb_scales_with_tail_volume() {
    let ar_v = 1.5;
    let per: Vec<f64> = ARMS
        .iter()
        .map(|&l_v| cnb(&config(Some((ar_v, 0.2, l_v)))) / estimate(ar_v, 0.2, l_v, 1.0))
        .collect();
    for p in &per {
        assert!((p / per[0] - 1.0).abs() < 2e-3, "tail arm: {per:?}");
    }
    // Fin area at fixed aspect ratio: chord 0.2 -> 0.24 (area x 1.44).
    let l_v = ARMS[1];
    let (a, b) = (
        cnb(&config(Some((ar_v, 0.2, l_v)))),
        cnb(&config(Some((ar_v, 0.24, l_v)))),
    );
    let gain = b / a / 1.44;
    assert!((gain - 1.0).abs() < 0.02, "fin area: {gain}");
}
