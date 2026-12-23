//! T472: induced drag of swept and tapered wings against the chordwise
//! vortex count. The Trefftz-plane (far-field) span efficiency is
//! converged in nc where the near-field (Kutta-Joukowski on the bound
//! legs) value is not, so the Trefftz value is the one to trust.
//!
//! Measured (32 cosine strips, span 2, α 0.01, release build):
//!
//! | wing | e_far nc 1/2/4/8/16 | e_near nc 1/2/4/8/16 |
//! |---|---|---|
//! | 30° swept, c 0.35 | 0.96187 0.95723 0.95506 0.95398 0.95365 | 1.03393 0.99505 0.97576 0.96710 0.96455 |
//! | 45° swept, c 0.35 | 0.91794 0.91004 0.90618 0.90428 0.90396 | 1.00276 0.95182 0.92915 0.91912 0.91657 |
//! | taper 0.4, straight c/4 | 1.01149 1.01099 1.01091 1.01088 1.01088 | 1.01150 1.01357 1.01237 1.01176 1.01138 |
//! | taper 0.4, straight TE | 1.01222 1.01177 1.01170 1.01170 1.01170 | 1.04586 1.03358 1.02384 1.01858 1.01539 |
//! | rectangle, c 0.35 | 1.00221 ... 1.00066 | equal to e_far |
//!
//! From nc 4 to 16 the Trefftz e moves 0.15% (30°), 0.24% (45°, just over
//! the row's 0.2%) and < 0.01% (taper); the near field moves 1.15%, 1.37%
//! and 0.84%. The near field approaches the Trefftz value from above,
//! because the swept bound legs carry the planform part of the gap (T470).
//! The tapered wing's lattice e (1.0117) sits above the continuous lifting
//! line's 0.98687 for the same planform: the coarse-mesh e > 1 effect of
//! T414 (32 strips), not a sweep effect. Sweep lowers e as lifting-surface
//! theory says (Helmbold-Diederich: a swept wing's load moves outboard).

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::lifting_line_span_efficiency;

/// Half wing (y symmetry), span 2, root chord `cr` at x = 0, tip leading
/// edge at `xt` with chord `ct`, `nc` chordwise vortices (cosine), 32
/// strips.
fn wing(nc: u32, cr: f64, xt: f64, ct: f64) -> String {
    format!(
        "W\n0.0\n1 0 0.0\n{} {cr} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n{nc} 1.0 32 0.0\n\
         SECTION\n0.0 0.0 0.0 {cr} 0.0\nSECTION\n{xt} 1.0 0.0 {ct} 0.0\n",
        cr + ct
    )
}

/// `(e_far, e_near)` at α = 0.01 (the α part of the gap is 5e-5).
fn efficiencies(text: &str) -> (f64, f64) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.01,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let ar = f.header.bref * f.header.bref / f.header.sref;
    let (t, ff) = (&s.totals.loads, &s.far_field.value);
    let k = std::f64::consts::PI * ar;
    (ff.cl * ff.cl / (k * ff.cd), t.cl * t.cl / (k * t.cd))
}

const SWEPT_30: (f64, f64, f64) = (0.35, 0.5774, 0.35);
const SWEPT_45: (f64, f64, f64) = (0.35, 1.0, 0.35);
const TAPER_TE: (f64, f64, f64) = (0.35, 0.21, 0.14);
const RECT: (f64, f64, f64) = (0.35, 0.0, 0.35);

/// `(far, near)` relative change from nc 4 to nc 16.
fn changes((cr, xt, ct): (f64, f64, f64)) -> ((f64, f64), (f64, f64)) {
    let (f4, n4) = efficiencies(&wing(4, cr, xt, ct));
    let (f16, n16) = efficiencies(&wing(16, cr, xt, ct));
    println!("nc 4: {f4:.5} {n4:.5}, nc 16: {f16:.5} {n16:.5}");
    (((f4 - f16) / f16, (n4 - n16) / n16), (f16, n16))
}

#[test]
fn trefftz_is_converged_where_the_near_field_is_not() {
    let ((far, near), (f30, n30)) = changes(SWEPT_30);
    assert!(far > 0.0 && far < 0.002, "30 deg far change {far}");
    assert!(near > 0.01, "30 deg near change {near}");
    assert!(n30 > f30, "near field approaches from above");
    let ((far, near), (f45, _)) = changes(SWEPT_45);
    // 0.24% here: just over the 0.2% of the row at 45 degrees.
    assert!(far > 0.002 && far < 0.003, "45 deg far change {far}");
    assert!(near > 0.012, "45 deg near change {near}");
    let ((far, near), (ft, nt)) = changes(TAPER_TE);
    assert!(far.abs() < 1e-4, "taper far change {far}");
    assert!(near > 0.008, "taper near change {near}");
    assert!(nt > ft);
    // Sweep lowers the span efficiency.
    let (fr, nr) = efficiencies(&wing(16, RECT.0, RECT.1, RECT.2));
    // Only the alpha part of the gap (T470) is left on a rectangle: 3.4e-6.
    assert!(
        (fr - nr).abs() < 1e-5 * fr,
        "rectangle near = far: {fr} {nr}"
    );
    assert!(f45 < f30 && f30 < fr, "{f45} {f30} {fr}");
    assert!((fr - 1.00066).abs() < 5e-5, "rectangle e {fr}");
}

#[test]
fn tapered_lattice_sits_above_the_lifting_line() {
    let ll = lifting_line_span_efficiency(|eta| 1.0 - 0.6 * eta, 4.0 / 0.49, 60);
    assert!((ll - 0.98687).abs() < 5e-5, "lifting line e {ll}");
    let (f, _) = efficiencies(&wing(8, TAPER_TE.0, TAPER_TE.1, TAPER_TE.2));
    let gap = f / ll - 1.0;
    assert!(
        gap > 0.02 && gap < 0.03,
        "lattice {f} vs lifting line {ll}: {gap}"
    );
}
