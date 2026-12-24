//! T1601: `Mesh::from_avl_past_limits`, the mesh of a model AVL's arrays
//! are too small for: `Mesh::from_avl`'s within them.

use volar_geom::mesh::Mesh;
use volar_testdata::runs_dir;

#[test]
fn the_same_mesh_within_the_limits_and_a_larger_one_past_them() {
    let dir = runs_dir();
    let mut n = 0;
    for f in std::fs::read_dir(&dir).unwrap() {
        let path = f.unwrap().path();
        if path.extension().is_none_or(|e| e != "avl") {
            continue;
        }
        let Ok(file) = volar_geom::input::load_avl_bytes(&std::fs::read(&path).unwrap(), &dir)
        else {
            continue;
        };
        let (a, b) = (
            Mesh::from_avl(&file, &dir, false),
            Mesh::from_avl_past_limits(&file, &dir, false),
        );
        // Debug text, since a mesh can hold NaN.
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "{}", path.display());
        n += 1;
    }
    assert!(n >= 20, "{n}");

    let bytes = std::fs::read(dir.join("b737.avl")).unwrap();
    let mut file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    let one = Mesh::from_avl(&file, &dir, false).unwrap();
    for s in &mut file.surfaces {
        s.n_chord *= 2;
        for sp in s.span.iter_mut() {
            sp.n_span *= 2;
        }
        for sp in s.sections.iter_mut().filter_map(|c| c.span.as_mut()) {
            sp.n_span *= 2;
        }
    }
    let refused = Mesh::from_avl(&file, &dir, false).unwrap_err();
    assert!(
        refused.0.contains("over AVL's limit of 5000"),
        "{}",
        refused.0
    );
    let four = Mesh::from_avl_past_limits(&file, &dir, false).unwrap();
    assert_eq!(four.vortices.len(), 4 * one.vortices.len());
    assert!(four.vortices.len() > 5000);
    assert_eq!(four.strips.len(), 2 * one.strips.len());
    // The finer strips cover the same surfaces: as wide in all.
    let widths = |m: &Mesh| -> Vec<f64> {
        let mut rest = m.strips.iter();
        m.surfaces
            .iter()
            .map(|s| rest.by_ref().take(s.n_span).map(|t| t.width).sum())
            .collect()
    };
    for (p, q) in widths(&one).iter().zip(widths(&four)) {
        assert!(*p > 0.0 && (p - q).abs() <= 1e-12 * p, "{p} {q}");
    }
}
