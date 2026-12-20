//! T796: model paths of a sweep file (`ravl_io::avl::bind`): a value set
//! by path, written with `write_avl`, gives the file a hand edit gives.

use proptest::prelude::*;
use ravl_io::avl::{AvlFile, is_model_path, model_value, parse_avl, set_model_value, write_avl};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> AvlFile {
    let text = std::fs::read_to_string(root().join(path)).unwrap();
    parse_avl(&text).unwrap()
}

fn runs(name: &str) -> AvlFile {
    read(&format!("reference/avl-3.52/runs/{name}"))
}

/// tests/data/sweepbind/plane-edit.avl is plane.avl with four numbers
/// edited by hand (Sref, WING section 2's chord, its first aileron gain,
/// STAB's TRANSLATE x).
#[test]
fn bound_plane_equals_the_hand_edit() {
    let mut avl = runs("plane.avl");
    for (path, v) in [
        ("Sref", 13.0),
        ("WING.section2.chord", 0.65),
        ("WING.section1.aileron.gain", 0.8),
        ("STAB.translate_x", 6.5),
    ] {
        set_model_value(&mut avl, path, v).unwrap();
        assert_eq!(model_value(&avl, path), Ok(v), "{path}");
    }
    let hand = read("tests/data/sweepbind/plane-edit.avl");
    assert_eq!(avl, hand);
    assert_eq!(write_avl(&avl).unwrap(), write_avl(&hand).unwrap());
    // Only the named control line changed: section 2's aileron keeps 1.
    assert_eq!(model_value(&avl, "WING.section2.aileron.gain"), Ok(1.0));
}

/// A body path, on bd.avl (its body's name has a blank).
#[test]
fn bound_body_equals_the_hand_edit() {
    let mut avl = runs("bd.avl");
    assert_eq!(model_value(&avl, "Fuse pod.translate_x"), Ok(-12.5));
    set_model_value(&mut avl, "Fuse pod.translate_x", -12.0).unwrap();
    let hand = read("tests/data/sweepbind/bd-edit.avl");
    assert_eq!(avl, hand);
    assert_eq!(write_avl(&avl).unwrap(), write_avl(&hand).unwrap());
}

/// Every key reads the field it names, on plane.avl.
#[test]
fn every_key_reads_its_field() {
    let avl = runs("plane.avl");
    let cases: [(&str, f64); 21] = [
        ("Mach", 0.0),
        ("Sref", 12.0),
        ("Cref", 1.0),
        ("Bref", 15.0),
        ("Xref", 0.0),
        ("Zsym", 0.0),
        ("WING.angle", 4.0),
        ("WING.cspace", 1.0),
        ("WING.ydup", 0.0),
        ("WING.scale_y", 1.0),
        ("STAB.translate_z", 0.5),
        ("WING.section1.xle", -0.25),
        ("WING.section2.yle", 7.5),
        ("WING.section2.zle", 0.5),
        ("WING.section2.chord", 0.7),
        ("WING.section1.ainc", 0.0),
        ("WING.section1.aileron.xhinge", 0.0),
        ("WING.section1.aileron.sgndup", -1.0),
        ("WING.section1.aileron.hinge_y", 0.0),
        ("STAB.section1.elevator.gain", 1.0),
        ("FIN.section1.rudder.sgndup", 1.0),
    ];
    for (path, v) in cases {
        assert_eq!(model_value(&avl, path), Ok(v), "{path}");
    }
}

/// Every refusal, exactly; a refused set leaves the file unchanged.
#[test]
fn refusals_are_exact() {
    let avl = runs("plane.avl");
    let cases = [
        (
            "alpha",
            "`alpha` names no header value (Mach, Sref, Cref, Bref, Xref, Yref, Zref, Zsym, CDp), SURFACE or BODY",
        ),
        ("CDp", "`CDp`: the file has no CDp line"),
        (
            "TAIL.angle",
            "`TAIL.angle` names no header value (Mach, Sref, Cref, Bref, Xref, Yref, Zref, Zsym, CDp), SURFACE or BODY",
        ),
        (
            "WING.",
            "`WING.` names no header value (Mach, Sref, Cref, Bref, Xref, Yref, Zref, Zsym, CDp), SURFACE or BODY",
        ),
        (
            "WING.span",
            "`WING.span`: `span` is not a SURFACE key (angle, cspace, ydup, scale_x, scale_y, scale_z, translate_x, translate_y, translate_z, or sectionK.key)",
        ),
        ("FIN.ydup", "`FIN.ydup`: SURFACE FIN has no YDUPLICATE"),
        (
            "WING.section0.chord",
            "`WING.section0.chord`: SURFACE WING has sections 1 to 2",
        ),
        (
            "WING.section3.chord",
            "`WING.section3.chord`: SURFACE WING has sections 1 to 2",
        ),
        (
            "WING.section1.twist",
            "`WING.section1.twist`: `twist` is not a section key (xle, yle, zle, chord, ainc, claf, or CONTROL.key)",
        ),
        (
            "WING.section1.claf",
            "`WING.section1.claf`: section 1 has no CLAF line",
        ),
        (
            "WING.section1.elevator.gain",
            "`WING.section1.elevator.gain`: section 1 has no CONTROL `elevator`",
        ),
        (
            "WING.section1.aileron.angle",
            "`WING.section1.aileron.angle`: `angle` is not a CONTROL key (gain, xhinge, hinge_x, hinge_y, hinge_z, sgndup)",
        ),
        (
            "WING.sectionx.chord",
            "`WING.sectionx.chord`: `sectionx.chord` is not a SURFACE key (angle, cspace, ydup, scale_x, scale_y, scale_z, translate_x, translate_y, translate_z, or sectionK.key)",
        ),
    ];
    for (path, message) in cases {
        assert_eq!(model_value(&avl, path), Err(message.to_string()), "{path}");
        let mut copy = avl.clone();
        assert_eq!(
            set_model_value(&mut copy, path, 9.0),
            Err(message.to_string())
        );
        assert_eq!(copy, avl, "{path}");
    }
    let bd = runs("bd.avl");
    assert_eq!(
        model_value(&bd, "Fuse pod.length"),
        Err("`Fuse pod.length`: `length` is not a BODY key (ydup, scale_x, scale_y, scale_z, translate_x, translate_y, translate_z)".to_string())
    );
    assert_eq!(
        model_value(&bd, "Fuse pod.ydup"),
        Err("`Fuse pod.ydup`: BODY Fuse pod has no YDUPLICATE".to_string())
    );
}

/// Two blocks a path can start with are refused, named in file order.
#[test]
fn ambiguous_names_are_refused() {
    let mut avl = runs("plane.avl");
    avl.surfaces[2].name = "WING".to_string();
    assert_eq!(
        model_value(&avl, "WING.angle"),
        Err(
            "`WING.angle` is ambiguous: it can start with SURFACE WING or SURFACE WING".to_string()
        )
    );
    avl.surfaces[2].name = "WING.section1".to_string();
    assert_eq!(
        model_value(&avl, "WING.section1.chord"),
        Err(
            "`WING.section1.chord` is ambiguous: it can start with SURFACE WING or SURFACE WING.section1"
                .to_string()
        )
    );
    // A dotted name no other name starts is fine.
    let mut avl = runs("plane.avl");
    avl.surfaces[2].name = "FIN.v2".to_string();
    assert_eq!(model_value(&avl, "FIN.v2.translate_x"), Ok(6.0));
}

#[test]
fn model_paths_and_run_case_names() {
    for p in ["Sref", "Mach", "CDp", "WING.angle", "a.b"] {
        assert!(is_model_path(p), "{p}");
    }
    for p in ["alpha", "beta", "aileron", "CDo", "pb2V"] {
        assert!(!is_model_path(p), "{p}");
    }
}

fn plane_paths() -> Vec<&'static str> {
    vec![
        "Mach",
        "Sref",
        "Cref",
        "Bref",
        "Xref",
        "Yref",
        "Zref",
        "Zsym",
        "WING.angle",
        "WING.cspace",
        "WING.ydup",
        "WING.scale_x",
        "STAB.translate_y",
        "WING.section1.xle",
        "WING.section2.chord",
        "FIN.section2.ainc",
        "STAB.section2.elevator.hinge_z",
        "WING.section2.aileron.sgndup",
    ]
}

proptest! {
    /// Set then read gives the value back; setting a path's own value
    /// changes nothing; two paths do not touch each other.
    #[test]
    fn set_get_round_trip(
        a in 0usize..18,
        b in 0usize..18,
        x in -1e6f64..1e6,
        y in -1e6f64..1e6,
    ) {
        let paths = plane_paths();
        let base = runs("plane.avl");
        let mut same = base.clone();
        let v = model_value(&base, paths[a]).unwrap();
        set_model_value(&mut same, paths[a], v).unwrap();
        prop_assert_eq!(&same, &base);
        let mut f = base.clone();
        set_model_value(&mut f, paths[a], x).unwrap();
        set_model_value(&mut f, paths[b], y).unwrap();
        prop_assert_eq!(model_value(&f, paths[b]).unwrap(), y);
        if a != b {
            prop_assert_eq!(model_value(&f, paths[a]).unwrap(), x);
        }
        // Written and read back, the values survive bit for bit.
        let back = parse_avl(&write_avl(&f).unwrap()).unwrap();
        prop_assert_eq!(model_value(&back, paths[b]).unwrap().to_bits(), y.to_bits());
    }
}
