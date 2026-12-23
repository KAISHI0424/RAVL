//! T417: ground effect through AVL's `IZsym = 1` image plane (`aic.f`
//! VVOR's z-image), on a flat rectangular wing of aspect ratio 6 at
//! heights h/b 0.1 to 2 above the plane `Z = Zsym`.
//!
//! - The image is exact: the wing's strip loads equal those of the same
//!   wing beside an explicit mirror wing (z → 2 Zsym − z, incidence
//!   negated) to round-off, provided both surfaces share one `COMPONENT`.
//!   Finding: in different components AVL's VVOR gives the mirror wing's
//!   vortices the larger cross-component core (VRCOREC chord, VRCOREW
//!   width), which moves the loads by 7e-5 at h/b 0.2; the z-image always
//!   uses the real vortex's own small core (1e-4 of its width).
//! - Wieselsberger's induced-drag factor `1 − σ`,
//!   `σ = (1 − 1.32 h/b) / (1.05 + 7.4 h/b)` (McCormick, *Aerodynamics,
//!   Aeronautics and Flight Mechanics*, 2nd ed., chapter 9; valid for small
//!   h/b), against the lattice's Trefftz-plane `CDi/CL²` ratio: 4.0%, 2.0%,
//!   0.6% and 1.9% off at h/b 0.1, 0.2, 0.3 and 0.5. At h/b 1 the formula
//!   gives 1.04 (more drag than in free air), outside its range; the
//!   lattice gives 0.972.
//! - The lift ratio against Helmbold's slope at Wieselsberger's effective
//!   aspect ratio AR/(1 − σ): 1.225 against 1.170 at h/b 0.1 (the lifting
//!   surface feels the ground along its chord, which the lifting-line
//!   model leaves out), 1.092/1.098 at 0.2, 1.052/1.061 at 0.3 and
//!   1.023/1.023 at 0.5.

use std::path::Path;

use volar_aero::{OperatingPoint, Solution, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::helmbold_lift_slope;

const AR: f64 = 6.0;
const STRIPS: u32 = 16;

/// Half wing (y symmetry) of span 2, chord 2/AR, incidence 2 degrees, at
/// z = 0 over the plane z = −h with z-image flag `izsym`; with `mirror`,
/// the explicit image wing at z = −2h with incidence −2 degrees, in the
/// same component.
fn wing(izsym: i32, h: f64, mirror: bool) -> String {
    let c = 2.0 / AR;
    let s = 2.0 * c;
    let mut t = format!(
        "W\n0.0\n1 {izsym} {zsym}\n{s} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n8 1.0 {STRIPS} -2.0\n\
         COMPONENT\n1\nSECTION\n0.0 0.0 0.0 {c} 2.0\nSECTION\n0.0 1.0 0.0 {c} 2.0\n",
        zsym = -h
    );
    if mirror {
        t += &format!(
            "SURFACE\nImage\n8 1.0 {STRIPS} -2.0\nCOMPONENT\n1\nSECTION\n0.0 0.0 {z} {c} -2.0\n\
             SECTION\n0.0 1.0 {z} {c} -2.0\n",
            z = -2.0 * h
        );
    }
    t
}

fn run(text: &str) -> Solution {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    solve(&f, &mesh, &op, &[]).unwrap()
}

/// `(CL, CDi / CL²)` of the wing at height `h/b` (`None`: free air).
fn wing_in_ground_effect(hb: Option<f64>) -> (f64, f64) {
    let s = match hb {
        Some(hb) => run(&wing(1, 2.0 * hb, false)),
        None => run(&wing(0, 0.0, false)),
    };
    let cl = s.totals.loads.cl;
    (cl, s.far_field.value.cd / (cl * cl))
}

fn wieselsberger_sigma(hb: f64) -> f64 {
    (1.0 - 1.32 * hb) / (1.05 + 7.4 * hb)
}

#[test]
fn z_image_equals_an_explicit_mirror_wing() {
    for hb in [0.1, 0.2, 0.5] {
        let img = run(&wing(1, 2.0 * hb, false));
        let mir = run(&wing(0, 2.0 * hb, true));
        let n = img.strips.len();
        assert_eq!(mir.strips.len(), 2 * n);
        let peak = img.strips.iter().map(|s| s.cnc.abs()).fold(0.0, f64::max);
        for (a, b) in img.strips.iter().zip(&mir.strips[..n]) {
            assert!(
                (a.cnc - b.cnc).abs() <= 1e-12 * peak,
                "h/b {hb}: {} vs {}",
                a.cnc,
                b.cnc
            );
        }
        // The mirror wing carries the opposite load.
        for (a, b) in mir.strips[..n].iter().zip(&mir.strips[n..]) {
            assert!((a.cnc + b.cnc).abs() <= 1e-12 * peak, "h/b {hb}");
        }
        let (cl, cl_wing) = (img.totals.loads.cl, mir.surfaces[0].cl);
        assert!(
            (cl - 2.0 * cl_wing).abs() <= 1e-12 * cl,
            "h/b {hb}: {cl} vs 2 x {cl_wing}"
        );
    }
}

#[test]
fn induced_drag_factor_against_wieselsberger() {
    let (_, k0) = wing_in_ground_effect(None);
    let mut last = 0.0;
    for hb in [0.1, 0.2, 0.3, 0.5, 1.0, 2.0] {
        let (_, k) = wing_in_ground_effect(Some(hb));
        let ratio = k / k0;
        assert!(
            ratio > last && ratio < 1.0,
            "h/b {hb}: {ratio} (last {last})"
        );
        if hb <= 0.5 {
            let w = 1.0 - wieselsberger_sigma(hb);
            assert!((ratio / w - 1.0).abs() < 0.05, "h/b {hb}: {ratio} vs {w}");
        }
        last = ratio;
    }
    assert!(1.0 - last < 0.01, "h/b 2 is nearly free air: {last}");
}

#[test]
fn lift_ratio_against_effective_aspect_ratio() {
    let (cl0, _) = wing_in_ground_effect(None);
    let mut last = f64::INFINITY;
    for hb in [0.1, 0.2, 0.3, 0.5] {
        let (cl, _) = wing_in_ground_effect(Some(hb));
        let ratio = cl / cl0;
        let ar_eff = AR / (1.0 - wieselsberger_sigma(hb));
        let theory = helmbold_lift_slope(ar_eff, 1.0) / helmbold_lift_slope(AR, 1.0);
        assert!(ratio > 1.0 && ratio < last, "h/b {hb}: {ratio}");
        assert!(
            (ratio / theory - 1.0).abs() < 0.10,
            "h/b {hb}: {ratio} vs {theory}"
        );
        last = ratio;
    }
}
