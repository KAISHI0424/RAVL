//! T2001: the sign of the streamwise-induced normal force (T496-T2000)
//! under anhedral and gull geometry. AR 6 planforms (span 2, chord 1/3,
//! nc 4, 32 equal strips per side, `YDUPLICATE`) at α = 0.1, Fz_u =
//! (CL + CD tan α − CL_ff) cos α (T498).
//!
//! Findings:
//! - Anhedral reverses it exactly: −10° gives −Fz_u of the 10° dihedral
//!   wing to 1e-12 (the z mirror of the dihedral wing at −α, and Fz_u is
//!   quadratic in lift), and an inverted gull gives −Fz_u of the gull.
//! - Fz_u is made at the bends, and roughly adds up bend by bend: the
//!   10° dihedral wing (one 20° bend at the root) gives 1.71e-3; with the
//!   outer wing flattened from y = 0.3 (root bend plus a −10° bend on each
//!   side) 1.30e-4; with only the tips bent up 10° from y = 0.7, 9.56e-4.
//!   The gull (10° to y = 0.3, then −5°, so a −15° bend) gives −6.69e-4,
//!   negative: its outboard bends turn the wing down and weigh more than
//!   the root bend. Scaling the y = 0.3 bend from −10° to −15° predicts
//!   −6.58e-4, 1.5% off.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const ALPHA: f64 = 0.1;

/// Sections at `(y, z)`, chord 1/3, nc 4, 32 equal strips per side.
fn wing(sections: &[(f64, f64)]) -> String {
    let c = 1.0 / 3.0;
    let mut t = format!(
        "W\n0.0\n0 0 0.0\n{} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n\
         4 1.0 32 0.0\nYDUPLICATE\n0.0\n",
        2.0 * c
    );
    for (y, z) in sections {
        t += &format!("SECTION\n0.0 {y} {z} {c} 0.0\n");
    }
    t
}

/// `Fz_u` of `text`.
fn fz_u(text: &str) -> f64 {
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
    let (t, ff) = (&s.totals.loads, &s.far_field.value);
    (t.cl + t.cd * ALPHA.tan() - ff.cl) * ALPHA.cos()
}

fn tan(deg: f64) -> f64 {
    deg.to_radians().tan()
}

#[test]
fn anhedral_reverses_the_force() {
    let up = fz_u(&wing(&[(0.0, 0.0), (1.0, tan(10.0))]));
    let down = fz_u(&wing(&[(0.0, 0.0), (1.0, -tan(10.0))]));
    let z = 0.3 * tan(10.0);
    let gull = fz_u(&wing(&[(0.0, 0.0), (0.3, z), (1.0, z - 0.7 * tan(5.0))]));
    let inverted = fz_u(&wing(&[(0.0, 0.0), (0.3, -z), (1.0, -z + 0.7 * tan(5.0))]));
    println!("dihedral {up:.6e} anhedral {down:.6e} gull {gull:.6e} inverted {inverted:.6e}");
    assert!(up > 0.0 && (down / up + 1.0).abs() < 1e-12, "{up} {down}");
    assert!(
        gull < 0.0 && (inverted / gull + 1.0).abs() < 1e-12,
        "{gull} {inverted}"
    );
}

#[test]
fn bends_add_up() {
    let z = 0.3 * tan(10.0);
    let dihedral = fz_u(&wing(&[(0.0, 0.0), (1.0, tan(10.0))]));
    let flattened = fz_u(&wing(&[(0.0, 0.0), (0.3, z), (1.0, z)]));
    let tips = fz_u(&wing(&[(0.0, 0.0), (0.7, 0.0), (1.0, 0.3 * tan(10.0))]));
    let gull = fz_u(&wing(&[(0.0, 0.0), (0.3, z), (1.0, z - 0.7 * tan(5.0))]));
    let predicted = dihedral + 1.5 * (flattened - dihedral);
    println!(
        "dihedral {dihedral:.4e} flattened {flattened:.4e} tips {tips:.4e} \
         gull {gull:.4e} predicted {predicted:.4e}"
    );
    assert!((1.70e-3..1.72e-3).contains(&dihedral), "{dihedral}");
    assert!((1.2e-4..1.4e-4).contains(&flattened), "{flattened}");
    assert!((9.4e-4..9.7e-4).contains(&tips), "{tips}");
    assert!(
        (gull / predicted - 1.0).abs() < 0.03,
        "{gull} vs {predicted}"
    );
}
