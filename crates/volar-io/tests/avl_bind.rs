//! T796: model paths of a sweep file (`volar_io::avl::bind`): a value set
//! by path, written with `write_avl`, gives the file a hand edit gives.

use proptest::prelude::*;
use std::path::PathBuf;
use volar_io::avl::{
    AvlFile, is_model_path, model_paths, model_value, parse_avl, path_meant, set_model_value,
    shape_paths, write_avl,
};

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

/// plane.avl with a ground plane (`iZsym` 1), so that it has a `Zsym` path.
fn grounded_plane() -> AvlFile {
    let mut avl = runs("plane.avl");
    assert_eq!((avl.header.izsym, avl.header.zsym), (0, 0.0));
    avl.header.izsym = 1;
    avl
}

/// T2775: `Zsym` is a path only with a ground plane or a free surface; AVL
/// ignores the number without one, so a sweep over it would change nothing.
#[test]
fn zsym_needs_a_ground_plane() {
    let refused = Err("`Zsym`: the file has no ground plane (its iZsym is 0)".to_string());
    let mut avl = runs("plane.avl");
    assert_eq!(model_value(&avl, "Zsym"), refused);
    assert_eq!(
        set_model_value(&mut avl, "Zsym", -2.0),
        refused.map(|_: f64| ())
    );
    assert_eq!(avl, runs("plane.avl"));
    let without = model_paths(&avl);
    assert!(!without.iter().any(|p| p == "Zsym"));
    for izsym in [1, -1] {
        avl.header.izsym = izsym;
        assert_eq!(set_model_value(&mut avl, "Zsym", -2.0), Ok(()));
        assert_eq!(
            (model_value(&avl, "Zsym"), avl.header.zsym),
            (Ok(-2.0), -2.0)
        );
        let with: Vec<String> = model_paths(&avl);
        assert_eq!(with[7], "Zsym");
        assert_eq!([&with[..7], &with[8..]].concat(), without);
    }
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
    let avl = grounded_plane();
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
            "`WING.section1.twist`: `twist` is not a section key (xle, yle, zle, chord, ainc, claf, or CONTROL.key); did you mean `ainc`?",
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

/// T1751: the paths a file has, for the sweep editor's path list.
#[test]
fn model_paths_lists_every_path_that_reads() {
    use volar_io::avl::bind::{BODY_KEYS, CONTROL_KEYS, SECTION_KEYS, SURFACE_KEYS};
    let plane = grounded_plane();
    let paths = model_paths(&plane);
    for p in plane_paths() {
        assert!(paths.iter().any(|q| q == p), "{p}");
    }
    assert!(
        !paths.iter().any(|p| p == "CDp"),
        "plane.avl has no CDp line"
    );
    assert_eq!(
        &paths[..8],
        [
            "Mach", "Sref", "Cref", "Bref", "Xref", "Yref", "Zref", "Zsym"
        ]
    );
    assert_eq!(paths[8], "WING.angle");
    // The count from the file's blocks: keys the file lacks are left out.
    let mut want = 8;
    for s in &plane.surfaces {
        want += SURFACE_KEYS.len() - usize::from(s.y_duplicate.is_none());
        for sec in &s.sections {
            want += SECTION_KEYS.len() - usize::from(sec.claf.is_none());
            want += CONTROL_KEYS.len() * sec.controls.len();
        }
    }
    for b in &plane.bodies {
        want += BODY_KEYS.len() - usize::from(b.y_duplicate.is_none());
    }
    assert_eq!(paths.len(), want);
    // Every reference file: each listed path reads, none twice.
    let dir = root().join("reference/avl-3.52/runs");
    let mut files = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        let path = e.unwrap().path();
        if path.extension().and_then(|x| x.to_str()) != Some("avl") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(avl) = parse_avl(&text) else {
            continue;
        };
        files += 1;
        let paths = model_paths(&avl);
        let unique: std::collections::HashSet<&String> = paths.iter().collect();
        assert_eq!(unique.len(), paths.len(), "{}", path.display());
        for p in &paths {
            assert!(is_model_path(p), "{p}");
            assert!(model_value(&avl, p).is_ok(), "{}: {p}", path.display());
        }
    }
    assert!(files >= 10, "{files}");
    let bd = runs("bd.avl");
    let paths = model_paths(&bd);
    assert!(paths.iter().any(|p| p == "Fuse pod.scale_x"));
    assert!(!paths.iter().any(|p| p == "Fuse pod.ydup"));
    // An ambiguous name gives no paths.
    let mut twice = runs("plane.avl");
    twice.surfaces[2].name = "WING".to_string();
    assert!(!model_paths(&twice).iter().any(|p| p.starts_with("WING.")));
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
        let base = grounded_plane();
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

/// T2278: every key of every path kind has a meaning, naming its AVL
/// keyword or quantity; header keys their own; unknown keys none.
#[test]
fn every_key_has_a_meaning() {
    use volar_io::avl::bind::{BODY_KEYS, CONTROL_KEYS, HEADER_KEYS, SECTION_KEYS, SURFACE_KEYS};
    use volar_io::avl::key_meaning;
    for k in HEADER_KEYS {
        let m = key_meaning(k).unwrap_or_else(|| panic!("{k}"));
        assert!(m.ends_with(&format!("({k})")), "{k}: {m}");
    }
    for (prefix, keys) in [
        ("WING", &SURFACE_KEYS[..]),
        ("WING.section1", &SECTION_KEYS[..]),
        ("WING.section1.flap", &CONTROL_KEYS[..]),
        ("Fuse", &BODY_KEYS[..]),
    ] {
        for k in keys {
            let path = format!("{prefix}.{k}");
            let m = key_meaning(&path).unwrap_or_else(|| panic!("{path}"));
            assert!(m.starts_with("the "), "{path}: {m}");
        }
    }
    // The angles say degrees.
    for p in ["WING.angle", "WING.section3.ainc"] {
        assert!(key_meaning(p).unwrap().contains("in degrees"), "{p}");
    }
    for p in ["WING.nope", "", "sref", "WING.section1.Chord"] {
        assert_eq!(key_meaning(p), None, "{p}");
    }
}

/// T2279: docs/sweep.md's model-path section names `key_meaning` and the
/// editor's hover.
#[test]
fn sweep_doc_names_key_meaning() {
    let doc = volar_testdata::doc_text("docs/sweep.md");
    let start = doc.find("## Model paths").unwrap();
    let section = &doc[start..start + doc[start..].find("\n## Derived").unwrap()];
    let text = section.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        text.contains("`volar_io::avl::key_meaning(path)` (T2278) says what the path's key sets")
    );
    assert!(text.contains("the editor's hover on a model path's `values` line shows it"));
}

/// T2605: a refusal names the key an everyday word or another case stands
/// for, and nothing for an unrelated word.
#[test]
fn everyday_words_name_the_key_meant() {
    let avl = runs("plane.avl");
    let section = "(xle, yle, zle, chord, ainc, claf, or CONTROL.key)";
    let surface = "(angle, cspace, ydup, scale_x, scale_y, scale_z, translate_x, translate_y, \
                   translate_z, or sectionK.key)";
    for (word, key) in [
        ("x", Some("xle")),
        ("y", Some("yle")),
        ("z", Some("zle")),
        ("c", Some("chord")),
        ("Chord", Some("chord")),
        ("YLE", Some("yle")),
        ("twist", Some("ainc")),
        ("angle", Some("ainc")),
        ("incidence", Some("ainc")),
        ("span", None),
        ("", None),
        ("xy", None),
    ] {
        let hint = key.map_or(String::new(), |k| format!("; did you mean `{k}`?"));
        let path = format!("WING.section2.{word}");
        assert_eq!(
            model_value(&avl, &path).unwrap_err(),
            format!("`{path}`: `{word}` is not a section key {section}{hint}")
        );
        // The key named is one the section takes.
        if let Some(k) = key {
            assert!(
                model_value(&avl, &format!("WING.section2.{k}")).is_ok(),
                "{k}"
            );
        }
    }
    for (word, key) in [
        ("x", Some("translate_x")),
        ("y", Some("translate_y")),
        ("z", Some("translate_z")),
        ("Angle", Some("angle")),
        ("incidence", Some("angle")),
        ("twist", Some("sectionK.ainc")),
        ("chord", Some("sectionK.chord")),
        ("xle", Some("sectionK.xle")),
        ("span", None),
    ] {
        let hint = key.map_or(String::new(), |k| format!("; did you mean `{k}`?"));
        let path = format!("WING.{word}");
        assert_eq!(
            model_value(&avl, &path).unwrap_err(),
            format!("`{path}`: `{word}` is not a SURFACE key {surface}{hint}")
        );
        if let Some(k) = key {
            let path = format!("WING.{}", k.replace("sectionK", "section1"));
            assert!(model_value(&avl, &path).is_ok(), "{path}");
        }
    }
}

/// T2642: the shape paths are the model paths, in their order, without the
/// header's values and the four keys that leave the shape as it is. The
/// names of surfaces and controls have no part in it.
#[test]
fn shape_paths_leave_out_what_is_no_shape() {
    let plane = shape_paths(&runs("plane.avl"));
    let section = |s: &str, k: usize, control: &str| -> Vec<String> {
        let mut v: Vec<String> = ["xle", "yle", "zle", "chord", "ainc"]
            .iter()
            .map(|key| format!("{s}.section{k}.{key}"))
            .collect();
        v.extend(
            ["xhinge", "hinge_x", "hinge_y", "hinge_z"]
                .iter()
                .map(|key| format!("{s}.section{k}.{control}.{key}")),
        );
        v
    };
    let mut want = Vec::new();
    for (s, duplicated, control) in [
        ("WING", true, "aileron"),
        ("STAB", true, "elevator"),
        ("FIN", false, "rudder"),
    ] {
        want.push(format!("{s}.angle"));
        want.extend(duplicated.then(|| format!("{s}.ydup")));
        for key in ["scale", "translate"] {
            want.extend(["x", "y", "z"].iter().map(|a| format!("{s}.{key}_{a}")));
        }
        want.extend(section(s, 1, control));
        want.extend(section(s, 2, control));
    }
    assert_eq!(plane, want);

    let mut claf = 0;
    for name in ["bd.avl", "b737.avl", "supra.avl", "test.avl", "vanilla.avl"] {
        let mut avl = runs(name);
        // Names that look like keys change nothing.
        let first = avl.surfaces[0].name.clone();
        avl.surfaces[0].name = "gain".to_string();
        let (all, shape) = (model_paths(&avl), shape_paths(&avl));
        let left_out = |p: &String| {
            let key = p.rsplit('.').next().unwrap();
            !p.contains('.') || ["cspace", "claf", "gain", "sgndup"].contains(&key)
        };
        let kept: Vec<String> = all.iter().filter(|p| !left_out(p)).cloned().collect();
        assert_eq!(shape, kept, "{name} ({first})");
        assert!(shape.iter().any(|p| p == "gain.angle") && shape.len() < all.len());
        assert_eq!(
            shape.iter().filter(|p| p.contains(".scale_x")).count(),
            avl.surfaces.len() + avl.bodies.len(),
            "{name}"
        );
        claf += all.iter().filter(|p| p.ends_with(".claf")).count();
    }
    assert!(claf > 0, "a sample with CLAF lines");
}

/// T2610: a refusal names the header value, surface, body or control meant
/// by a word in another case or a letter or two off, and nothing else's.
#[test]
fn names_a_letter_off_are_named() {
    let plane = runs("plane.avl");
    let bd = runs("bd.avl");
    let header = "names no header value (Mach, Sref, Cref, Bref, Xref, Yref, Zref, Zsym, CDp), \
                  SURFACE or BODY";
    for (avl, path, name) in [
        // Another case.
        (&plane, "sref", Some("Sref")),
        (&plane, "MACH", Some("Mach")),
        (&bd, "cdP", Some("CDp")),
        (&plane, "wing.angle", Some("WING")),
        (&bd, "fuse POD.scale_x", Some("Fuse pod")),
        // One letter of a short name: changed, dropped, added, swapped.
        (&plane, "WINK.angle", Some("WING")),
        (&plane, "WIG.section1.chord", Some("WING")),
        (&plane, "FINN.translate_z", Some("FIN")),
        (&plane, "STBA.section2.elevator.gain", Some("STAB")),
        // Two of a long one.
        (&bd, "Horizntal tial.angle", Some("Horizontal tail")),
        (&bd, "Fusepodd.scale_y", Some("Fuse pod")),
        // Too far off, a header value's own near ones, and no name at all.
        (&plane, "WIGN2.angle", None),
        (&plane, "FI.angle", None),
        (&plane, "Dref", None),
        (&plane, "TAIL.angle", None),
        (&plane, ".angle", None),
        (&bd, "Horizntl tial.angle", None),
    ] {
        let hint = name.map_or(String::new(), |n| format!("; did you mean `{n}`?"));
        assert_eq!(
            model_value(avl, path).unwrap_err(),
            format!("`{path}` {header}{hint}")
        );
        // The path with the name meant is one of the model's.
        if let Some(n) = name {
            let rest = &path[path.find('.').unwrap_or(path.len())..];
            assert!(model_value(avl, &format!("{n}{rest}")).is_ok(), "{n}{rest}");
        }
    }
    // As near to two names: neither. To one twice (its two blocks): that one.
    let mut twins = plane.clone();
    twins.surfaces[1].name = "WINK".to_string();
    assert_eq!(
        model_value(&twins, "WINE.angle").unwrap_err(),
        format!("`WINE.angle` {header}")
    );
    twins.surfaces[1].name = "WING".to_string();
    assert_eq!(
        model_value(&twins, "WINE.angle").unwrap_err(),
        format!("`WINE.angle` {header}; did you mean `WING`?")
    );
    // The nearer of two, and a name with a dot of its own.
    twins.surfaces[1].name = "wing.tip".to_string();
    assert_eq!(
        model_value(&twins, "WING.tpi.angle").unwrap_err(),
        "`WING.tpi.angle`: `tpi.angle` is not a SURFACE key (angle, cspace, ydup, scale_x, \
         scale_y, scale_z, translate_x, translate_y, translate_z, or sectionK.key)"
    );
    twins.surfaces[0].name = "Main".to_string();
    assert_eq!(
        model_value(&twins, "wing.tpi.angle").unwrap_err(),
        format!("`wing.tpi.angle` {header}; did you mean `wing.tip`?")
    );

    let no_control =
        |path: &str, name: &str| format!("`{path}`: section 1 has no CONTROL `{name}`");
    for (name, meant) in [
        ("Aileron", true),
        ("ailron", true),
        ("alieorn", true),
        ("elevator", false),
        ("ail", false),
    ] {
        let path = format!("WING.section1.{name}.gain");
        let hint = if meant {
            "; did you mean `aileron`?"
        } else {
            ""
        };
        assert_eq!(
            model_value(&plane, &path).unwrap_err(),
            no_control(&path, name) + hint
        );
    }
}

/// T2610: a `BODY`'s and a `CONTROL`'s keys by an everyday word, AVL's label
/// or another case, as T2605 has a section's.
#[test]
fn everyday_words_name_a_body_or_control_key() {
    let (plane, bd) = (runs("plane.avl"), runs("bd.avl"));
    let ended = |key: Option<&str>| key.map_or(String::new(), |k| format!("; did you mean `{k}`?"));
    for (word, key) in [
        ("x", Some("translate_x")),
        ("dY", Some("translate_y")),
        ("Z", Some("translate_z")),
        ("Xscale", Some("scale_x")),
        ("Yscale", Some("scale_y")),
        ("Zscale", Some("scale_z")),
        ("Scale_X", Some("scale_x")),
        ("length", None),
        ("angle", None),
        ("", None),
    ] {
        let path = format!("Fuse pod.{word}");
        assert_eq!(
            model_value(&bd, &path).unwrap_err(),
            if word.is_empty() {
                "`Fuse pod.` names no header value (Mach, Sref, Cref, Bref, Xref, Yref, Zref, \
                 Zsym, CDp), SURFACE or BODY"
                    .to_string()
            } else {
                format!(
                    "`{path}`: `{word}` is not a BODY key (ydup, scale_x, scale_y, scale_z, \
                     translate_x, translate_y, translate_z){}",
                    ended(key)
                )
            }
        );
        if let Some(k) = key {
            assert!(model_value(&bd, &format!("Fuse pod.{k}")).is_ok(), "{k}");
        }
    }
    // A surface's by AVL's labels too; `Ydupl` for a value the surface has not.
    for (word, key) in [
        ("Xscale", "scale_x"),
        ("dZ", "translate_z"),
        ("dAinc", "angle"),
        ("Ydupl", "ydup"),
    ] {
        let e = model_value(&plane, &format!("WING.{word}")).unwrap_err();
        assert!(e.ends_with(&ended(Some(key))), "{e}");
        assert!(model_value(&plane, &format!("WING.{key}")).is_ok(), "{key}");
    }
    for (word, key) in [
        ("Cgain", Some("gain")),
        ("Gain", Some("gain")),
        ("hinge", Some("xhinge")),
        ("Xhinge", Some("xhinge")),
        ("x_hinge", Some("xhinge")),
        ("x", Some("hinge_x")),
        ("y", Some("hinge_y")),
        ("Z", Some("hinge_z")),
        ("SgnDup", Some("sgndup")),
        ("sign", Some("sgndup")),
        ("angle", None),
        ("", None),
    ] {
        let path = format!("WING.section1.aileron.{word}");
        assert_eq!(
            model_value(&plane, &path).unwrap_err(),
            format!(
                "`{path}`: `{word}` is not a CONTROL key (gain, xhinge, hinge_x, hinge_y, \
                 hinge_z, sgndup){}",
                ended(key)
            )
        );
        if let Some(k) = key {
            assert!(
                model_value(&plane, &format!("WING.section1.aileron.{k}")).is_ok(),
                "{k}"
            );
        }
    }
}

/// T2921: a sweep parameter that is no name of the case nor a model path is
/// refused with the name meant, the case's own before the header's.
#[test]
fn a_parameter_a_letter_off_is_named() {
    let controls = ["flap", "aileron", "rudder"];
    let designs = ["twist1", "twist2", "bend"];
    let mut hinted = 0;
    for (name, meant) in [
        // The run-case variables, the rates by AVL's names.
        ("Alpha", Some("alpha")),
        ("alpah", Some("alpha")),
        ("mach", Some("Mach")),
        ("pb/2V", Some("pb2V")),
        ("QC2v", Some("qc2V")),
        ("CD0", Some("CDo")),
        // Controls, design variables, a trim target and header values.
        ("Flap", Some("flap")),
        ("alieron", Some("aileron")),
        ("ruder", Some("rudder")),
        ("bent", Some("bend")),
        ("cy", Some("CY")),
        ("sref", Some("Sref")),
        ("Xreff", Some("Xref")),
        // Near two of them, or none.
        ("twist3", None),
        ("qb2V", None),
        ("cl", None),
        ("Aref", None),
        ("CD", None),
        ("elevator", None),
        ("", None),
    ] {
        let hint = meant.map_or(String::new(), |n| format!("; did you mean `{n}`?"));
        assert_eq!(
            volar_io::sweep::unknown_parameter(name, &controls, &designs),
            format!("`{name}` is not a run-case variable, control or design variable{hint}")
        );
        hinted += usize::from(meant.is_some());
    }
    assert_eq!(hinted, 13);
    // Only of what the model has.
    assert_eq!(
        volar_io::sweep::unknown_parameter("Flap", &[], &[]),
        "`Flap` is not a run-case variable, control or design variable"
    );
}

proptest! {
    /// T2921: one letter of a name changed for one no name holds, or two
    /// neighbours swapped, still names it.
    #[test]
    fn one_slip_in_a_long_name_is_seen(k in 0usize..3, at in 0usize..5, swap: bool) {
        let controls = ["aileron", "elevator", "spoiler"];
        let mut letters: Vec<char> = controls[k].chars().collect();
        if swap {
            letters.swap(at, at + 1);
        } else {
            letters[at] = '#';
        }
        let slip: String = letters.into_iter().collect();
        let message = volar_io::sweep::unknown_parameter(&slip, &controls, &[]);
        let end = format!("; did you mean `{}`?", controls[k]);
        prop_assert!(slip == controls[k] || message.ends_with(&end), "{}", message);
    }
}

/// T2925: a refusal names the key meant by one a letter or two off, of each
/// kind of key, and the section by one off or cut short; none where two are
/// as near or the word is too short for a slip.
#[test]
fn keys_a_letter_off_are_named() {
    let (plane, bd) = (runs("plane.avl"), runs("bd.avl"));
    let surface = "is not a SURFACE key (angle, cspace, ydup, scale_x, scale_y, scale_z, \
                   translate_x, translate_y, translate_z, or sectionK.key)";
    let section = "is not a section key (xle, yle, zle, chord, ainc, claf, or CONTROL.key)";
    let control = "is not a CONTROL key (gain, xhinge, hinge_x, hinge_y, hinge_z, sgndup)";
    let body = "is not a BODY key (ydup, scale_x, scale_y, scale_z, translate_x, translate_y, \
                translate_z)";
    for (avl, start, word, says, meant, path) in [
        (&plane, "WING.", "angel", surface, "angle", "WING.angle"),
        (&plane, "WING.", "Angel", surface, "angle", "WING.angle"),
        (
            &plane,
            "WING.",
            "translte_x",
            surface,
            "translate_x",
            "WING.translate_x",
        ),
        (&plane, "WING.", "translate_w", surface, "", ""),
        (
            &plane,
            "WING.",
            "scalex",
            surface,
            "scale_x",
            "WING.scale_x",
        ),
        (&plane, "WING.", "scale", surface, "", ""),
        (&plane, "WING.", "cspac", surface, "cspace", "WING.cspace"),
        // A section's key: the section is still to be written.
        (&plane, "WING.", "chrod", surface, "sectionK.chord", ""),
        (&plane, "WING.", "anic", surface, "sectionK.ainc", ""),
        (
            &plane,
            "WING.section2.",
            "chrod",
            section,
            "chord",
            "WING.section2.chord",
        ),
        (
            &plane,
            "WING.section2.",
            "cord",
            section,
            "chord",
            "WING.section2.chord",
        ),
        (
            &plane,
            "WING.section2.",
            "anic",
            section,
            "ainc",
            "WING.section2.ainc",
        ),
        (&plane, "WING.section2.", "yl", section, "", ""),
        (&plane, "WING.section2.", "wle", section, "", ""),
        (
            &plane,
            "WING.section1.aileron.",
            "gian",
            control,
            "gain",
            "WING.section1.aileron.gain",
        ),
        (
            &plane,
            "WING.section1.aileron.",
            "xhigne",
            control,
            "xhinge",
            "WING.section1.aileron.xhinge",
        ),
        (&plane, "WING.section1.aileron.", "hinge_w", control, "", ""),
        (
            &bd,
            "Fuse pod.",
            "translte_z",
            body,
            "translate_z",
            "Fuse pod.translate_z",
        ),
        (&bd, "Fuse pod.", "scale_w", body, "", ""),
        // The section itself, with its number.
        (
            &plane,
            "WING.",
            "Section2.chord",
            surface,
            "section2",
            "WING.section2.chord",
        ),
        (
            &plane,
            "WING.",
            "sction2.chrod",
            surface,
            "section2",
            "WING.section2.chord",
        ),
        (
            &plane,
            "WING.",
            "sec2.chord",
            surface,
            "section2",
            "WING.section2.chord",
        ),
        // Four words to put right, and a section the surface has not.
        (
            &plane,
            "WING.",
            "SECT1.Aileron.Gain",
            surface,
            "section1",
            "WING.section1.aileron.gain",
        ),
        (&plane, "WING.", "sec9.chord", surface, "section9", ""),
        (&plane, "WING.", "section.chord", surface, "", ""),
        (&plane, "WING.", "panel2.chord", surface, "", ""),
        (
            &plane,
            "WING.",
            "2.chord",
            surface,
            "section2",
            "WING.section2.chord",
        ),
        (&plane, "WING.", "9.8", surface, "section9", ""),
        (&plane, "WING.", ".chord", surface, "sectionK.chord", ""),
    ] {
        let whole = format!("{start}{word}");
        let hint = if meant.is_empty() {
            String::new()
        } else {
            format!("; did you mean `{meant}`?")
        };
        assert_eq!(
            model_value(avl, &whole).unwrap_err(),
            format!("`{whole}`: `{word}` {says}{hint}")
        );
        assert_eq!(path_meant(avl, &whole).unwrap_or_default(), path, "{whole}");
        if !path.is_empty() {
            assert!(model_value(avl, path).is_ok(), "{path}");
        }
    }
    assert_eq!(
        path_meant(&plane, "wnig.Section1.Ailreon.Gian").as_deref(),
        Some("WING.section1.aileron.gain")
    );
}

proptest! {
    /// T2922: a path of the model in capitals (T2925: `SECTION2` too) is meant
    /// for that path, and one with a slip in it for a path of the model, if
    /// for any.
    #[test]
    fn a_path_meant_is_one_of_the_models(k in 0usize..1000, at in 0usize..60, to in "[a-z.# ]") {
        for avl in [grounded_plane(), runs("bd.avl"), runs("supra.avl")] {
            let paths = model_paths(&avl);
            let path = &paths[k % paths.len()];
            prop_assert_eq!(path_meant(&avl, path), None, "nothing to change in {}", path);
            let upper = path.to_uppercase();
            if &upper != path && model_value(&avl, &upper).is_err() {
                prop_assert_eq!(path_meant(&avl, &upper), Some(path.clone()));
            }
            let mut letters: Vec<char> = path.chars().collect();
            let n = at % letters.len();
            letters[n] = to.chars().next().unwrap();
            let slip: String = letters.into_iter().collect();
            if let Some(meant) = path_meant(&avl, &slip) {
                prop_assert!(paths.contains(&meant), "{} for {}", meant, slip);
                prop_assert!(model_value(&avl, &slip).is_err());
            }
        }
    }
}
