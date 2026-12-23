//! T984: `Prepared::vortex_forces_fast` (velocities from the unit
//! solutions' velocities) equals `Prepared::vortex_forces` to 1e-12 of the
//! largest value of each kind (force, unit, control and design
//! sensitivities, DCP and theirs) on six samples (wings, bodies, controls
//! and design variables) at states with angles, rates and deflections.
//! Wrong deflection counts give the same error as the exact path.

mod common;

use common::load_case;
use volar_aero::{OperatingPoint, Prepared, SolveError};
use volar_geom::Vec3;

const SAMPLES: [&str; 6] = ["vanilla", "plane", "b737", "bd", "supra", "sub"];

fn peak(v: impl Iterator<Item = f64>) -> f64 {
    v.fold(0.0f64, |m, x| m.max(x.abs()))
}

fn vec(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

#[test]
fn fast_forces_equal_exact_forces() {
    let dtr = std::f64::consts::PI / 180.0;
    let mut compared = 0;
    for name in SAMPLES {
        let (case, mesh) = load_case(name);
        let h = &case.avl.header;
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        let deldes: Vec<f64> = (0..mesh.n_designs).map(|k| 0.7 - 0.4 * k as f64).collect();
        for (alpha, beta, k) in [(3.0, 0.0, 0.0), (-2.0, 4.0, 1.0), (8.0, -3.0, -1.0)] {
            let point = OperatingPoint {
                alpha: alpha * dtr,
                beta: beta * dtr,
                wrot: Vec3::new(0.02 * k, -0.03 * k, 0.01),
                delcon: (0..mesh.n_controls).map(|n| k * (1.5 + n as f64)).collect(),
                mach: h.mach,
                xyz_ref: h.xyz_ref,
                cdref: h.cdp_used(),
            };
            let what = format!("{name} alpha {alpha}");
            let exact = prep.vortex_forces(&mesh, &point, &deldes).unwrap();
            let fast = prep.vortex_forces_fast(&mesh, &point, &deldes).unwrap();
            assert_eq!(exact.len(), mesh.vortices.len(), "{what}");
            assert_eq!(fast.len(), exact.len(), "{what}");
            // Each kind of value against its own peak.
            type Pick = fn(&volar_aero::VortexForce) -> Vec<f64>;
            let kinds: [(&str, Pick); 8] = [
                ("force", |f| vec(f.force).to_vec()),
                ("force_u", |f| {
                    f.force_u.iter().flat_map(|v| vec(*v)).collect()
                }),
                ("force_d", |f| {
                    f.force_d.iter().flat_map(|v| vec(*v)).collect()
                }),
                ("force_g", |f| {
                    f.force_g.iter().flat_map(|v| vec(*v)).collect()
                }),
                ("dcp", |f| vec![f.dcp]),
                ("dcp_u", |f| f.dcp_u.to_vec()),
                ("dcp_d", |f| f.dcp_d.clone()),
                ("dcp_g", |f| f.dcp_g.clone()),
            ];
            for (kind, pick) in kinds {
                let p = peak(exact.iter().flat_map(pick));
                for (i, (e, f)) in exact.iter().zip(&fast).enumerate() {
                    let (e, f) = (pick(e), pick(f));
                    assert_eq!(e.len(), f.len(), "{what} {kind} {i}");
                    for (a, b) in e.iter().zip(&f) {
                        assert!(
                            (a - b).abs() <= 1e-12 * p,
                            "{what}: vortex {i} {kind} {a:e} vs {b:e} (peak {p:e})"
                        );
                        compared += 1;
                    }
                }
            }
            assert!(peak(exact.iter().map(|f| f.force.z)) > 1e-6, "{what}");
        }
    }
    assert!(compared > 100_000, "{compared}");
}

#[test]
fn deflection_errors_match_the_exact_path() {
    let (case, mesh) = load_case("supra");
    let h = &case.avl.header;
    let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let point = OperatingPoint {
        alpha: 0.05,
        beta: 0.0,
        wrot: Vec3::new(0.0, 0.0, 0.0),
        delcon: vec![0.0; mesh.n_controls + 1],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: h.cdp_used(),
    };
    let deldes = vec![0.0; mesh.n_designs];
    let text = |r: Result<Vec<volar_aero::VortexForce>, SolveError>| format!("{:?}", r.err());
    let exact = text(prep.vortex_forces(&mesh, &point, &deldes));
    assert!(exact.contains("Deflections"), "{exact}");
    assert_eq!(text(prep.vortex_forces_fast(&mesh, &point, &deldes)), exact);
    let wrong_des = vec![0.0; mesh.n_designs + 2];
    let mut ok = point.clone();
    ok.delcon.pop();
    let exact = text(prep.vortex_forces(&mesh, &ok, &wrong_des));
    assert!(exact.contains("Deflections"), "{exact}");
    assert_eq!(text(prep.vortex_forces_fast(&mesh, &ok, &wrong_des)), exact);
}
