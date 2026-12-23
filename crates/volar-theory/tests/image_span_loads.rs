//! T2036: where the combined image models of T2030 (ground) and T2034
//! (free surface) lose accuracy along the span.
//!
//! The flat rectangular AR 8 half wing of T2030 (span 2, 8 chordwise
//! vortices, 24 strips per side) at h/c = 0.25 over AVL's ground plane
//! (`IZsym = 1`) and under a constant-pressure plane (`IZsym = −1`), at
//! α = 0.05: each strip's span load `c·cn` (`StripForce::cnc`) over the
//! same strip's in free air. Theory: the combined model of T2030/T2034,
//! the 2D plate's gain (`analytic::ground_flat_plate_2d`,
//! `free_surface_flat_plate_2d`) as the section slope of the image
//! lifting line, whose span load is the new
//! `analytic::image_lifting_line_span_load`, over the same lifting line
//! far from the plane, interpolated to the strip centres.
//!
//! Findings:
//! - The gap is the same all along the inner wing: the combined model
//!   is 4.8-5.1% high over the ground and 2.3-2.6% high under the
//!   surface for η < 0.5, while the lattice's own load ratio varies by
//!   less than 0.5% there. These are the whole-wing CL gaps of T2030 and
//!   T2034 (4.8% and 2.0%).
//! - At the tip both agree: the ground ratio within 0.3% and the
//!   surface ratio within 1.5%. The gap is AVL's second-order lift
//!   (T2038), which the linear model leaves out: the image vortices slow
//!   the flow at each bound vortex in proportion to the local load, so
//!   it is uniform where the load ratio is and smaller toward the tip.
//! - Over the ground the load rises less toward the tip (1.28 there
//!   against 1.65 inboard); under the surface it falls less (0.83 against
//!   0.67): the tips feel the plane least.

use std::f64::consts::PI;
use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{
    free_surface_flat_plate_2d, ground_flat_plate_2d, image_lifting_line_span_load,
};

const AR: f64 = 8.0;
const HC: f64 = 0.25;

/// `(η, c·cn)` of the right-side strips with the plane `(iz, zsym)`.
fn loads(iz: i32, zsym: f64) -> Vec<(f64, f64)> {
    let c = 2.0 / AR;
    let text = format!(
        "W\n0.0\n1 {iz} {zsym}\n{} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n8 1.0 24 -2.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 1.0 0.0 {c} 0.0\n",
        2.0 * c
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.05,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let out: Vec<(f64, f64)> = mesh
        .strips
        .iter()
        .zip(&s.strips)
        .filter(|(m, _)| m.le.y > 0.0)
        .map(|(m, f)| (m.le.y, f.cnc))
        .collect();
    assert_eq!(out.len(), 24);
    out
}

/// Linear interpolation in `(η, Γ)` (η increasing), held at the ends.
fn interp(load: &[(f64, f64)], eta: f64) -> f64 {
    if eta <= load[0].0 {
        return load[0].1;
    }
    for w in load.windows(2) {
        if eta <= w[1].0 {
            let t = (eta - w[0].0) / (w[1].0 - w[0].0);
            return w[0].1 + t * (w[1].1 - w[0].1);
        }
    }
    load[load.len() - 1].1
}

#[test]
fn image_models_lose_accuracy_inboard_not_at_the_tip() {
    let c = 2.0 / AR;
    let free = loads(0, 0.0);
    let ground = loads(1, -HC * c);
    let surface = loads(-1, HC * c);
    let far = image_lifting_line_span_load(|_| 1.0, AR, 1e6, -1.0, |_| 1.0, 400);
    // The section slope 2π k is the lifting line at AR/k; its Γ (per
    // V b, chord normalised to the mean) then carries the factor k.
    let kg = ground_flat_plate_2d(HC, 8).0 / (2.0 * PI);
    let ks = free_surface_flat_plate_2d(HC, 8).0 / (2.0 * PI);
    let llg = image_lifting_line_span_load(|_| 1.0, AR / kg, HC / AR, -1.0, |_| 1.0, 400);
    let lls = image_lifting_line_span_load(|_| 1.0, AR / ks, HC / AR, 1.0, |_| 1.0, 400);
    let (mut gi, mut si) = (Vec::new(), Vec::new());
    let (mut ri, mut rs) = (Vec::new(), Vec::new());
    for i in 0..free.len() {
        let eta = free[i].0;
        let fl = interp(&far, eta);
        let (rg, tg) = (ground[i].1 / free[i].1, interp(&llg, eta) / fl);
        let (rsf, tsf) = (surface[i].1 / free[i].1, interp(&lls, eta) / fl);
        println!(
            "eta {eta:.3}: ground lattice {rg:.4} theory {tg:.4} ({:.4}) | \
             surface lattice {rsf:.4} theory {tsf:.4} ({:.4})",
            rg / tg - 1.0,
            rsf / tsf - 1.0
        );
        if eta < 0.5 {
            gi.push(rg / tg - 1.0);
            si.push(rsf / tsf - 1.0);
            ri.push(rg);
            rs.push(rsf);
        }
    }
    let range = |v: &[f64]| {
        (
            v.iter().copied().fold(f64::INFINITY, f64::min),
            v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        )
    };
    let (g0, g1) = range(&gi);
    let (s0, s1) = range(&si);
    assert!(g0 > -0.052 && g1 < -0.047, "{g0} {g1}");
    assert!(s0 > -0.027 && s1 < -0.022, "{s0} {s1}");
    let (a, b) = range(&ri);
    assert!(b / a - 1.0 < 0.005, "{a} {b}");
    let (a, b) = range(&rs);
    assert!(b / a - 1.0 < 0.005, "{a} {b}");
    // The tip strip.
    let n = free.len() - 1;
    let eta = free[n].0;
    let fl = interp(&far, eta);
    let tip_g = ground[n].1 / free[n].1;
    let tip_s = surface[n].1 / free[n].1;
    assert!((tip_g / (interp(&llg, eta) / fl) - 1.0).abs() < 0.003);
    assert!((tip_s / (interp(&lls, eta) / fl) - 1.0).abs() < 0.015);
    assert!(tip_g < 1.3 && ri[0] > 1.6, "{tip_g} {}", ri[0]);
    assert!(tip_s > 0.8 && rs[0] < 0.7, "{tip_s} {}", rs[0]);
}
