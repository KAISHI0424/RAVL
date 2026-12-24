//! T2790: the off-body flow survey's velocities (`OBAIC`, `OBVELSUM`).

mod common;

use common::load_case;
use proptest::prelude::*;
use volar_aero::{
    Flow, OffBodyMatrices, OperatingPoint, Prepared, UNIT_COMPONENTS, core_size, horseshoes,
    image_planes, off_body_matrices, off_body_velocities, velocity_matrices, vinfab,
};
use volar_geom::Vec3;
use volar_io::avl::AvlFile;

const XYZ: [f64; 3] = [0.5, 0.0, 0.1];

fn point(alpha: f64, beta: f64, wrot: Vec3, mach: f64, controls: usize) -> OperatingPoint {
    OperatingPoint {
        alpha,
        beta,
        wrot,
        #[allow(clippy::cast_precision_loss)]
        delcon: (0..controls).map(|k| 1.5 - k as f64).collect(),
        mach,
        xyz_ref: XYZ,
        cdref: 0.0,
    }
}

fn setup(file: &AvlFile, mesh: &volar_geom::mesh::Mesh, mach: f64) -> Prepared {
    Prepared::new(file, mesh, mach, XYZ, XYZ).unwrap()
}

fn bits(v: Vec3) -> [u64; 3] {
    [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()]
}

fn parts(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// A survey at the control points is what the solver itself has there: as
/// many points as vortices, so `VVOR` uses the control points' cores.
#[test]
fn at_the_control_points_it_is_the_solvers_velocity() {
    for (name, mach) in [
        ("vanilla", 0.0),
        ("bd", 0.4),
        ("supra", 0.2),
        ("ellip", 0.0),
    ] {
        let (case, mesh) = load_case(name);
        let file = &case.avl;
        let s = setup(file, &mesh, mach);
        let p = point(
            0.07,
            -0.03,
            Vec3::new(0.01, 0.02, -0.03),
            mach,
            mesh.n_controls,
        );
        let deldes = vec![0.0; mesh.n_designs];
        let at: Vec<Vec3> = mesh.vortices.iter().map(|v| v.control_point).collect();
        let m = s.off_body_matrices(&file.header, &mesh, XYZ, &at);
        let got = s.off_body_velocities(&mesh, &p, &deldes, &m).unwrap();
        assert_eq!(got.len(), at.len(), "{name}");

        let beta = (1.0 - mach * mach).sqrt();
        let h = &file.header;
        let mats = velocity_matrices(&mesh, beta, &image_planes(h), &core_size(h));
        assert_eq!(m.horseshoes.len(), mats.at_control.len(), "{name}");
        for (a, b) in m.horseshoes.iter().zip(&mats.at_control) {
            assert_eq!(bits(*a), bits(*b), "{name}");
        }
        let gam = s.circulations(&mesh, &p, &deldes).unwrap();
        let f = vinfab(p.alpha, p.beta).v;
        for (i, v) in got.iter().enumerate() {
            let mut sum = [0.0; 3];
            for (w, g) in mats.at_control[i * gam.len()..].iter().zip(&gam) {
                for (s, w) in sum.iter_mut().zip(parts(*w)) {
                    *s += w * g;
                }
            }
            let sum = Vec3::new(sum[0], sum[1], sum[2]);
            assert_eq!(bits(v.horseshoes), bits(sum), "{name} {i}");
            let (h, b) = (v.horseshoes, v.bodies);
            let t = Vec3::new(h.x + b.x + f.x, h.y + b.y + f.y, h.z + b.z + f.z);
            assert_eq!(bits(v.total), bits(t), "{name} {i}");
        }
        let has_bodies = !mesh.bodies.is_empty();
        assert_eq!(has_bodies, name == "bd" || name == "supra");
        assert_eq!(
            got.iter().any(|v| parts(v.bodies) != [0.0; 3]),
            has_bodies,
            "{name}"
        );
        // One point fewer: the cores for points off the lattice, so the
        // points next to other components see another velocity.
        let fewer = s.off_body_matrices(&file.header, &mesh, XYZ, &at[1..]);
        let same = fewer.horseshoes == m.horseshoes[mesh.vortices.len()..];
        let first = mesh.vortices[0].component;
        let one = mesh.vortices.iter().all(|v| v.component == first);
        assert_eq!(same, one, "{name}: the larger core is for other components");
    }
}

/// The flow is tangent to the surface: at each control point the total
/// velocity, less the point's own rotation, has no part along the normal
/// (no control deflected, no body).
#[test]
fn the_flow_is_tangent_at_the_control_points() {
    let (case, mesh) = load_case("vanilla");
    let s = setup(&case.avl, &mesh, 0.0);
    let mut p = point(
        0.1,
        0.05,
        Vec3::new(0.02, -0.01, 0.03),
        0.0,
        mesh.n_controls,
    );
    p.delcon.fill(0.0);
    let at: Vec<Vec3> = mesh.vortices.iter().map(|v| v.control_point).collect();
    let m = s.off_body_matrices(&case.avl.header, &mesh, XYZ, &at);
    let v = s
        .off_body_velocities(&mesh, &p, &vec![0.0; mesh.n_designs], &m)
        .unwrap();
    for (i, (v, e)) in v.iter().zip(&mesh.vortices).enumerate() {
        let (c, w) = (e.control_point, p.wrot);
        let r = Vec3::new(c.x - XYZ[0], c.y - XYZ[1], c.z - XYZ[2]);
        // r x w, the velocity a turning configuration sees.
        let u = Vec3::new(
            v.total.x + r.y * w.z - r.z * w.y,
            v.total.y + r.z * w.x - r.x * w.z,
            v.total.z + r.x * w.y - r.y * w.x,
        );
        let n = e.normal_control;
        let normal = u.x * n.x + u.y * n.y + u.z * n.z;
        assert!(normal.abs() < 1e-12, "{i}: {normal:e}");
    }
}

/// Far ahead of the configuration only the freestream is left, and without
/// points there is nothing.
#[test]
fn far_ahead_is_the_freestream_and_no_points_is_nothing() {
    let (case, mesh) = load_case("bd");
    let s = setup(&case.avl, &mesh, 0.0);
    let p = point(0.05, 0.02, Vec3::ZERO, 0.0, mesh.n_controls);
    let deldes = vec![0.0; mesh.n_designs];
    let f = vinfab(p.alpha, p.beta).v;
    let at = |x: f64| {
        let m = s.off_body_matrices(&case.avl.header, &mesh, XYZ, &[Vec3::new(x, 3.0, 4.0)]);
        s.off_body_velocities(&mesh, &p, &deldes, &m).unwrap()[0].total
    };
    let off = |v: Vec3| ((v.x - f.x).powi(2) + (v.y - f.y).powi(2) + (v.z - f.z).powi(2)).sqrt();
    let (near, far) = (off(at(-1e3)), off(at(-1e4)));
    assert!(near < 1e-4, "{near:e}");
    // Horseshoes ahead fall as 1/r^2.
    assert!((near / far - 100.0).abs() < 1.0, "{near:e} {far:e}");

    let none = s.off_body_matrices(&case.avl.header, &mesh, XYZ, &[]);
    assert_eq!(
        (none.horseshoes.len(), none.bodies.len(), none.n),
        (0, 0, mesh.vortices.len())
    );
    assert!(
        s.off_body_velocities(&mesh, &p, &deldes, &none)
            .unwrap()
            .is_empty()
    );

    // No vortices: the freestream at every point.
    let empty = volar_geom::mesh::Mesh::default();
    let h = &case.avl.header;
    let pts = [Vec3::ZERO, Vec3::new(1.0, 2.0, 3.0)];
    let m = off_body_matrices(&empty, 1.0, &image_planes(h), &core_size(h), 1.0, &[], &pts);
    let flow = Flow {
        vinf: f,
        wrot: Vec3::new(1.0, 1.0, 1.0),
    };
    let v = off_body_velocities(&m, &[], &flow);
    assert_eq!(v.len(), 2);
    assert!(v.iter().all(|v| v.total == f));
    assert!(horseshoes(&empty).is_empty());
}

/// The bodies' part turns about the point given for the survey, not the
/// solver's own.
#[test]
fn the_bodies_turn_about_the_given_point() {
    let (case, mesh) = load_case("bd");
    let s = setup(&case.avl, &mesh, 0.0);
    let at = [Vec3::new(2.0, 0.5, 2.0)];
    let h = &case.avl.header;
    let here = s.off_body_matrices(h, &mesh, XYZ, &at);
    let there = s.off_body_matrices(h, &mesh, [9.0, 0.0, 0.1], &at);
    assert_eq!(here.horseshoes, there.horseshoes);
    // Unit freestreams the same, the pitch rate not.
    assert_eq!(here.bodies[..3], there.bodies[..3]);
    assert_ne!(here.bodies[4], there.bodies[4]);
}

fn vec3() -> impl Strategy<Value = Vec3> {
    (-10.0..10.0_f64, -10.0..10.0_f64, -10.0..10.0_f64).prop_map(|(x, y, z)| Vec3::new(x, y, z))
}

proptest! {
    /// The induced velocities are linear in the circulations and the flow.
    #[test]
    fn velocities_are_linear(
        w in prop::collection::vec(vec3(), 6),
        b in prop::collection::vec(vec3(), 2 * UNIT_COMPONENTS),
        g in prop::collection::vec(-5.0..5.0_f64, 3),
        vinf in vec3(),
        wrot in vec3(),
        k in -4.0..4.0_f64,
    ) {
        let m = OffBodyMatrices { horseshoes: w, bodies: b, n: 3 };
        let times = |v: Vec3| Vec3::new(k * v.x, k * v.y, k * v.z);
        let one = off_body_velocities(&m, &g, &Flow { vinf, wrot });
        let scaled: Vec<f64> = g.iter().map(|g| k * g).collect();
        let many = off_body_velocities(
            &m,
            &scaled,
            &Flow { vinf: times(vinf), wrot: times(wrot) },
        );
        prop_assert_eq!(one.len(), 2);
        for (a, b) in one.iter().zip(&many) {
            for (a, b) in [
                (a.horseshoes, b.horseshoes),
                (a.bodies, b.bodies),
                (a.total, b.total),
            ] {
                for (a, b) in parts(times(a)).into_iter().zip(parts(b)) {
                    prop_assert!((a - b).abs() <= 1e-12 * 3000.0, "{} {}", a, b);
                }
            }
        }
    }

    /// A symmetric configuration in symmetric flow: mirrored points see
    /// mirrored velocities.
    #[test]
    fn mirrored_points_see_mirrored_velocities(p in vec3()) {
        use std::sync::OnceLock;
        static CASE: OnceLock<(volar_io::case::Case, volar_geom::mesh::Mesh, Prepared)> =
            OnceLock::new();
        let (case, mesh, s) = CASE.get_or_init(|| {
            let (case, mesh) = load_case("bd");
            let s = setup(&case.avl, &mesh, 0.0);
            (case, mesh, s)
        });
        let state = OperatingPoint {
            delcon: vec![0.0; mesh.n_controls],
            ..point(0.06, 0.0, Vec3::ZERO, 0.0, mesh.n_controls)
        };
        let at = [p, Vec3::new(p.x, -p.y, p.z)];
        let m = s.off_body_matrices(&case.avl.header, mesh, XYZ, &at);
        let v = s
            .off_body_velocities(mesh, &state, &vec![0.0; mesh.n_designs], &m)
            .unwrap();
        let (a, b) = (v[0].total, v[1].total);
        let scale = 1e-10 * (1.0 + parts(a).iter().fold(0.0_f64, |m, x| m.max(x.abs())));
        prop_assert!((a.x - b.x).abs() < scale, "{:?} {:?}", a, b);
        prop_assert!((a.y + b.y).abs() < scale, "{:?} {:?}", a, b);
        prop_assert!((a.z - b.z).abs() < scale, "{:?} {:?}", a, b);
    }
}
