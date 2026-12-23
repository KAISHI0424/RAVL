//! T285: edge cases of VOLAR's notes on coincident images and geometry below
//! a ground plane (`volar_geom::input::symmetry_warnings`), on hand-made
//! files loaded as `volar check` loads them.

use volar_geom::input::load_avl_bytes;

const ON: &str = "lies on its YDUPLICATE plane";
const BELOW: &str = "reaches below the ground plane";

/// The notes of one kind for a file with header symmetry `sym` and `body`.
fn notes(sym: &str, body: &str) -> Vec<(usize, String)> {
    let src = format!("Notes\n0.0\n{sym}\n10 1 10\n0 0 0\n{body}");
    let dir = std::env::temp_dir();
    let f = load_avl_bytes(src.as_bytes(), &dir).unwrap_or_else(|e| panic!("{e}\n{src}"));
    f.warnings
        .iter()
        .filter(|w| w.message.contains(ON) || w.message.contains(BELOW))
        .map(|w| (w.line, w.message.clone()))
        .collect()
}

/// A vertical fin with its root at (x, y, z) and YDUPLICATE `yd`.
fn fin(y_root: &str, y_tip: &str, yd: &str) -> String {
    format!(
        "SURFACE\nFin\n4 1.0 4 1.0\nYDUPLICATE\n{yd}\nSECTION\n0 {y_root} 0 1 0\n\
         SECTION\n0.2 {y_tip} 1.5 0.7 0\n"
    )
}

/// A wing at height `z` with incidence `ainc` (degrees) at both sections.
fn wing(z: &str, ainc: &str) -> String {
    format!(
        "SURFACE\nWing\n4 1.0 4 1.0\nYDUPLICATE\n0\nSECTION\n0 0 {z} 1 {ainc}\n\
         SECTION\n0 4 {z} 1 {ainc}\n"
    )
}

#[test]
fn fin_on_its_plane_within_1e_9_of_its_size() {
    // On the plane, or 1e-12 off it (size about 1.5): a note on line 8.
    for (root, tip) in [("0", "0"), ("1e-12", "-1e-12")] {
        let n = notes("0 0 0", &fin(root, tip, "0"));
        assert_eq!(n.len(), 1, "{root}");
        assert_eq!(n[0].0, 8);
        assert!(
            n[0].1
                .starts_with("surface 'Fin' lies on its YDUPLICATE plane y = 0:")
        );
    }
    // 1e-6 off the plane, or only the root on it: no note.
    assert!(notes("0 0 0", &fin("1e-6", "1e-6", "0")).is_empty());
    assert!(notes("0 0 0", &fin("0", "0.3", "0")).is_empty());
    // A fin on another plane than its YDUPLICATE plane: no note; on it: note.
    assert!(notes("0 0 0", &fin("2", "2", "0")).is_empty());
    assert_eq!(notes("0 0 0", &fin("2", "2", "2")).len(), 1);
}

#[test]
fn ground_plane_only_below_and_only_for_iz_sym_1() {
    // Exactly on the ground plane, or above: no note.
    assert!(notes("0 1 0", &wing("0", "0")).is_empty());
    assert!(notes("0 1 -0.5", &wing("0", "0")).is_empty());
    // Below: a note on the Nchordwise line (8).
    let n = notes("0 1 0.25", &wing("0", "0"));
    assert_eq!(n.len(), 1);
    assert_eq!(n[0].0, 8);
    assert!(
        n[0].1
            .starts_with("surface 'Wing' reaches below the ground plane z = 0.25 (iZsym 1)")
    );
    // Leading edge on the plane, trailing edge below through incidence.
    assert_eq!(notes("0 1 0", &wing("0", "5")).len(), 1);
    // Trailing edge raised instead: no note.
    assert!(notes("0 1 0", &wing("0", "-5")).is_empty());
    // A Z free surface (iZsym -1) or no Z symmetry: no ground note.
    assert!(notes("0 -1 0.25", &wing("0", "0")).is_empty());
    assert!(notes("0 0 0.25", &wing("0", "0")).is_empty());
}

#[test]
fn bodies_without_shape_on_their_plane() {
    // A body with no BFILE sits at its TRANSLATE point (radius 0).
    let body = |ty: &str, yd: &str, tz: &str| {
        format!("BODY\nPod\n6 1.0\nTRANSLATE\n0 {ty} {tz}\nYDUPLICATE\n{yd}\n")
    };
    let wing = wing("2", "0");
    let n = notes("0 0 0", &format!("{wing}{}", body("0.5", "0.5", "0")));
    assert_eq!(n.len(), 1, "{n:?}");
    assert_eq!(n[0].0, 17);
    assert_eq!(
        n[0].1,
        "body 'Pod' lies on its YDUPLICATE plane y = 0.5: AVL 3.52 builds its image in the \
         same place, so the file has two coincident bodies"
    );
    assert!(notes("0 0 0", &format!("{wing}{}", body("0.75", "0.5", "0"))).is_empty());
    // Below a ground plane at z = 0.1, and on it.
    let n = notes("0 1 0.1", &format!("{wing}{}", body("1", "0.5", "0")));
    assert_eq!(n.len(), 1, "{n:?}");
    assert!(
        n[0].1
            .starts_with("body 'Pod' reaches below the ground plane z = 0.1")
    );
    assert!(notes("0 1 0.1", &format!("{wing}{}", body("1", "0.5", "0.1"))).is_empty());
}
