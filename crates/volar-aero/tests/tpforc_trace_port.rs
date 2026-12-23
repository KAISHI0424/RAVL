//! T327: TPFORC's wake trace (atpforc.f): each strip's last-vortex leg ends
//! `RT1`, `RT2` and control point `RTC` in PGMAT's axes (alpha = beta =
//! 0), and the trace normal `NY`, `NZ`, against the `TPRT` rows of
//! `reference/outputs/<case>/solver.txt` on every solver sample (421
//! strips; b737 is at Mach 0.78, so the x scaling is exercised).
//!
//! - Bit for bit on Linux; elsewhere the mesh's points are 1e-10 of the
//!   geometry size off (libm's cos in the spacing), and the normals that
//!   over the trace's length.
//! - From AVL's own trace points, the normals are bit for bit everywhere.
//! - PGMAT: exact at alpha = beta = 0; its derivatives match central
//!   differences; at Mach 0 it is a rotation.

use proptest::prelude::*;
use volar_aero::{TraceStrip, pg_matrix, trefftz_trace};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{SOLVER_CASES, TraceRow, reference_solver, runs_dir};

fn load(case: &str) -> (volar_io::avl::AvlFile, Mesh) {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    (file, mesh)
}

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn points(t: &TraceStrip) -> [f64; 9] {
    [
        t.rt1.x, t.rt1.y, t.rt1.z, t.rt2.x, t.rt2.y, t.rt2.z, t.rtc.x, t.rtc.y, t.rtc.z,
    ]
}

fn row_points(r: &TraceRow) -> [f64; 9] {
    [
        r.rt1[0], r.rt1[1], r.rt1[2], r.rt2[0], r.rt2[1], r.rt2[2], r.rtc[0], r.rtc[1], r.rtc[2],
    ]
}

const NAMES: [&str; 9] = [
    "RT1(1)", "RT1(2)", "RT1(3)", "RT2(1)", "RT2(2)", "RT2(3)", "RTC(1)", "RTC(2)", "RTC(3)",
];

#[test]
fn trace_is_avls_on_every_sample() {
    let linux = volar_testdata::GLIBC_MATH;
    let mut strips = 0;
    let mut compressible = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        assert_eq!(file.header.mach.to_bits(), d.mach.to_bits(), "{case}");
        let ours = trefftz_trace(&m, file.header.mach);
        assert_eq!(ours.len(), d.trefftz_trace.len(), "{case}: strips");
        assert_eq!(ours.len(), m.strips.len(), "{case}");
        let size = d
            .trefftz_trace
            .iter()
            .flat_map(row_points)
            .fold(0.0f64, |a, x| a.max(x.abs()));
        assert!(size > 0.0);
        for (j, (o, r)) in ours.iter().zip(&d.trefftz_trace).enumerate() {
            for (k, (g, w)) in points(o).iter().zip(row_points(r)).enumerate() {
                let ok = if linux {
                    g.to_bits() == w.to_bits()
                } else {
                    (g - w).abs() <= 1e-10 * size
                };
                assert!(ok, "{case}: strip {} {}: {g:e} vs {w:e}", j + 1, NAMES[k]);
            }
            let (dy, dz) = o.extent();
            let len = (dy * dy + dz * dz).sqrt();
            for (name, g, w) in [("NY", o.ny, r.ny), ("NZ", o.nz, r.nz)] {
                let ok = if linux {
                    g.to_bits() == w.to_bits()
                } else {
                    (g - w).abs() <= 1e-10 * size / len
                };
                assert!(ok, "{case}: strip {} {name}: {g:e} vs {w:e}", j + 1);
            }
            strips += 1;
        }
        if d.mach > 0.0 {
            // x is scaled by 1/beta, y and z are left alone.
            let binv = 1.0 / (1.0 - d.mach * d.mach).sqrt();
            for (s, o) in m.strips.iter().zip(&ours) {
                let v = &m.vortices[s.first_vortex + s.n_vortices - 1];
                assert_eq!(o.rt1.x.to_bits(), (v.left.x * binv).to_bits(), "{case}");
                assert_eq!(o.rtc.x.to_bits(), (v.control_point.x * binv).to_bits());
                assert!(
                    o.rt2.x != v.right.x || v.right.x == 0.0,
                    "{case}: x not scaled"
                );
                assert!(o.rt1.y == v.left.y && o.rt1.z == v.left.z, "{case}");
                assert!(o.rt2.y == v.right.y && o.rt2.z == v.right.z, "{case}");
                compressible += 1;
            }
        }
    }
    assert_eq!(strips, 41 + 56 + 83 + 137 + 16 + 88);
    assert_eq!(compressible, 137, "b737 is the compressible sample");
}

#[test]
fn normals_from_avls_trace_points_are_bit_for_bit() {
    let mut n = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        for r in &d.trefftz_trace {
            let t = TraceStrip::from_points(v3(r.rt1), v3(r.rt2), v3(r.rtc));
            assert_eq!(t.ny.to_bits(), r.ny.to_bits(), "{case}");
            assert_eq!(t.nz.to_bits(), r.nz.to_bits(), "{case}");
            assert_eq!(points(&t), row_points(r));
            // A unit normal, at right angles to the trace.
            let (dy, dz) = t.extent();
            assert!((t.ny * t.ny + t.nz * t.nz - 1.0).abs() <= 4.0 * f64::EPSILON);
            assert!((t.ny * dy + t.nz * dz).abs() <= 4.0 * f64::EPSILON * (dy.abs() + dz.abs()));
            n += 1;
        }
    }
    assert_eq!(n, 421);
}

#[test]
fn trace_edge_cases() {
    let (_, m) = load("vanilla");
    // The last vortex of each strip, not the first: x differs, y and z
    // (the trace) agree on this flat sample.
    let t = trefftz_trace(&m, 0.0);
    let s = &m.strips[0];
    assert!(s.n_vortices > 1);
    let last = &m.vortices[s.first_vortex + s.n_vortices - 1];
    assert_eq!(t[0].rt1, last.left);
    assert_eq!(t[0].rt2, last.right);
    assert_eq!(t[0].rtc, last.control_point);
    assert_ne!(t[0].rt1.x, m.vortices[s.first_vortex].left.x);
    // Swapping the leg ends flips the normal.
    let f = TraceStrip::from_points(t[0].rt2, t[0].rt1, t[0].rtc);
    assert_eq!((f.ny, f.nz), (-t[0].ny, -t[0].nz));
    // A trace with no y-z extent: NaN normal, as in AVL.
    let p = Vec3::new(1.0, 2.0, 3.0);
    let z = TraceStrip::from_points(p, Vec3::new(4.0, 2.0, 3.0), p);
    assert!(z.ny.is_nan() && z.nz.is_nan());
    // A vertical trace (fin): normal along -y or +y.
    let fin = TraceStrip::from_points(Vec3::ZERO, Vec3::new(0.0, 0.0, 2.0), Vec3::ZERO);
    assert_eq!((fin.ny, fin.nz), (-1.0, 0.0));
    // Mach 1 and above: x is not finite, y and z are kept.
    let sonic = trefftz_trace(&m, 1.0);
    assert!(sonic.iter().all(|s| !s.rt1.x.is_finite()));
    assert!(
        sonic
            .iter()
            .zip(&t)
            .all(|(a, b)| a.rt1.y == b.rt1.y && a.rt1.z == b.rt1.z)
    );
}

#[test]
fn pgmat_at_zero_angles_is_exact() {
    for mach in [0.0, 0.3, 0.78, 0.95] {
        let p = pg_matrix(mach, 0.0, 0.0);
        let binv = 1.0 / (1.0 - mach * mach).sqrt();
        let want = [[binv, -0.0, 0.0], [0.0, 1.0, 0.0], [-0.0, 0.0, 1.0]];
        for (k, (got, want)) in p.p.iter().zip(want).enumerate() {
            for (l, (g, w)) in got.iter().zip(want).enumerate() {
                assert_eq!(g.to_bits(), w.to_bits(), "P({k},{l})");
            }
        }
        assert_eq!(p.p_m[0][0], mach * (binv * binv * binv), "BINV**3 first");
        assert_eq!(p.p_m[1], [0.0; 3]);
        assert_eq!(p.p_a[2], [-1.0, 0.0, -0.0]);
        assert_eq!(p.p_b[0][1], -binv);
    }
}

fn close(a: [[f64; 3]; 3], b: [[f64; 3]; 3], tol: f64) -> bool {
    (0..3).all(|k| (0..3).all(|l| (a[k][l] - b[k][l]).abs() <= tol))
}

fn central(f: impl Fn(f64) -> [[f64; 3]; 3], x: f64, h: f64) -> [[f64; 3]; 3] {
    let (u, d) = (f(x + h), f(x - h));
    std::array::from_fn(|k| std::array::from_fn(|l| (u[k][l] - d[k][l]) / (2.0 * h)))
}

proptest! {
    #[test]
    fn pgmat_derivatives_and_rotation(
        mach in 0.0f64..0.9,
        alfa in -1.5f64..1.5,
        beta in -1.5f64..1.5,
    ) {
        let p = pg_matrix(mach, alfa, beta);
        let h = 1e-6;
        let scale = 1.0 / (1.0 - 0.81f64).sqrt().powi(3);
        prop_assert!(close(p.p_m, central(|m| pg_matrix(m, alfa, beta).p, mach, h), 1e-7 * scale));
        prop_assert!(close(p.p_a, central(|a| pg_matrix(mach, a, beta).p, alfa, h), 1e-7 * scale));
        prop_assert!(close(p.p_b, central(|b| pg_matrix(mach, alfa, b).p, beta, h), 1e-7 * scale));
        // At Mach 0, P is a rotation: P P^T = I.
        let r = pg_matrix(0.0, alfa, beta).p;
        for k in 0..3 {
            for l in 0..3 {
                let dot: f64 = (0..3).map(|i| r[k][i] * r[l][i]).sum();
                let want = if k == l { 1.0 } else { 0.0 };
                prop_assert!((dot - want).abs() <= 1e-15);
            }
        }
        // Mach only stretches the first row.
        let q = pg_matrix(mach, alfa, beta).p;
        let binv = 1.0 / (1.0 - mach * mach).sqrt();
        for l in 0..3 {
            prop_assert_eq!(q[0][l], r[0][l] * binv);
            prop_assert_eq!(q[1][l], r[1][l]);
            prop_assert_eq!(q[2][l], r[2][l]);
        }
    }
}
