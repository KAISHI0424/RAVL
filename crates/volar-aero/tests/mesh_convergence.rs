//! T1051: mesh convergence on request (`volar_aero::convergence`). On the
//! elliptic wing of aspect ratio 8 of reference/theory/validation (at a
//! coarse 2 x 16 vortices per side here, so the 4x mesh stays small),
//! the first-order Richardson estimate from the 1x and 2x meshes brackets
//! the 4x mesh's CL and CDind: each lies within the estimated error of the
//! 2x value. (Recorded 2026-12-20: CL 0.333198, 0.333265, 0.333229 at 1x,
//! 2x, 4x, error estimate 6.7e-5. The lift does not converge
//! monotonically here: AVL's spanwise spacing is adjusted to the 13
//! sections at each count.) `refined` multiplies every count and nothing
//! else.

use volar_aero::convergence::{Doubled, Estimate, check, refined};
use volar_aero::exec::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_io::avl::parse_avl;
use volar_testdata::workspace_root;

fn coarse() -> volar_io::avl::AvlFile {
    let text = std::fs::read_to_string(
        workspace_root().join("reference/theory/validation/elliptic-ar8.avl"),
    )
    .unwrap()
    .replace("\r\n", "\n")
    .replace("8 1.0 40 -2.0", "2 1.0 16 -2.0");
    parse_avl(&text).unwrap()
}

fn point() -> OperatingPoint {
    OperatingPoint {
        alpha: 4f64.to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: Vec::new(),
        mach: 0.0,
        xyz_ref: [std::f64::consts::FRAC_1_PI, 0.0, 0.0],
        cdref: 0.0,
    }
}

#[test]
fn the_estimate_brackets_the_4x_mesh() {
    let dir = std::path::Path::new(".");
    let f = coarse();
    let c = check(&f, dir, &point()).unwrap();
    let four = check(&refined(&f, 2), dir, &point()).unwrap();
    // check's coarse value at 2x is the 2x value.
    assert_eq!(four.cl.coarse, c.cl.fine);
    let cl4 = four.cl.fine;
    eprintln!("CL {:?}, 4x {cl4}", c.cl);
    eprintln!("CDi {:?}, 4x {}", c.cdi, four.cdi.fine);
    // The 4x value lies within the 2x value's estimated error band.
    assert!((cl4 - c.cl.fine).abs() <= c.cl.error, "CL");
    assert!((four.cdi.fine - c.cdi.fine).abs() <= c.cdi.error, "CDi");
    // And the band is tight: below 0.1 % of CL.
    assert!(c.cl.error > 0.0 && c.cl.error < 1e-3 * c.cl.fine);
}

#[test]
fn refined_multiplies_the_counts() {
    let f = coarse();
    let r = refined(&f, 3);
    assert_eq!(r.surfaces[0].n_chord, 6);
    assert_eq!(r.surfaces[0].span.unwrap().n_span, 48);
    assert_eq!(r.surfaces[0].c_space, f.surfaces[0].c_space);
    let mut back = r.clone();
    back.surfaces[0].n_chord = 2;
    back.surfaces[0].span.as_mut().unwrap().n_span = 16;
    assert_eq!(back, f);
}

#[test]
fn estimate_arithmetic() {
    let e = Estimate::new(1.0, 1.5);
    assert_eq!((e.extrapolated, e.error), (2.0, 0.5));
    let e = Estimate::new(0.5, 0.25);
    assert_eq!((e.extrapolated, e.error), (0.0, 0.25));
}

/// T2829: one setup is for one Mach number.
#[test]
#[should_panic(expected = "the setup is for another Mach number or reference point")]
fn a_doubled_setup_refuses_another_mach_number() {
    let dir = std::path::Path::new(".");
    let (f, p) = (coarse(), point());
    let doubled = Doubled::new(&f, (dir, false), p.mach + 0.1, p.xyz_ref).unwrap();
    let mesh = volar_geom::mesh::Mesh::from_avl(&f, dir, false).unwrap();
    let totals = solve(&f, &mesh, &p, &[]).unwrap().totals;
    let _ = doubled.check(&p, &[], &totals);
}
