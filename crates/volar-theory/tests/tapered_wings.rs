//! T426: untwisted, unswept (straight quarter-chord line) trapezoidal flat
//! wings, taper 0.2 to 1, AR 6 and 10: Trefftz-plane span efficiency and
//! lift slope against Prandtl's lifting line for the same planform
//! ([`lifting_line_span_efficiency`], [`lifting_line_lift_slope`]).
//!
//! Findings (8 chordwise vortices, 20 strips per half wing):
//! - Lifting-line theory puts the best taper (largest e) near 0.35 to 0.4,
//!   as the textbooks say. The lattice puts it near 0.45 to 0.5 and gives
//!   a higher e at every taper: 0.3% (AR 6, taper 0.2) to 4.2% (AR 10,
//!   rectangle) above lifting line, the gap growing with taper. The
//!   lattice's e carries the coarse-mesh excess found in T409/T719 (e > 1
//!   for the elliptic wing), and lifting line with `a0 = 2π` overloads
//!   wide tips, so the row's 2% holds at AR 10 only up to taper 0.5.
//! - The lattice's lift slope is a near-constant fraction of lifting
//!   line's for each AR (0.928 to 0.930 at AR 6, 0.956 to 0.962 at AR 10),
//!   whatever the taper.
//! - Converged in strips: 40 strips move e by < 3e-4.

use std::path::Path;

use volar_aero::{OperatingPoint, force_derivatives, references, solve, stability_rates, vinfab};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{lifting_line_lift_slope, lifting_line_span_efficiency};

const TAPERS: [f64; 8] = [0.2, 0.3, 0.35, 0.4, 0.45, 0.5, 0.7, 1.0];

/// Trapezoidal wing of span 2, aspect ratio `ar`, taper `taper`, straight
/// quarter-chord line, y-duplicated; `CREF` is the mean geometric chord.
fn trapezoid(ar: f64, taper: f64, ns: u32) -> String {
    let s = 4.0 / ar;
    let cr = s / (1.0 + taper);
    let ct = taper * cr;
    let xt = (cr - ct) / 4.0;
    format!(
        "T\n0.0\n0 0 0.0\n{s} {} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n8 1.0 {ns} -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 {cr} 0.0\nSECTION\n{xt} 1.0 0.0 {ct} 0.0\n",
        s / 2.0
    )
}

/// `(e, CL_alpha)` of the lattice at α = 0.05.
fn lattice(ar: f64, taper: f64, ns: u32) -> (f64, f64) {
    let f = parse_avl(&trapezoid(ar, taper, ns)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let alpha = 0.05;
    let op = OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, alpha, -1.0);
    let fd = force_derivatives(
        &s.totals,
        &vinfab(alpha, 0.0),
        &rates,
        references(&f.header),
    );
    (s.far_field.value.spanef, fd.cl.alpha)
}

/// `(e, CL_alpha)` from lifting-line theory.
fn lifting_line(ar: f64, taper: f64) -> (f64, f64) {
    let ch = |eta: f64| 1.0 - (1.0 - taper) * eta;
    (
        lifting_line_span_efficiency(ch, ar, 80),
        lifting_line_lift_slope(ch, ar, 80),
    )
}

/// The taper of `TAPERS` with the largest value.
fn best(values: &[f64]) -> f64 {
    let k = (0..values.len())
        .max_by(|&i, &j| values[i].total_cmp(&values[j]))
        .unwrap();
    TAPERS[k]
}

#[test]
fn span_efficiency_against_lifting_line() {
    for ar in [6.0, 10.0] {
        let lat: Vec<(f64, f64)> = TAPERS.iter().map(|&t| lattice(ar, t, 20)).collect();
        let ll: Vec<(f64, f64)> = TAPERS.iter().map(|&t| lifting_line(ar, t)).collect();
        let e_lat: Vec<f64> = lat.iter().map(|v| v.0).collect();
        let e_ll: Vec<f64> = ll.iter().map(|v| v.0).collect();
        let b_ll = best(&e_ll);
        let b_lat = best(&e_lat);
        assert!(
            (0.35..=0.4).contains(&b_ll),
            "AR {ar}: lifting line best at {b_ll}"
        );
        assert!(
            (0.45..=0.5).contains(&b_lat),
            "AR {ar}: lattice best at {b_lat}"
        );
        let mut last = 0.0;
        for (k, &t) in TAPERS.iter().enumerate() {
            let gap = e_lat[k] / e_ll[k] - 1.0;
            assert!(gap > last, "AR {ar} taper {t}: gap {gap} after {last}");
            assert!(gap < 0.045, "AR {ar} taper {t}: {gap}");
            if ar == 10.0 && t <= 0.5 {
                assert!(gap < 0.02, "row's 2% at AR 10, taper {t}: {gap}");
            }
            last = gap;
        }
        // Lift slope: a near-constant fraction of lifting line's.
        let r: Vec<f64> = lat.iter().zip(&ll).map(|(a, b)| a.1 / b.1).collect();
        let (lo, hi) = r
            .iter()
            .fold((f64::INFINITY, 0.0f64), |(l, h), &x| (l.min(x), h.max(x)));
        assert!(hi / lo - 1.0 < 0.007, "AR {ar}: {r:?}");
        assert!((0.92..0.97).contains(&lo), "AR {ar}: {r:?}");
    }
}

#[test]
fn span_efficiency_is_converged_in_strips() {
    for (ar, taper) in [(6.0, 0.2), (10.0, 1.0), (10.0, 0.45)] {
        let (a, _) = lattice(ar, taper, 20);
        let (b, _) = lattice(ar, taper, 40);
        assert!((a - b).abs() < 3e-4, "AR {ar} taper {taper}: {a} vs {b}");
    }
}
