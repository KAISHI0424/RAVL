//! T1005: `Prepared::moved_to`, a setup about another reference point
//! without a new factorization (meshes without bodies). On b737, testdes
//! (controls, design variables) and vanilla, the moved setup's solutions
//! at several states equal a fresh setup's at the new point to 1e-12 of
//! the largest total (forces, moments, their unit, control and design
//! sensitivities). With bodies (bd, bd2, supra; T1006) the body source and
//! doublet strengths are shifted too, to the same 1e-12; a stale body
//! setup (body reference point not the setup's) is rebuilt fresh.
//! Moving back and forth returns to the start to round-off.

mod common;

use common::load_case;
use ravl_aero::{OperatingPoint, Prepared, Solution};
use ravl_geom::Vec3;

/// The totals and their sensitivities.
fn numbers(s: &Solution) -> Vec<f64> {
    let t = &s.totals;
    let v = |x: Vec3| [x.x, x.y, x.z];
    let mut out: Vec<f64> = v(t.loads.cf).into_iter().chain(v(t.loads.cm)).collect();
    out.extend([t.loads.cl, t.loads.cd, t.loads.cy]);
    for d in t.derivs.u.iter().chain(&t.derivs.d).chain(&t.derivs.g) {
        out.extend(v(d.cf));
        out.extend(v(d.cm));
    }
    out
}

fn states(xyz_ref: [f64; 3], mach: f64, n_controls: usize, cdref: f64) -> Vec<OperatingPoint> {
    [(0.03, 0.0, 0.0), (0.08, 0.04, 1.0), (-0.02, -0.05, -1.0)]
        .into_iter()
        .map(|(a, b, k)| OperatingPoint {
            alpha: a,
            beta: b,
            wrot: Vec3::new(0.02 * k, 0.015, -0.01 * k),
            delcon: vec![2.0 * k; n_controls],
            mach,
            xyz_ref,
            cdref,
        })
        .collect()
}

fn compare(a: &[f64], b: &[f64], what: &str) {
    assert_eq!(a.len(), b.len(), "{what}");
    let peak = b.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        assert!(
            (x - y).abs() <= 1e-12 * peak,
            "{what} item {i}: {x:e} vs {y:e} (peak {peak:e})"
        );
    }
}

#[test]
fn moved_setup_equals_a_fresh_one() {
    for name in ["b737", "testdes", "vanilla"] {
        let (case, mesh) = load_case(name);
        assert!(mesh.bodies.is_empty(), "{name}");
        let h = &case.avl.header;
        let deldes = vec![0.4; mesh.n_designs];
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        for dr in [[0.7, 0.0, 0.0], [-0.3, 0.2, 0.15]] {
            let r = [
                h.xyz_ref[0] + dr[0],
                h.xyz_ref[1] + dr[1],
                h.xyz_ref[2] + dr[2],
            ];
            let moved = prep.moved_to(&case.avl, &mesh, r).unwrap();
            let fresh = Prepared::new(&case.avl, &mesh, h.mach, r, r).unwrap();
            for (k, p) in states(r, h.mach, mesh.n_controls, h.cdp_used())
                .iter()
                .enumerate()
            {
                let what = format!("{name} dr {dr:?} state {k}");
                assert!(moved.serves(p), "{what}");
                let a = moved.solve(&case.avl, &mesh, p, &deldes).unwrap();
                let b = fresh.solve(&case.avl, &mesh, p, &deldes).unwrap();
                compare(&numbers(&a), &numbers(&b), &what);
                // The fast path from the moved setup too.
                let f = moved.solve_fast(&case.avl, &mesh, p, &deldes).unwrap();
                compare(&numbers(&f), &numbers(&b), &format!("{what} fast"));
            }
            // A wrong shift would show: the old setup at the new point's
            // states differs in the rate derivatives.
            let back = moved.moved_to(&case.avl, &mesh, h.xyz_ref).unwrap();
            for (k, p) in states(h.xyz_ref, h.mach, mesh.n_controls, 0.0)
                .iter()
                .enumerate()
            {
                let a = back.solve(&case.avl, &mesh, p, &deldes).unwrap();
                let b = prep.solve(&case.avl, &mesh, p, &deldes).unwrap();
                compare(
                    &numbers(&a),
                    &numbers(&b),
                    &format!("{name} back state {k}"),
                );
            }
        }
    }
}

#[test]
fn with_bodies_the_moved_setup_equals_a_fresh_one() {
    let mut checked = Vec::new();
    for name in ["bd", "bd2", "supra", "b737"] {
        let (case, mesh) = load_case(name);
        if mesh.bodies.is_empty() {
            continue;
        }
        checked.push(name);
        let h = &case.avl.header;
        let deldes = vec![0.4; mesh.n_designs];
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        for dr in [[0.5, 0.0, -0.1], [-0.3, 0.2, 0.15]] {
            let r = [
                h.xyz_ref[0] + dr[0],
                h.xyz_ref[1] + dr[1],
                h.xyz_ref[2] + dr[2],
            ];
            let moved = prep.moved_to(&case.avl, &mesh, r).unwrap();
            let fresh = Prepared::new(&case.avl, &mesh, h.mach, r, r).unwrap();
            for (k, p) in states(r, h.mach, mesh.n_controls, h.cdp_used())
                .iter()
                .enumerate()
            {
                let what = format!("{name} dr {dr:?} state {k}");
                let a = moved.solve(&case.avl, &mesh, p, &deldes).unwrap();
                let b = fresh.solve(&case.avl, &mesh, p, &deldes).unwrap();
                compare(&numbers(&a), &numbers(&b), &what);
            }
            let back = moved.moved_to(&case.avl, &mesh, h.xyz_ref).unwrap();
            for (k, p) in states(h.xyz_ref, h.mach, mesh.n_controls, 0.0)
                .iter()
                .enumerate()
            {
                let a = back.solve(&case.avl, &mesh, p, &deldes).unwrap();
                let b = prep.solve(&case.avl, &mesh, p, &deldes).unwrap();
                compare(
                    &numbers(&a),
                    &numbers(&b),
                    &format!("{name} back state {k}"),
                );
            }
        }
    }
    assert!(
        checked.contains(&"bd") && checked.contains(&"bd2"),
        "{checked:?}"
    );
}

#[test]
fn a_stale_body_setup_is_rebuilt_fresh() {
    // AVL's session keeps the first case's body reference point; such a
    // setup cannot be shifted, so moving it builds a fresh one.
    let (case, mesh) = load_case("bd");
    let h = &case.avl.header;
    let stale_ref = [h.xyz_ref[0] + 0.25, h.xyz_ref[1], h.xyz_ref[2]];
    let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, stale_ref).unwrap();
    let r = [h.xyz_ref[0] + 0.5, h.xyz_ref[1], h.xyz_ref[2] - 0.1];
    let moved = prep.moved_to(&case.avl, &mesh, r).unwrap();
    let fresh = Prepared::new(&case.avl, &mesh, h.mach, r, r).unwrap();
    for p in &states(r, h.mach, mesh.n_controls, h.cdp_used()) {
        let a = moved.solve(&case.avl, &mesh, p, &[]).unwrap();
        let b = fresh.solve(&case.avl, &mesh, p, &[]).unwrap();
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
    }
}
