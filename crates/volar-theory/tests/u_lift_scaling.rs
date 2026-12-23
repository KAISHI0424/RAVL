//! T498: how the dihedral wing's induced normal force (T496, T497)
//! scales. AR 6 rectangles (span 2, chord 1/3, 32 equal strips per side,
//! 4 chordwise vortices, `YDUPLICATE`) with 5°, 10°, 20° and 30°
//! dihedral, α from 0.05 to 0.3 rad. On these wings the induced normal
//! force is all from the streamwise velocity u (T496), so
//! `Fz_u = (CL + CD tan α − CL_ff) cos α`.
//!
//! Findings:
//! - Fz_u is quadratic in the circulation like the induced drag:
//!   `k = Fz_u / CL_ff²` is constant over α to 1e-12 on each wing.
//! - k grows in proportion to the dihedral angle itself (in radians)
//!   to 0.4%: k / Γ = 0.0549, 0.0549, 0.0550, 0.0551 for 5°, 10°, 20°,
//!   30° (k = 0.0048, 0.0096, 0.0192, 0.0289), while k / sin Γ drifts
//!   from 0.0550 to 0.0577 and k / tan Γ from 0.0548 to 0.0500. It adds
//!   k·CL² to the near-field normal force: 0.4% of CL at CL 0.4 and 10°
//!   dihedral.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

fn dihedral(deg: f64) -> String {
    let c = 1.0 / 3.0;
    format!(
        "W\n0.0\n0 0 0.0\n{} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n\
         4 1.0 32 0.0\nYDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 {c} 0.0\n\
         SECTION\n0.0 1.0 {} {c} 0.0\n",
        2.0 * c,
        deg.to_radians().tan()
    )
}

/// `(Fz_u, CL_ff)` at `alpha`.
fn fz_u(text: &str, alpha: f64) -> (f64, f64) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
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
    let (t, ff) = (&s.totals.loads, &s.far_field.value);
    ((t.cl + t.cd * alpha.tan() - ff.cl) * alpha.cos(), ff.cl)
}

#[test]
fn induced_normal_force_is_quadratic_in_lift() {
    let mut ks = Vec::new();
    for deg in [5.0f64, 10.0, 20.0, 30.0] {
        let text = dihedral(deg);
        let mut k0 = None;
        for alpha in [0.05, 0.1, 0.15, 0.2, 0.3] {
            let (fz, clff) = fz_u(&text, alpha);
            let k = fz / (clff * clff);
            let first: f64 = *k0.get_or_insert(k);
            assert!(
                (k / first - 1.0).abs() < 1e-10,
                "{deg} alpha {alpha}: {k} vs {first}"
            );
        }
        let k = k0.unwrap();
        println!(
            "dihedral {deg}: k {k:.5}, k / angle {:.5}, k / sin {:.5}",
            k / deg.to_radians(),
            k / deg.to_radians().sin()
        );
        ks.push((deg, k));
    }
    for w in ks.windows(2) {
        assert!(w[1].1 > w[0].1, "{ks:?}");
    }
    for (deg, k) in &ks {
        let r = k / deg.to_radians();
        assert!((0.0547..0.0553).contains(&r), "{deg}: {r}");
    }
}
