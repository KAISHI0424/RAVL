//! T2079: aileron adverse yaw near the ground.
//!
//! The aileron wing of T2077 (flat AR 8, span 2, both halves, 8 equally
//! spaced chordwise vortices, 24 strips per half wing, ailerons on the
//! outer 30% hinged at 0.7 chord, `SgnDup` −1) at α 2°, 4° and 6° over
//! AVL's ground plane at h/c 0.25 and 1 and in free air. From AVL's
//! control sensitivities in standard stability axes: `CL`, `Cl_δa`,
//! `Cn_δa` and the adverse-yaw ratio `Cn_δa/(CL Cl_δa)`, which lifting
//! line theory makes independent of α (T432).
//!
//! Findings:
//! - In free air the ratio is −0.1501 to −0.1506 from α 2° to 6°
//!   (spread 0.4%), as T432 found on its wing.
//! - The ground cuts the adverse yaw much more than the roll power
//!   rises: the ratio is ×0.784 of free air at h/c 1 and ×0.437 at
//!   h/c 0.25 (α 2°). The yaw comes from the induced drag of the
//!   antisymmetric load against the symmetric one, and the ground cuts
//!   induced drag (T2069 cut the wing's `CDi/CL²` ×0.60 and ×0.26).
//! - The ratio stays constant in α within 0.5% at h/c 1 but drifts by
//!   2.9% at h/c 0.25, where `Cl_δa` itself falls 9% from 2° to 6° (the
//!   flap-α interaction of T2055 and T2057).

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const AR: f64 = 8.0;

/// `(CL, Cl_δa, Cn_δa)` (per radian, standard stability axes) at `alpha`
/// degrees, ground `hc` chords below (None: free air).
fn run(hc: Option<f64>, alpha: f64) -> (f64, f64, f64) {
    let c = 2.0 / AR;
    let header = match hc {
        Some(h) => format!("0 1 {}", -h * c),
        None => "0 0 0.0".to_string(),
    };
    let control = "CONTROL\naileron 1.0 0.7 0.0 0.0 0.0 -1.0\n";
    let text = format!(
        "W\n0.0\n{header}\n{} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n8 0.0 24 -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 0.7 0.0 {c} 0.0\n{control}\
         SECTION\n0.0 1.0 0.0 {c} 0.0\n{control}",
        2.0 * c,
        0.25 * c,
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let a = alpha.to_radians();
    let op = OperatingPoint {
        alpha: a,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let t = solve(&f, &mesh, &op, &[]).unwrap().totals;
    let cm = t.derivs.d[0].cm;
    let (roll, yaw) = (-cm.x, -cm.z);
    let (ca, sa) = (a.cos(), a.sin());
    let per_rad = 1f64.to_radians().recip();
    (
        t.loads.cl,
        (roll * ca + yaw * sa) * per_rad,
        (yaw * ca - roll * sa) * per_rad,
    )
}

#[test]
fn adverse_yaw_near_the_ground() {
    // (h/c, ratio at α 2°, 4°, 6°)
    let want = [
        (Some(0.25), [-0.06550, -0.06476, -0.06362]),
        (Some(1.0), [-0.11771, -0.11797, -0.11828]),
        (None, [-0.15006, -0.15026, -0.15061]),
    ];
    let free_ratio = want[2].1[0];
    for (hc, w) in want {
        let r: Vec<f64> = [2.0, 4.0, 6.0]
            .iter()
            .map(|&a| {
                let (cl, cld, cnd) = run(hc, a);
                let ratio = cnd / (cl * cld);
                println!("h/c {hc:?} alpha {a}: CL {cl:.5} Cl_da {cld:.5} Cn_da {cnd:.6} ratio {ratio:.5}");
                ratio
            })
            .collect();
        let spread = (r[2] - r[0]) / r[0];
        println!(
            "h/c {hc:?}: spread {spread:.4}, over free air {:.4}",
            r[0] / free_ratio
        );
        for (got, want) in r.iter().zip(w) {
            assert!((got - want).abs() < 5e-5, "h/c {hc:?}: {r:?}");
        }
        // The row: constant in α within 5% at each height.
        assert!(spread.abs() < 0.05, "h/c {hc:?}: {spread}");
    }
}
