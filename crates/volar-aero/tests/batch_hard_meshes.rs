//! T1282: several flight states on one `Prepared` setup on the two
//! meshes whose off-glibc results move most (T820, T835): `gap` (closely
//! stacked wing halves) and `h` (its side-velocity unit is round-off
//! noise). For 5 states each (alpha, beta, rates):
//!
//! - `Prepared::solve` of each state, in any order, gives the totals,
//!   Trefftz-plane values and strip forces of one fresh `exec::solve` per
//!   state bit for bit (the setup keeps nothing from one state to the
//!   next);
//! - `solve_batch` equals a serial loop of `solve_fast` bit for bit, and
//!   the fast path's totals equal the fresh solve's to 1e-11 of the peak.

mod common;

use common::load_case;
use volar_aero::exec::{OperatingPoint, Prepared, solve};
use volar_geom::Vec3;

fn states(h: &volar_io::avl::Header, n_controls: usize) -> Vec<OperatingPoint> {
    let dtr = std::f64::consts::PI / 180.0;
    [
        (0.0, 0.0, [0.0, 0.0, 0.0]),
        (4.0, 0.0, [0.0, 0.0, 0.0]),
        (6.0, -3.0, [0.02, 0.0, -0.01]),
        (-2.0, 5.0, [0.0, 0.03, 0.0]),
        (10.0, 2.0, [-0.01, 0.01, 0.02]),
    ]
    .iter()
    .map(|&(a, b, w)| OperatingPoint {
        alpha: a * dtr,
        beta: b * dtr,
        wrot: Vec3::new(w[0], w[1], w[2]),
        delcon: vec![0.0; n_controls],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: h.cdp_used(),
    })
    .collect()
}

fn totals(t: &volar_aero::totals::Totals) -> Vec<f64> {
    let l = &t.loads;
    vec![
        l.cf.x, l.cf.y, l.cf.z, l.cm.x, l.cm.y, l.cm.z, l.cl, l.cd, l.cy, t.cdv,
    ]
}

fn check(name: &str) {
    let (case, mesh) = load_case(name);
    let h = &case.avl.header;
    let deldes = vec![0.0; mesh.n_designs];
    let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let points = states(h, mesh.n_controls);
    let fresh: Vec<_> = points
        .iter()
        .map(|p| solve(&case.avl, &mesh, p, &deldes).unwrap())
        .collect();
    // Forward and backward through the states on the one setup.
    let order: Vec<usize> = (0..points.len()).chain((0..points.len()).rev()).collect();
    for k in order {
        let s = prep.solve(&case.avl, &mesh, &points[k], &deldes).unwrap();
        let f = &fresh[k];
        assert_eq!(
            format!("{:?}", s.totals),
            format!("{:?}", f.totals),
            "{name} {k}"
        );
        assert_eq!(
            format!("{:?}", s.far_field),
            format!("{:?}", f.far_field),
            "{name} {k}"
        );
        assert_eq!(
            format!("{:?}", s.strips),
            format!("{:?}", f.strips),
            "{name} {k}"
        );
    }
    let batch = prep.solve_batch(&case.avl, &mesh, &points, &deldes);
    for (k, (b, p)) in batch.iter().zip(&points).enumerate() {
        let serial = prep.solve_fast(&case.avl, &mesh, p, &deldes);
        assert_eq!(format!("{b:?}"), format!("{serial:?}"), "{name} {k}");
        let (bt, ft) = (
            totals(&b.as_ref().unwrap().totals),
            totals(&fresh[k].totals),
        );
        let peak = ft.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        for (x, y) in bt.iter().zip(&ft) {
            assert!(
                (x - y).abs() <= 1e-11 * peak,
                "{name} {k}: {bt:?} vs {ft:?}"
            );
        }
    }
}

#[test]
fn gap_states_on_one_setup() {
    check("gap");
}

#[test]
fn h_states_on_one_setup() {
    check("h");
}
