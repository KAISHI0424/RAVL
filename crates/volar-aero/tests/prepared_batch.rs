//! T791 (improvement plan B3b): `Prepared::solve_batch`, the fast solve of
//! many states, in parallel over the states.
//!
//! - On bd (bodies) and supra (controls and design variables), a batch
//!   of 48 states (alpha, beta, rates and deflections on a grid) equals
//!   a serial loop of `solve_fast` bit for bit, in order.
//! - A batch of one equals a single `solve_fast`; an empty batch is
//!   empty; a state whose deflections do not fit the mesh gets its own
//!   error and leaves the others' results alone.
//! - On b737 (release builds only), the states per second are printed
//!   (the cost budget itself is T793's benchmark).

mod common;

use common::load_case;
use volar_aero::{OperatingPoint, Prepared, Solution, SolveError};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::case::Case;

fn text(r: &Result<Solution, SolveError>) -> String {
    format!("{r:?}")
}

/// 48 states about the file's Mach number and reference point.
fn grid(case: &Case, mesh: &Mesh) -> Vec<OperatingPoint> {
    let h = &case.avl.header;
    let dtr = std::f64::consts::PI / 180.0;
    let mut out = Vec::new();
    for (i, alpha) in [-4.0, 0.0, 3.0, 8.0].into_iter().enumerate() {
        for (j, beta) in [-5.0, 0.0, 6.0].into_iter().enumerate() {
            for k in 0..4 {
                let s = (i + j + k) as f64;
                out.push(OperatingPoint {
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
    out
}

fn check(name: &str, deldes_value: f64) -> usize {
    let (case, mesh) = load_case(name);
    let h = &case.avl.header;
    let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let deldes = vec![deldes_value; mesh.n_designs];
    let points = grid(&case, &mesh);
    let batch = prep.solve_batch(&case.avl, &mesh, &points, &deldes);
    assert_eq!(batch.len(), points.len(), "{name}");
    for (k, (p, b)) in points.iter().zip(&batch).enumerate() {
        assert!(b.is_ok(), "{name} state {k}: {b:?}");
        let serial = prep.solve_fast(&case.avl, &mesh, p, &deldes);
        assert_eq!(text(b), text(&serial), "{name} state {k}: batch vs serial");
    }
    // One state, no state.
    let one = prep.solve_batch(&case.avl, &mesh, &points[5..6], &deldes);
    assert_eq!(one.len(), 1);
    assert_eq!(text(&one[0]), text(&batch[5]), "{name}: batch of one");
    assert!(prep.solve_batch(&case.avl, &mesh, &[], &deldes).is_empty());
    // A state with one deflection too many fails alone.
    let mut bad = points[..3].to_vec();
    bad[1].delcon.push(1.0);
    let r = prep.solve_batch(&case.avl, &mesh, &bad, &deldes);
    assert!(
        matches!(r[1], Err(SolveError::Deflections { .. })),
        "{name}: {:?}",
        r[1]
    );
    assert_eq!(text(&r[0]), text(&batch[0]), "{name}");
    assert_eq!(text(&r[2]), text(&batch[2]), "{name}");
    points.len()
}

#[test]
fn a_batch_equals_the_serial_loop_with_bodies() {
    let (_, mesh) = load_case("bd");
    assert!(!mesh.bodies.is_empty(), "bd has bodies");
    assert_eq!(check("bd", 0.0), 48);
}

#[test]
fn a_batch_equals_the_serial_loop_with_controls_and_designs() {
    let (_, mesh) = load_case("supra");
    assert!(mesh.n_controls > 0 && mesh.n_designs > 0, "supra has both");
    assert_eq!(check("supra", 0.5), 48);
}

#[test]
fn b737_states_per_second() {
    if cfg!(debug_assertions) {
        eprintln!("timing is printed in release builds only");
        return;
    }
    let (case, mesh) = load_case("b737");
    let h = &case.avl.header;
    let t = std::time::Instant::now();
    let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let _ = prep.unit_velocities();
    let setup = t.elapsed().as_secs_f64();
    let points = grid(&case, &mesh);
    let deldes = vec![0.0; mesh.n_designs];
    let t = std::time::Instant::now();
    let batch = prep.solve_batch(&case.avl, &mesh, &points, &deldes);
    let dt = t.elapsed().as_secs_f64();
    assert!(batch.iter().all(Result::is_ok));
    eprintln!(
        "b737: setup {:.0} ms, {} states in {:.1} ms ({:.0} states/s)",
        setup * 1e3,
        points.len(),
        dt * 1e3,
        points.len() as f64 / dt
    );
}
