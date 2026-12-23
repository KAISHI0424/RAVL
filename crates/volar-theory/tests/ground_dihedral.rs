//! T457: ground effect on the dihedral effect. A rectangular wing (AR 6,
//! both halves) with 2°, 4° and 6° dihedral at h/b 0.1 to 2 (root height)
//! above AVL's `IZsym = 1` ground plane: `Cl_β` over its free-air value
//! against the image lifting line ([`ground_lifting_line`]) with the
//! dihedral's antisymmetric twist `β Γ sign(η)`.
//!
//! Findings:
//! - The ground raises the dihedral effect (`Cl_β` ×1.15-1.19 at h/b 0.1,
//!   ×1.033-1.036 at 0.25), as it raises the roll damping (T456).
//! - The image lifting line matches the ratio within 0.3% from h/b 0.25
//!   up. At 0.1 the lattice is 4.2%, 2.4% and 1.0% above it at 2°, 4° and
//!   6°: the flat image model leaves out the chordwise ground effect,
//!   and the higher tips of the steeper dihedral feel less ground.
//! - Far from the ground the excess falls fast (×10 from h/b 0.5 to 1,
//!   ×11 from 1 to 2), like `Cl_p`'s: an antisymmetric load.
//! - In free air the lifting line overestimates `Cl_β/Γ` by 14-16% at
//!   AR 6 (the lattice gives 0.734-0.742 per radian against 0.851), the
//!   T418 finding (about 0.8/AR).

use std::path::Path;

use volar_aero::{OperatingPoint, moment_derivatives, references, solve, stability_rates, vinfab};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::ground_lifting_line;

const AR: f64 = 6.0;
const HEIGHTS: [f64; 5] = [0.1, 0.25, 0.5, 1.0, 2.0];

/// Wing of span 2 and chord 2/AR with `deg` dihedral, root `hb` spans
/// above the plane (`izsym` 1) or in free air (`izsym` 0).
fn wing(izsym: i32, hb: f64, deg: f64) -> String {
    let c = 2.0 / AR;
    let z_tip = deg.to_radians().tan();
    format!(
        "W\n0.0\n0 {izsym} {zsym}\n{} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n8 1.0 16 -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 1.0 {z_tip} {c} 0.0\n",
        2.0 * c,
        c / 4.0,
        zsym = -2.0 * hb
    )
}

/// `Cl_β` at α = 0.
fn cl_beta(text: &str) -> f64 {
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
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, 0.0, -1.0);
    let refs = references(&f.header);
    moment_derivatives(&s.totals, &vinfab(0.0, 0.0), &rates, 0.0, -1.0, refs)
        .cl
        .beta
}

/// Image lifting line `Cl` per radian of `β Γ`.
fn lifting_line(hb: f64) -> f64 {
    ground_lifting_line(|_| 1.0, AR, hb, |eta: f64| eta.signum(), 400).1
}

#[test]
fn ground_effect_on_the_dihedral_effect() {
    let free_ll = lifting_line(1e4);
    let ll: Vec<f64> = HEIGHTS
        .iter()
        .map(|&hb| lifting_line(hb) / free_ll)
        .collect();
    // (dihedral, free-air lattice/lifting line, h/b 0.1 lattice/image
    // lifting line), measured.
    for (deg, want_free, want_low) in [
        (2.0, 0.8619, 1.0422),
        (4.0, 0.8654, 1.0243),
        (6.0, 0.8711, 1.0101),
    ] {
        let g = f64::to_radians(deg);
        let free = cl_beta(&wing(0, 0.0, deg));
        assert!(free < 0.0, "{deg}: {free}");
        assert!(
            (free / g / free_ll - want_free).abs() < 1e-3,
            "{deg}: {}",
            free / g / free_ll
        );
        let ratios: Vec<f64> = HEIGHTS
            .iter()
            .map(|&hb| cl_beta(&wing(1, hb, deg)) / free)
            .collect();
        for (k, (&hb, (&r, &l))) in HEIGHTS.iter().zip(ratios.iter().zip(&ll)).enumerate() {
            assert!(r > 1.0, "{deg} {hb}: {r}");
            if k == 0 {
                assert!((r / l - want_low).abs() < 2e-3, "{deg} {hb}: {}", r / l);
            } else {
                assert!((r / l - 1.0).abs() < 3e-3, "{deg} {hb}: {}", r / l);
            }
        }
        // Falling fast towards free air.
        let e = |k: usize| ratios[k] - 1.0;
        assert!(e(2) / e(3) > 8.0 && e(3) / e(4) > 9.0, "{deg}: {ratios:?}");
    }
}
