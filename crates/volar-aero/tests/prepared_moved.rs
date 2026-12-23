//! T1605 (plan B8a): `Prepared::with_moved` builds the setup of a moved
//! mesh from the previous setup's AIC matrix (`update_aic` on the moved
//! vortices' rows and columns) and is bit for bit `Prepared::new` of the
//! moved mesh: the AIC matrix, every unit solution and solved states, on
//! plane and b737 (bodies, no-wake surfaces); a mesh of another layout
//! falls back to `Prepared::new`.

use volar_aero::{OperatingPoint, Prepared};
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
    let file = load(name);
    let m0 = mesh(&file);
    let h = &file.header;
    let base = Prepared::new(&file, &m0, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let f1 = moved(&file, path, delta);
    let m1 = mesh(&f1);
    let n = volar_aero::changed_vortices(&m0, &m1).unwrap().len();
    assert!(n > 0 && n < m1.vortices.len(), "{name} {path}: {n}");
    let fresh = Prepared::new(&f1, &m1, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let from = base.with_moved(&m0, &f1, &m1).unwrap();
    assert_eq!(from.aic(), fresh.aic(), "{name} {path}");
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
    }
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
