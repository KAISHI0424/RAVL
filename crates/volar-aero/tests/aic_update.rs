//! T1604 (plan B8a): an AIC matrix brought up to a moved surface by
//! recomputing only that surface's rows and columns (`update_aic`) equals
//! the full assembly of the moved mesh bit for bit, on samples with
//! y symmetry, ground images, no-wake surfaces and several components;
//! `changed_vortices` names exactly the moved surface's vortices (and its
//! YDUPLICATE image's), and refuses meshes of another layout.

use proptest::prelude::*;
use volar_aero::{
    changed_vortices, core_size, image_planes, normalwash_aic, prandtl_glauert, update_aic,
};
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, model_value, set_model_value};
use volar_testdata::runs_dir;

const SAMPLES: [&str; 6] = ["plane", "b737", "ellip", "ellipg", "gap", "bd"];

fn load(name: &str) -> AvlFile {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{name}.avl"))).unwrap();
    load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn mesh(file: &AvlFile) -> Mesh {
    Mesh::from_avl(file, &runs_dir(), false).unwrap()
}

/// The vortices of the mesh surfaces built from the file surface `name`
/// (the surface and its YDUPLICATE image).
fn surface_vortices(m: &Mesh, name: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for (k, s) in m.surfaces.iter().enumerate() {
        // A YDUPLICATE image follows its surface.
        let image = s.reflected && k > 0 && m.surfaces[k - 1].name == name;
        if s.name != name && !image {
            continue;
        }
        for st in &m.strips[s.first_strip..s.first_strip + s.n_span] {
            out.extend(st.first_vortex..st.first_vortex + st.n_vortices);
        }
    }
    out.sort_unstable();
    out
}

/// Moves `path` of `file` by `delta`, then checks the update against the
/// full assembly; returns the number of vortices recomputed.
fn check(name: &str, file: &AvlFile, path: &str, delta: f64) -> usize {
    let m0 = mesh(file);
    let mut moved = file.clone();
    let x = model_value(file, path).unwrap();
    set_model_value(&mut moved, path, x + delta).unwrap();
    let m1 = mesh(&moved);
    let beta = prandtl_glauert(file.header.mach).unwrap();
    let (planes, core) = (image_planes(&file.header), core_size(&file.header));
    let full = normalwash_aic(&m1, beta, &planes, &core);
    let changed = changed_vortices(&m0, &m1).unwrap();
    let mut aic = normalwash_aic(&m0, beta, &planes, &core);
    update_aic(&mut aic, &m1, beta, &planes, &core, &changed);
    assert_eq!(aic.lvnc, full.lvnc, "{name} {path}");
    let diff = aic
        .matrix
        .iter()
        .zip(&full.matrix)
        .filter(|(a, b)| a.to_bits() != b.to_bits())
        .count();
    assert_eq!(diff, 0, "{name} {path}: {diff} entries differ");
    changed.len()
}

#[test]
fn moving_each_surface_equals_a_full_rebuild() {
    let mut cases = 0;
    for name in SAMPLES {
        let file = load(name);
        let names: Vec<String> = file.surfaces.iter().map(|s| s.name.clone()).collect();
        let m = mesh(&file);
        for s in &names {
            if names.iter().filter(|n| *n == s).count() > 1 {
                continue; // a path two surfaces share is ambiguous
            }
            for (key, delta) in [
                ("translate_x", 0.0137),
                ("translate_z", -0.021),
                ("section1.chord", 0.05),
            ] {
                let path = format!("{s}.{key}");
                if model_value(&file, &path).is_err() {
                    continue;
                }
                let n = check(name, &file, &path, delta);
                let own = surface_vortices(&m, s);
                if key == "section1.chord" {
                    // The root chord moves the first section's strips at least.
                    assert!(
                        n > 0 && n <= own.len(),
                        "{name} {path}: {n} of {}",
                        own.len()
                    );
                } else {
                    // A translation moves every vortex of the surface.
                    let mut moved = file.clone();
                    let x = model_value(&file, &path).unwrap();
                    set_model_value(&mut moved, &path, x + delta).unwrap();
                    assert_eq!(
                        changed_vortices(&m, &mesh(&moved)).unwrap(),
                        own,
                        "{name} {path}"
                    );
                }
                cases += 1;
            }
        }
    }
    assert!(cases >= 20, "{cases}");
}

#[test]
fn an_unchanged_mesh_changes_nothing() {
    for name in SAMPLES {
        let file = load(name);
        let m = mesh(&file);
        assert_eq!(
            changed_vortices(&m, &mesh(&file)),
            Some(Vec::new()),
            "{name}"
        );
    }
}

#[test]
fn another_layout_is_refused() {
    let file = load("plane");
    let m0 = mesh(&file);
    let mut src = std::fs::read_to_string(runs_dir().join("plane.avl")).unwrap();
    // Two chordwise vortices on the wing instead of one.
    let line = "1            1.0     16         -2.0";
    assert!(src.contains(line));
    src = src.replacen(line, "2            1.0     16         -2.0", 1);
    let more = load_avl_bytes(src.as_bytes(), &runs_dir()).unwrap();
    let m1 = mesh(&more);
    assert_ne!(m1.vortices.len(), m0.vortices.len());
    assert_eq!(changed_vortices(&m0, &m1), None);
    // A file with a surface less.
    let mut fewer = file.clone();
    fewer.surfaces.pop();
    assert_eq!(changed_vortices(&m0, &mesh(&fewer)), None);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    /// Random moves of plane's stabilizer and fin.
    #[test]
    fn random_moves_equal_a_full_rebuild(
        dx in -0.5f64..0.5,
        dz in -0.3f64..0.3,
        which in 0usize..2,
    ) {
        let file = load("plane");
        let s = ["STAB", "FIN"][which];
        let mut f = file.clone();
        let x = model_value(&f, &format!("{s}.translate_z")).unwrap();
        set_model_value(&mut f, &format!("{s}.translate_z"), x + dz).unwrap();
        check("plane", &f, &format!("{s}.translate_x"), dx);
    }
}
