//! T985: `Prepared::vortex_forces_batch`, each vortex's force at many
//! states in parallel over the states.
//!
//! - On bd (bodies) and supra (controls and design variables), a batch of
//!   36 states (alpha, beta, rates and deflections on a grid) equals a
//!   serial loop of `vortex_forces_fast` bit for bit, in order.
//! - A batch of one equals a single call; an empty batch is empty; a state
//!   whose deflections do not fit the mesh gets its own error and leaves
//!   the others' results alone.

mod common;

use common::load_case;
use volar_aero::{OperatingPoint, Prepared, SolveError, VortexForce};
use volar_geom::Vec3;

fn text(r: &Result<Vec<VortexForce>, SolveError>) -> String {
    format!("{r:?}")
}

fn check(name: &str, deldes_value: f64) -> usize {
    let (case, mesh) = load_case(name);
    let h = &case.avl.header;
    let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let deldes = vec![deldes_value; mesh.n_designs];
    let dtr = std::f64::consts::PI / 180.0;
    let mut points = Vec::new();
    for (i, alpha) in [-4.0, 0.0, 3.0, 8.0].into_iter().enumerate() {
        for (j, beta) in [-5.0, 0.0, 6.0].into_iter().enumerate() {
            for k in 0..3 {
                let s = (i + j + k) as f64;
                points.push(OperatingPoint {
                    alpha: alpha * dtr,
                    beta: beta * dtr,
                    wrot: Vec3::new(0.01 * k as f64, -0.02 + 0.01 * j as f64, 0.005 * i as f64),
                    delcon: (0..mesh.n_controls).map(|n| (s - n as f64) * 1.5).collect(),
                    mach: h.mach,
                    xyz_ref: h.xyz_ref,
                    cdref: h.cdp_used(),
                });
            }
        }
    }
    let batch = prep.vortex_forces_batch(&mesh, &points, &deldes);
    assert_eq!(batch.len(), points.len(), "{name}");
    for (k, (p, b)) in points.iter().zip(&batch).enumerate() {
        let forces = b
            .as_ref()
            .unwrap_or_else(|e| panic!("{name} state {k}: {e:?}"));
        assert_eq!(forces.len(), mesh.vortices.len(), "{name} state {k}");
        let serial = prep.vortex_forces_fast(&mesh, p, &deldes);
        assert_eq!(text(b), text(&serial), "{name} state {k}: batch vs serial");
    }
    // The states differ, so the batch is not one result repeated.
    assert_ne!(text(&batch[0]), text(&batch[1]), "{name}");
    // One state, no state.
    let one = prep.vortex_forces_batch(&mesh, &points[5..6], &deldes);
    assert_eq!(one.len(), 1);
    assert_eq!(text(&one[0]), text(&batch[5]), "{name}: batch of one");
    assert!(prep.vortex_forces_batch(&mesh, &[], &deldes).is_empty());
    // A state with one deflection too many fails alone.
    let mut bad = points[..3].to_vec();
    bad[1].delcon.push(1.0);
    let r = prep.vortex_forces_batch(&mesh, &bad, &deldes);
    assert!(
        matches!(r[1], Err(SolveError::Deflections { .. })),
        "{name}: {:?}",
        r[1].as_ref().err()
    );
    assert_eq!(text(&r[0]), text(&batch[0]), "{name}");
    assert_eq!(text(&r[2]), text(&batch[2]), "{name}");
    points.len()
}

#[test]
fn a_batch_equals_the_serial_loop_with_bodies() {
    let (_, mesh) = load_case("bd");
    assert!(!mesh.bodies.is_empty(), "bd has bodies");
    assert_eq!(check("bd", 0.0), 36);
}

#[test]
fn a_batch_equals_the_serial_loop_with_controls_and_designs() {
    let (_, mesh) = load_case("supra");
    assert!(mesh.n_controls > 0 && mesh.n_designs > 0, "supra");
    assert_eq!(check("supra", 0.8), 36);
}
