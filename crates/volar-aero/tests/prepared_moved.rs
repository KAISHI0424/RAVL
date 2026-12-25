//! T1605 (plan B8a): `Prepared::with_moved` builds the setup of a moved
//! mesh from the previous setup's AIC matrix (`update_aic` on the moved
//! vortices' rows and columns) and is bit for bit `Prepared::new` of the
//! moved mesh: the AIC matrix, every unit solution and solved states, on
//! plane and b737 (bodies, no-wake surfaces); a mesh of another layout
//! falls back to `Prepared::new`. T3039: a hinge line or a section's lift
//! slope moves no vortex, so its setup shares the first one's factors, and
//! a twist turns normals only; both equal a fresh setup too.

use volar_aero::{
    OperatingPoint, Prepared, core_size, image_planes, normalwash_aic, prandtl_glauert,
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

fn check(name: &str, path: &str, delta: f64) {
    let (n, all) = check_moved(name, path, delta);
    assert!(n > 0 && n < all, "{name} {path}: {n}");
}

/// The setup moved to `path`'s value changed by `delta` against a fresh one:
/// how many vortices moved, and how many there are.
fn check_moved(name: &str, path: &str, delta: f64) -> (usize, usize) {
    let file = load(name);
    let m0 = mesh(&file);
    let h = &file.header;
    let base = Prepared::new(&file, &m0, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let f1 = moved(&file, path, delta);
    let m1 = mesh(&f1);
    let n = volar_aero::changed_vortices(&m0, &m1).unwrap().len();
    let fresh = Prepared::new(&f1, &m1, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let from = base.with_moved(&m0, &f1, &m1).unwrap();
    assert_eq!(from.aic(), fresh.aic(), "{name} {path}");
    // A setup takes the matrix from the forces' velocities; alone it is the
    // same.
    let alone = normalwash_aic(
        &m1,
        prandtl_glauert(h.mach).unwrap(),
        &image_planes(h),
        &core_size(h),
    );
    assert_eq!(fresh.aic(), &alone, "{name} {path}");
    // The factors are shared when, and only when, no vortex moved.
    assert_eq!(
        std::ptr::eq(from.lu(), base.lu()),
        n == 0,
        "{name} {path}: {n} moved"
    );
    let taken = base.into_moved(&m0, &f1, &m1).unwrap();
    assert_eq!(taken.aic(), fresh.aic(), "{name} {path}: into_moved");
    for u in 0..6 {
        assert_eq!(
            from.unit_gamma(u),
            fresh.unit_gamma(u),
            "{name} {path} unit {u}"
        );
    }
    let d = vec![0.0; m1.n_designs];
    for p in points(&f1, &m1) {
        assert_eq!(
            from.solve(&f1, &m1, &p, &d).unwrap(),
            fresh.solve(&f1, &m1, &p, &d).unwrap(),
            "{name} {path}"
        );
        assert_eq!(
            taken.solve_fast(&f1, &m1, &p, &d).unwrap(),
            fresh.solve_fast(&f1, &m1, &p, &d).unwrap(),
            "{name} {path}: into_moved, fast"
        );
    }
    (n, m1.vortices.len())
}

/// T3039: bd has bodies and lift slopes (`CLAF`), b737 surfaces that shed no
/// wake.
#[test]
fn moves_that_leave_the_matrix_or_the_velocities_equal_a_fresh_setup() {
    for (name, path) in [
        ("vanilla", "Wing.section1.flap.xhinge"),
        ("vanilla", "H-stab.section2.elevator.hinge_y"),
        ("plane", "Bref"),
        ("b737", "Stab.section1.elevator.xhinge"),
    ] {
        assert_eq!(check_moved(name, path, 0.01).0, 0, "{name} {path}");
    }
    check("vanilla", "Wing.section1.ainc", 0.5);
    check("vanilla", "H-stab.angle", -0.5);
    check("bd", "Horizontal tail.angle", 0.25);
}

#[test]
fn plane_moves_equal_a_fresh_setup() {
    check("plane", "FIN.translate_x", 0.1);
    check("plane", "STAB.section1.chord", 0.05);
    check("plane", "WING.translate_z", -0.02);
}

#[test]
fn b737_moves_equal_a_fresh_setup() {
    check("b737", "Fin.translate_x", 0.3);
    check("b737", "Stab.translate_z", 0.1);
}

#[test]
fn another_layout_is_a_fresh_setup() {
    let file = load("plane");
    let m0 = mesh(&file);
    let h = &file.header;
    let base = Prepared::new(&file, &m0, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let mut fewer = file.clone();
    fewer.surfaces.pop();
    let m1 = mesh(&fewer);
    assert_eq!(volar_aero::changed_vortices(&m0, &m1), None);
    let from = base.with_moved(&m0, &fewer, &m1).unwrap();
    let fresh = Prepared::new(&fewer, &m1, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    assert_eq!(from.aic(), fresh.aic());
    let d = vec![0.0; m1.n_designs];
    for p in points(&fewer, &m1) {
        assert_eq!(
            from.solve(&fewer, &m1, &p, &d).unwrap(),
            fresh.solve(&fewer, &m1, &p, &d).unwrap()
        );
    }
}
