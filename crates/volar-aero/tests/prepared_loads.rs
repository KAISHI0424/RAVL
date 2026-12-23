//! T993: `Prepared::loads`, every load of a state. On bd (bodies),
//! testcdcl-section (viscous drag) and plane the surface, viscous and
//! body loads come in that order with the counts of their own functions,
//! and those of surfaces in the totals plus the bodies' sum to `CFTOT`
//! and `CMTOT` (`CDo` set to zero, so no baseline drag; testcdcl-section's
//! `IYSYM = 1` image half added as AERO adds it) to 1e-12 of the largest. A deflection count that does not fit gives the solve's error.

mod common;

use common::load_case;
use volar_aero::loads::Load;
use volar_aero::{OperatingPoint, Prepared, SolveError, references};
use volar_geom::Vec3;

#[test]
fn loads_sum_to_the_totals() {
    for name in ["bd", "testcdcl-section", "plane"] {
        let (case, mesh) = load_case(name);
        let h = &case.avl.header;
        let refs = references(h);
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        let deldes = vec![0.0; mesh.n_designs];
        for (alpha, k) in [(3.0f64, 0.0f64), (-2.0, 1.0), (7.0, -1.0)] {
            let what = format!("{name} alpha {alpha}");
            let p = OperatingPoint {
                alpha: alpha.to_radians(),
                beta: (3.0 * k).to_radians(),
                wrot: Vec3::new(0.02 * k, -0.01, 0.01 * k),
                delcon: vec![k; mesh.n_controls],
                mach: h.mach,
                xyz_ref: h.xyz_ref,
                cdref: 0.0,
            };
            let sol = prep.solve(&case.avl, &mesh, &p, &deldes).unwrap();
            let loads = prep.loads(&mesh, &p, &deldes).unwrap();
            // Order and counts.
            let kind = |l: &Load| match l {
                Load::Surface(_) => 0,
                Load::Viscous(_) => 1,
                Load::Body(_) => 2,
                Load::Couple(_) => 3,
            };
            assert!(
                loads.windows(2).all(|w| kind(&w[0]) <= kind(&w[1])),
                "{what}"
            );
            let count = |c| loads.iter().filter(|l| kind(l) == c).count();
            assert_eq!(count(0), mesh.vortices.len(), "{what}");
            assert_eq!(
                count(1),
                mesh.strips.iter().filter(|s| s.viscous).count(),
                "{what}"
            );
            assert_eq!(count(2), prep.body_loads(&p).len(), "{what}");
            // Sums.
            let (mut f, mut m) = ([0.0f64; 3], [0.0f64; 3]);
            for l in &loads {
                let (point, force) = match l {
                    Load::Surface(l) if mesh.surfaces[l.surface].in_total_loads => {
                        (l.point, l.force)
                    }
                    Load::Viscous(l) if mesh.surfaces[l.surface].in_total_loads => {
                        (l.point, l.force)
                    }
                    Load::Body(l) => (l.point, l.force),
                    _ => continue,
                };
                let r = [
                    point.x - h.xyz_ref[0],
                    point.y - h.xyz_ref[1],
                    point.z - h.xyz_ref[2],
                ];
                let g = [force.x, force.y, force.z];
                for k in 0..3 {
                    f[k] += g[k];
                }
                m[0] += r[1] * g[2] - r[2] * g[1];
                m[1] += r[2] * g[0] - r[0] * g[2];
                m[2] += r[0] * g[1] - r[1] * g[0];
            }
            let t = &sol.totals.loads;
            let s = refs.sref;
            let want = [
                t.cf.x * s,
                t.cf.y * s,
                t.cf.z * s,
                t.cm.x * s * refs.bref,
                t.cm.y * s * refs.cref,
                t.cm.z * s * refs.bref,
            ];
            // AERO adds the y symmetry plane's image half.
            let got = if h.iysym == 1 {
                [2.0 * f[0], 0.0, 2.0 * f[2], 0.0, 2.0 * m[1], 0.0]
            } else {
                [f[0], f[1], f[2], m[0], m[1], m[2]]
            };
            let peak = want.iter().fold(0.0f64, |a, x| a.max(x.abs()));
            assert!(peak > 1e-6, "{what}");
            for k in 0..6 {
                assert!(
                    (got[k] - want[k]).abs() <= 1e-12 * peak,
                    "{what} item {k}: {:e} vs {:e}",
                    got[k],
                    want[k]
                );
            }
        }
    }
}

#[test]
fn bad_deflections_give_the_solve_error() {
    let (case, mesh) = load_case("supra");
    let h = &case.avl.header;
    let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let p = OperatingPoint {
        alpha: 0.05,
        beta: 0.0,
        wrot: Vec3::new(0.0, 0.0, 0.0),
        delcon: vec![0.0; mesh.n_controls + 1],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: 0.0,
    };
    let deldes = vec![0.0; mesh.n_designs];
    let e = prep.loads(&mesh, &p, &deldes).unwrap_err();
    assert!(matches!(e, SolveError::Deflections { .. }), "{e:?}");
    assert_eq!(
        format!("{e:?}"),
        format!(
            "{:?}",
            prep.solve(&case.avl, &mesh, &p, &deldes).unwrap_err()
        )
    );
}
