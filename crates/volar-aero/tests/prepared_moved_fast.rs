//! T1608 (plan B8b): `Prepared::with_moved_fast` solves a moved mesh's
//! unit, control and design right-hand sides through the base setup's
//! `BorderedLu` (the Schur complement of the moved vortices) and updates
//! the velocity matrices' moved rows and columns. Its unit solutions and
//! its solved states (`solve` and `solve_fast`) equal a fresh setup to
//! 1e-10 of each quantity's peak on plane and b737; a move outside the
//! bordered set, or another layout, gives the exact setup; the velocity
//! matrices' update is bit for bit the full build.

use volar_aero::velsum::{update_velocity_matrices, velocity_matrices};
use volar_aero::{
    OperatingPoint, Prepared, Solution, changed_vortices, core_size, image_planes, prandtl_glauert,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, model_value, set_model_value};
use volar_testdata::runs_dir;

fn load(name: &str) -> AvlFile {
    volar_io::case::load(&runs_dir().join(format!("{name}.avl")))
        .unwrap()
        .avl
}

fn mesh(file: &AvlFile) -> Mesh {
    Mesh::from_avl(file, &runs_dir(), false).unwrap()
}

fn moved(file: &AvlFile, path: &str, delta: f64) -> AvlFile {
    let mut f = file.clone();
    let x = model_value(file, path).unwrap();
    set_model_value(&mut f, path, x + delta).unwrap();
    f
}

fn points(file: &AvlFile, mesh: &Mesh) -> Vec<OperatingPoint> {
    let h = &file.header;
    (0..4)
        .map(|k| OperatingPoint {
            alpha: f64::from(k * 3 - 2).to_radians(),
            beta: f64::from(k - 1).to_radians(),
            wrot: Vec3::new(0.01 * f64::from(k), -0.02, 0.005),
            delcon: (0..mesh.n_controls)
                .map(|n| f64::from(k) + n as f64 - 1.0)
                .collect(),
            mach: h.mach,
            xyz_ref: h.xyz_ref,
            cdref: h.cdp_used(),
        })
        .collect()
}

/// The largest gap between `a` and `b` over the peak of `b`.
fn gap(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    let peak = b.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    if peak == 0.0 {
        return a.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    }
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs() / peak)
        .fold(0.0, f64::max)
}

/// The quantities compared: totals and their unit and control
/// sensitivities, the vortices' loading, the strips' lift.
fn numbers(s: &Solution) -> Vec<Vec<f64>> {
    let t = &s.totals;
    let v = |x: Vec3| [x.x, x.y, x.z];
    let mut totals = Vec::new();
    totals.extend(v(t.loads.cf));
    totals.extend(v(t.loads.cm));
    totals.extend([t.loads.cl, t.loads.cd, t.loads.cy]);
    let mut derivs = Vec::new();
    for d in t.derivs.u.iter().chain(&t.derivs.d) {
        derivs.extend(v(d.cf));
        derivs.extend(v(d.cm));
    }
    vec![totals, derivs, s.dcp.clone()]
}

fn check(name: &str, path: &str, delta: f64) -> f64 {
    let file = load(name);
    let m0 = mesh(&file);
    let h = &file.header;
    let base = Prepared::new(&file, &m0, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let f1 = moved(&file, path, delta);
    let m1 = mesh(&f1);
    let changed = changed_vortices(&m0, &m1).unwrap();
    let bordered = base.bordered(&changed).unwrap();
    let fast = base.with_moved_fast(&bordered, &m0, &f1, &m1).unwrap();
    let fresh = Prepared::new(&f1, &m1, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    assert_eq!(fast.aic(), fresh.aic(), "{name} {path}");
    let mut worst = 0.0f64;
    for u in 0..6 {
        worst = worst.max(gap(fast.unit_gamma(u), fresh.unit_gamma(u)));
    }
    let d = vec![0.0; m1.n_designs];
    let pts = points(&f1, &m1);
    for p in &pts {
        let (a, b) = (
            fast.solve(&f1, &m1, p, &d).unwrap(),
            fresh.solve(&f1, &m1, p, &d).unwrap(),
        );
        for (x, y) in numbers(&a).iter().zip(&numbers(&b)) {
            worst = worst.max(gap(x, y));
        }
        let (a, b) = (
            fast.solve_fast(&f1, &m1, p, &d).unwrap(),
            fresh.solve_fast(&f1, &m1, p, &d).unwrap(),
        );
        for (x, y) in numbers(&a).iter().zip(&numbers(&b)) {
            worst = worst.max(gap(x, y));
        }
    }
    // The full factors on first use solve as the fresh setup's do.
    let rhs: Vec<f64> = (0..m1.vortices.len())
        .map(|i| (i % 5) as f64 - 2.0)
        .collect();
    assert_eq!(
        fast.lu().solve(&rhs).unwrap(),
        fresh.lu().solve(&rhs).unwrap()
    );
    assert!(worst <= 1e-10, "{name} {path}: {worst:e}");
    worst
}

#[test]
fn plane_fast_moves_equal_a_fresh_setup() {
    check("plane", "FIN.translate_x", 0.1);
    check("plane", "STAB.section1.chord", 0.05);
    check("plane", "WING.translate_z", -0.02);
}

#[test]
fn b737_fast_moves_equal_a_fresh_setup() {
    check("b737", "Fin.translate_x", 0.3);
    check("b737", "Stab.translate_z", 0.1);
    check("b737", "Wing.section2.chord", 0.2);
}

#[test]
fn a_move_outside_the_bordered_set_is_exact() {
    let file = load("plane");
    let m0 = mesh(&file);
    let h = &file.header;
    let base = Prepared::new(&file, &m0, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    // Bordered for the fin, then the stabilizer moves.
    let fin = changed_vortices(&m0, &mesh(&moved(&file, "FIN.translate_x", 0.1))).unwrap();
    let bordered = base.bordered(&fin).unwrap();
    let f1 = moved(&file, "STAB.translate_x", 0.1);
    let m1 = mesh(&f1);
    let got = base.with_moved_fast(&bordered, &m0, &f1, &m1).unwrap();
    let fresh = Prepared::new(&f1, &m1, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let d = vec![0.0; m1.n_designs];
    for p in points(&f1, &m1) {
        assert_eq!(
            got.solve(&f1, &m1, &p, &d).unwrap(),
            fresh.solve(&f1, &m1, &p, &d).unwrap()
        );
    }
}

#[test]
fn velocity_matrix_updates_are_bit_for_bit() {
    for (name, path, delta) in [
        ("plane", "FIN.translate_x", 0.1),
        ("b737", "Stab.translate_z", 0.1),
        ("bd", "WING.translate_x", 0.05),
    ] {
        let file = load(name);
        if model_value(&file, path).is_err() {
            panic!("{name}: no {path}");
        }
        let m0 = mesh(&file);
        let m1 = mesh(&moved(&file, path, delta));
        let h = &file.header;
        let beta = prandtl_glauert(h.mach).unwrap();
        let (planes, core) = (image_planes(h), core_size(h));
        let mut mats = velocity_matrices(&m0, beta, &planes, &core);
        let changed = changed_vortices(&m0, &m1).unwrap();
        update_velocity_matrices(&mut mats, &m1, beta, &planes, &core, &changed);
        assert_eq!(mats, velocity_matrices(&m1, beta, &planes, &core), "{name}");
    }
}
