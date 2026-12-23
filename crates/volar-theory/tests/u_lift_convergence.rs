//! T2000: chordwise convergence of the dihedral wing's streamwise-induced
//! normal force (T499). AR 6 rectangle (span 2, chord 1/3, 32 equal
//! strips per side, `YDUPLICATE`) with 10° dihedral at α = 0.1;
//! `k / Γ = Fz_u / CL_ff² / Γ` with Fz_u = (CL + CD tan α − CL_ff) cos α
//! (T498).
//!
//! Findings:
//! - k / Γ keeps falling but levels off fast: 0.05110, 0.05046, 0.05026,
//!   0.05017, 0.05016 for nc 8, 12, 16, 24, 32. The change per doubling
//!   shrinks from 8.3e-4 (8 to 16) to 1.1e-4 (16 to 32), a ratio of 1/8,
//!   so the limit is 0.05014.
//! - T499's guess of 0.049 from nc 1 to 8 (ratios 0.45, 0.33) was 2.3%
//!   low: the convergence speeds up past nc 8. The acceptance's "within 2%
//!   of 0.049" does not hold; nc 16 and 32 are within 0.25% of the limit.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const ALPHA: f64 = 0.1;
const DIHEDRAL: f64 = 10.0;

fn k_over_angle(nc: u32) -> f64 {
    let c = 1.0 / 3.0;
    let text = format!(
        "W\n0.0\n0 0 0.0\n{} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n\
         {nc} 1.0 32 0.0\nYDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 {c} 0.0\n\
         SECTION\n0.0 1.0 {} {c} 0.0\n",
        2.0 * c,
        DIHEDRAL.to_radians().tan()
    );
    let f = parse_avl(&text).unwrap();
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
    let fz = (t.cl + t.cd * ALPHA.tan() - ff.cl) * ALPHA.cos();
    fz / (ff.cl * ff.cl) / DIHEDRAL.to_radians()
}

#[test]
fn falls_from_nc_8_to_12() {
    let (k8, k12) = (k_over_angle(8), k_over_angle(12));
    println!("nc 8: {k8:.6}, nc 12: {k12:.6}");
    assert!((0.0510..0.0512).contains(&k8) && (0.0504..0.0506).contains(&k12));
}

#[cfg(feature = "theory-slow")]
#[test]
fn levels_off_by_nc_32() {
    let k: Vec<f64> = [8, 16, 32].iter().map(|&nc| k_over_angle(nc)).collect();
    let (d1, d2) = (k[0] - k[1], k[1] - k[2]);
    let limit = k[2] - d2 * d2 / (d1 - d2);
    println!(
        "nc 8, 16, 32: {k:?}; ratio {:.3}; limit {limit:.6}",
        d2 / d1
    );
    assert!(d1 > 0.0 && d2 > 0.0 && d2 / d1 < 0.2, "{k:?}");
    assert!((0.05010..0.05020).contains(&limit), "{limit}");
    for &x in &k[1..] {
        assert!((x / limit - 1.0).abs() < 0.0025, "{x} vs {limit}");
    }
}
