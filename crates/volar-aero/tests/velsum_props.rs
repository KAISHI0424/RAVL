//! T343: property tests on `VELSUM`.
//!
//! - The velocities are linear in the circulation (on `vanilla`, with VOLAR's
//!   own velocity matrices): doubling every circulation doubles every
//!   velocity bit for bit, and two circulations add to round-off.
//! - A symmetric wing (generated with `YDUPLICATE`, no image planes) at
//!   beta 0 with no roll or yaw rate has mirrored circulations and
//!   velocities: the image vortex's (u, v, w) is its parent's (u, -v, w),
//!   to 1e-12 of the largest value, over random alpha, pitch rate and
//!   wing shapes.
//! - The bound-leg rule: at its own bound-leg midpoint, a vortex's velocity
//!   in `WV_GAM` comes from its two trailing legs only (AVL's `VVOR` with
//!   `LBOUND` false for `I = J`), bit for bit on every vanilla vortex; a
//!   mutant that keeps the bound leg differs on every one of them.

use proptest::prelude::*;
use volar_aero::{
    Circulation, Flow, UNITS, VelocityMatrices, bound_points, control_unit_solutions, core_size,
    gamsum, horseshoes, image_planes, normalwash_aic, prandtl_glauert, unit_solutions,
    velocity_matrices, velsum, vinfab, vorvelc, vvor,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::runs_dir;

struct Model {
    mesh: Mesh,
    beta: f64,
    file: volar_io::avl::AvlFile,
}

fn from_text(text: &str) -> Model {
    let dir = std::env::temp_dir();
    let file = load_avl_bytes(text.as_bytes(), &dir).unwrap_or_else(|e| panic!("{e}\n{text}"));
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    Model {
        beta: prandtl_glauert(file.header.mach).unwrap(),
        mesh,
        file,
    }
}

fn vanilla() -> &'static (Model, VelocityMatrices) {
    static V: std::sync::OnceLock<(Model, VelocityMatrices)> = std::sync::OnceLock::new();
    V.get_or_init(|| {
        let dir = runs_dir();
        let text = std::fs::read_to_string(dir.join("vanilla.avl")).unwrap();
        let m = from_text(&text);
        let vm = velocity_matrices(
            &m.mesh,
            m.beta,
            &image_planes(&m.file.header),
            &core_size(&m.file.header),
        );
        (m, vm)
    })
}

/// A circulation with every part filled from `gam` (unit and control
/// parts are scaled and shifted copies, so they differ from each other).
fn circulation(gam: Vec<f64>, n_controls: usize) -> Circulation {
    Circulation {
        gam: gam.clone(),
        gam_u: std::array::from_fn(|u| gam.iter().map(|g| g * (u as f64 + 1.0)).collect()),
        gam_d: (0..n_controls)
            .map(|k| gam.iter().map(|g| g - k as f64).collect())
            .collect(),
        gam_g: Vec::new(),
    }
}

fn scaled(c: &Circulation, s: f64) -> Circulation {
    let m = |v: &[f64]| v.iter().map(|x| x * s).collect::<Vec<_>>();
    Circulation {
        gam: m(&c.gam),
        gam_u: std::array::from_fn(|u| m(&c.gam_u[u])),
        gam_d: c.gam_d.iter().map(|g| m(g)).collect(),
        gam_g: c.gam_g.iter().map(|g| m(g)).collect(),
    }
}

fn summed(a: &Circulation, b: &Circulation) -> Circulation {
    let s = |x: &[f64], y: &[f64]| x.iter().zip(y).map(|(p, q)| p + q).collect::<Vec<_>>();
    Circulation {
        gam: s(&a.gam, &b.gam),
        gam_u: std::array::from_fn(|u| s(&a.gam_u[u], &b.gam_u[u])),
        gam_d: a.gam_d.iter().zip(&b.gam_d).map(|(x, y)| s(x, y)).collect(),
        gam_g: Vec::new(),
    }
}

fn vbits(v: &[Vec3]) -> Vec<[u64; 3]> {
    v.iter()
        .map(|p| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()])
        .collect()
}

fn near(what: &str, a: &[Vec3], b: &[Vec3], tol: f64) -> Result<(), TestCaseError> {
    let peak = a.iter().chain(b).fold(0.0f64, |m, p| {
        m.max(p.x.abs()).max(p.y.abs()).max(p.z.abs())
    });
    for (i, (p, q)) in a.iter().zip(b).enumerate() {
        let d = (*p - *q).abs().max_element();
        prop_assert!(d <= tol * peak, "{what} {}: {p:?} vs {q:?}", i + 1);
    }
    Ok(())
}

fn flow0() -> Flow {
    Flow {
        vinf: Vec3::new(1.0, 0.0, 0.0),
        wrot: Vec3::ZERO,
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn velocities_are_linear_in_the_circulation(
        g1 in prop::collection::vec(-3.0..3.0f64, 294),
        g2 in prop::collection::vec(-3.0..3.0f64, 294),
    ) {
        let (m, vm) = vanilla();
        let nc = m.mesh.n_controls;
        prop_assert_eq!(vm.n, 294);
        let (c1, c2) = (circulation(g1, nc), circulation(g2, nc));
        let v1 = velsum(vm, &c1, None, &flow0());
        let v2 = velsum(vm, &c2, None, &flow0());
        // Doubling: bit for bit.
        let d = velsum(vm, &scaled(&c1, 2.0), None, &flow0());
        let twice = |v: &[Vec3]| v.iter().map(|p| *p * 2.0).collect::<Vec<_>>();
        prop_assert_eq!(vbits(&d.total.control), vbits(&twice(&v1.total.control)));
        prop_assert_eq!(vbits(&d.total.bound), vbits(&twice(&v1.total.bound)));
        for u in 0..UNITS {
            prop_assert_eq!(vbits(&d.unit[u].control), vbits(&twice(&v1.unit[u].control)));
        }
        for (x, y) in d.control.iter().zip(&v1.control) {
            prop_assert_eq!(vbits(&x.bound), vbits(&twice(&y.bound)));
        }
        // Sum: to round-off.
        let s = velsum(vm, &summed(&c1, &c2), None, &flow0());
        let add = |a: &[Vec3], b: &[Vec3]| a.iter().zip(b).map(|(p, q)| *p + *q).collect::<Vec<_>>();
        near("WC", &s.total.control, &add(&v1.total.control, &v2.total.control), 1e-13)?;
        near("WV", &s.total.bound, &add(&v1.total.bound, &v2.total.bound), 1e-13)?;
        for u in 0..UNITS {
            near(&format!("WC_U {u}"), &s.unit[u].control, &add(&v1.unit[u].control, &v2.unit[u].control), 1e-13)?;
        }
    }
}

/// A symmetric wing: one surface with `YDUPLICATE 0`, no image planes.
fn symmetric_wing(
    span: f64,
    sweep: f64,
    dihedral: f64,
    taper: f64,
    nspan: u32,
    nchord: u32,
) -> String {
    format!(
        "Symmetric wing\n0.0\n0 0 0.0\n4.0 1.0 4.0\n0.25 0.0 0.0\n\
         SURFACE\nWing\n{nchord} 1.0 {nspan} -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 1.0 1.5\n\
         SECTION\n{sweep:e} {span:e} {dihedral:e} {taper:e} -0.5\n"
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn a_symmetric_wing_has_mirrored_velocities(
        span in 1.0..4.0f64,
        sweep in -0.5..1.5f64,
        dihedral in -0.5..0.5f64,
        taper in 0.3..1.0f64,
        nspan in 2u32..10,
        nchord in 2u32..7,
        alpha_deg in -10.0..15.0f64,
        q in -0.3..0.3f64,
    ) {
        let m = from_text(&symmetric_wing(span, sweep, dihedral, taper, nspan, nchord));
        let (planes, core) = (image_planes(&m.file.header), core_size(&m.file.header));
        let aic = normalwash_aic(&m.mesh, m.beta, &planes, &core);
        let r = m.file.header.xyz_ref;
        let g0 = unit_solutions(&m.mesh, &aic, r, None).unwrap();
        let gd = control_unit_solutions(&m.mesh, &aic, r, None).unwrap();
        let flow = Flow {
            vinf: vinfab(alpha_deg.to_radians(), 0.0).v,
            wrot: Vec3::new(0.0, q, 0.0),
        };
        let c = gamsum(&g0, &gd, &[], &[], &[], &flow);
        let vm = velocity_matrices(&m.mesh, m.beta, &planes, &core);
        let v = velsum(&vm, &c, None, &flow);
        let n = c.gam.len();
        prop_assert_eq!(n, 2 * (nspan * nchord) as usize);
        let half = n / 2;
        let gpeak = c.gam.iter().fold(0.0f64, |a, g| a.max(g.abs()));
        prop_assert!(gpeak > 0.0 || (alpha_deg.abs() < 1e-9 && q == 0.0));
        for i in 0..half {
            prop_assert!((c.gam[i] - c.gam[half + i]).abs() <= 1e-12 * gpeak, "GAM {}", i + 1);
        }
        let mirror = |p: Vec3| Vec3::new(p.x, -p.y, p.z);
        for (what, w) in [("WC", &v.total.control), ("WV", &v.total.bound)] {
            let parent: Vec<Vec3> = w[..half].iter().map(|p| mirror(*p)).collect();
            near(what, &w[half..], &parent, 1e-12)?;
        }
    }
}

#[test]
fn the_bound_leg_rule_holds_and_a_mutant_is_caught() {
    let (m, vm) = vanilla();
    let planes = image_planes(&m.file.header);
    assert_eq!(
        (planes.iysym, planes.izsym),
        (0, 0),
        "vanilla has no image planes"
    );
    let hs = horseshoes(&m.mesh);
    let bp = bound_points(&m.mesh);
    let n = hs.len();
    let mutant = vvor(m.beta, &planes, &core_size(&m.file.header), &hs, &bp, false);
    let mut caught = 0;
    for i in 0..n {
        let h = &hs[i];
        let dsyz = ((h.b.y - h.a.y).powi(2) + (h.b.z - h.a.z).powi(2)).sqrt();
        let trailing_only = vorvelc(bp[i].r, false, h.a, h.b, m.beta, 0.0001 * dsyz);
        let w = vm.at_bound[i * n + i];
        assert_eq!(vbits(&[w]), vbits(&[trailing_only]), "vortex {}", i + 1);
        caught += usize::from(mutant[i * n + i] != w);
    }
    assert_eq!(caught, n);
}
