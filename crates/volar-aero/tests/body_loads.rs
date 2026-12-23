//! T990: the bodies' loads for the FEM export. On bd, bd2 and bdc each
//! body's segment forces (per unit dynamic pressure, at the segment
//! midpoints) sum to `CFBDY * Sref` and their moments about `XYZREF` to
//! `CMBDY * Sref * (Bref, Cref, Bref)`, to 1e-12 of the largest, at three
//! states each; segments count one less than the source-line nodes;
//! samples without bodies give none.

mod common;

use common::load_case;
use volar_aero::{OperatingPoint, Prepared, references};
use volar_geom::Vec3;

#[test]
fn body_loads_sum_to_the_body_totals() {
    let dtr = std::f64::consts::PI / 180.0;
    for name in ["bd", "bd2", "bdc"] {
        let (case, mesh) = load_case(name);
        assert!(!mesh.bodies.is_empty(), "{name}");
        let h = &case.avl.header;
        let refs = references(h);
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        let deldes = vec![0.0; mesh.n_designs];
        for (alpha, beta, k) in [(3.0, 0.0, 0.0), (-2.0, 4.0, 1.0), (8.0, -3.0, -1.0)] {
            let what = format!("{name} alpha {alpha}");
            let p = OperatingPoint {
                alpha: alpha * dtr,
                beta: beta * dtr,
                wrot: Vec3::new(0.02 * k, -0.03 * k, 0.01),
                delcon: vec![k; mesh.n_controls],
                mach: h.mach,
                xyz_ref: h.xyz_ref,
                cdref: h.cdp_used(),
            };
            let sol = prep.solve(&case.avl, &mesh, &p, &deldes).unwrap();
            let loads = prep.body_loads(&p);
            assert_eq!(sol.bodies.len(), mesh.bodies.len(), "{what}");
            let mut peak = 0.0f64;
            let mut worst = 0.0f64;
            for (b, total) in sol.bodies.iter().enumerate() {
                let mine: Vec<_> = loads.iter().filter(|l| l.body == b).collect();
                assert_eq!(mine.len(), total.dcp.len(), "{what} body {b}: segments");
                for (s, l) in mine.iter().enumerate() {
                    assert_eq!(l.segment, s, "{what}");
                }
                let (mut f, mut m) = ([0.0f64; 3], [0.0f64; 3]);
                for l in &mine {
                    let r = [
                        l.point.x - h.xyz_ref[0],
                        l.point.y - h.xyz_ref[1],
                        l.point.z - h.xyz_ref[2],
                    ];
                    let g = [l.force.x, l.force.y, l.force.z];
                    for k in 0..3 {
                        f[k] += g[k];
                    }
                    m[0] += r[1] * g[2] - r[2] * g[1];
                    m[1] += r[2] * g[0] - r[0] * g[2];
                    m[2] += r[0] * g[1] - r[1] * g[0];
                }
                let s = refs.sref;
                let want = [
                    total.cf.x * s,
                    total.cf.y * s,
                    total.cf.z * s,
                    total.cm.x * s * refs.bref,
                    total.cm.y * s * refs.cref,
                    total.cm.z * s * refs.bref,
                ];
                let got = [f[0], f[1], f[2], m[0], m[1], m[2]];
                for k in 0..6 {
                    peak = peak.max(want[k].abs());
                    worst = worst.max((got[k] - want[k]).abs());
                }
            }
            assert!(peak > 1e-6, "{what}: a body load");
            assert!(worst <= 1e-12 * peak, "{what}: {worst:e} of {peak:e}");
        }
    }
}

#[test]
fn no_bodies_no_body_loads() {
    for name in ["plane", "vanilla", "ellip"] {
        let (case, mesh) = load_case(name);
        assert!(mesh.bodies.is_empty(), "{name}");
        let h = &case.avl.header;
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        let p = OperatingPoint {
            alpha: 0.05,
            beta: 0.0,
            wrot: Vec3::new(0.0, 0.0, 0.0),
            delcon: vec![0.0; mesh.n_controls],
            mach: h.mach,
            xyz_ref: h.xyz_ref,
            cdref: h.cdp_used(),
        };
        assert!(prep.body_loads(&p).is_empty(), "{name}");
    }
}
