//! T607: the whole-file `.avl` writer. Every sample file reads back as the
//! same model (header, surfaces and bodies), writing is stable, the body
//! text is exact for a hand case, unwritable bodies are refused, and random
//! files round trip bit for bit (2,000 of them, T623: header, symmetry,
//! surfaces with NACA, AIRFOIL and AFILE sections, controls, design
//! variables, polars, and bodies).

use proptest::prelude::*;
use volar_io::avl::{
    AvlFile, Body, BodyFile, BodySection, WriteError, parse_avl, parse_avl_in, write_avl,
    write_body, write_header, write_surface,
};

mod avl_gen;
use avl_gen::*;

/// `f` without file positions, warnings and dropped bodies (AVL never
/// built those, so the writer leaves them out): what a written file keeps.
fn kept(f: &AvlFile) -> AvlFile {
    AvlFile {
        header: f.header.clone(),
        surfaces: f.surfaces.iter().map(placeless).collect(),
        bodies: f.bodies.iter().map(placeless_body).collect(),
        warnings: Vec::new(),
        dropped_bodies: Vec::new(),
    }
}

fn round_trip(name: &str, f: &AvlFile) -> AvlFile {
    let written = write_avl(f).unwrap_or_else(|e| panic!("{name}: {e}"));
    let back = parse_avl(&written).unwrap_or_else(|e| panic!("{name}: {e}\n{written}"));
    assert_eq!(kept(&back), kept(f), "{name}\n{written}");
    for w in &back.warnings {
        assert!(
            !w.message.starts_with("line ignored") && !w.message.starts_with("misplaced line"),
            "{name}: {w:?}\n{written}"
        );
    }
    // Writing is stable.
    assert_eq!(write_avl(&back).unwrap(), written, "{name}");
    back
}

#[test]
fn every_sample_file_round_trips() {
    let (mut files, mut bodies, mut bsecs, mut bfiles) = (0, 0, 0, 0);
    let (mut mirrored, mut ranged, mut multi_file) = (0, 0, 0);
    let mut refused = Vec::new();
    let mut interleaved = 0;
    for (name, text) in sample_files() {
        let Ok(file) = parse_avl(&text) else {
            continue;
        };
        if let Err(e) = write_avl(&file) {
            assert!(matches!(e, WriteError::NotFinite { .. }), "{name}: {e}");
            refused.push(format!("{}: {e}", name.rsplit(['/', '\\']).next().unwrap()));
            continue;
        }
        let back = round_trip(&name, &file);
        // Block order is kept: the surfaces and bodies read back in the
        // same line order as in the original file.
        let order = |f: &AvlFile| {
            let mut v: Vec<(usize, char)> = f.surfaces.iter().map(|s| (s.line, 'S')).collect();
            v.extend(f.bodies.iter().map(|b| (b.line, 'B')));
            v.sort();
            v.into_iter().map(|(_, k)| k).collect::<String>()
        };
        assert_eq!(order(&back), order(&file), "{name}");
        interleaved += usize::from(order(&file).contains("BS"));
        files += 1;
        for b in &file.bodies {
            bodies += 1;
            bsecs += b.sections.len();
            bfiles += b.files.len();
            mirrored += usize::from(b.y_duplicate.is_some());
            ranged += b.files.iter().filter(|f| f.x_range.is_some()).count();
            multi_file += usize::from(b.files.len() > 1);
        }
    }
    println!(
        "{files} files, {bodies} bodies ({mirrored} mirrored), {bfiles} BFILE \
         ({ranged} with a range, {multi_file} bodies with several), {bsecs} BSEC"
    );
    assert_eq!(refused, ["c08_nan.avl: CDCL is not a finite number"]);
    assert!(files >= 490, "{files}");
    for (what, n) in [
        ("body", bodies),
        ("mirrored body", mirrored),
        ("BFILE", bfiles),
        ("BFILE range", ranged),
        ("BSEC", bsecs),
        ("several BFILEs", multi_file),
        ("a surface after a body", interleaved),
    ] {
        assert!(n > 0, "no sample with {what}");
    }
}

#[test]
fn written_reference_runs_load_their_body_files() {
    // Written next to the original, a file finds the same BFILE and AFILE
    // shapes: parsing the written text in the sample's folder (which reads
    // and checks every shape file) gives the same model.
    let runs = volar_testdata::workspace_root().join("reference/avl-3.52/runs");
    let mut checked = 0;
    for (name, text) in sample_files() {
        if !name.starts_with(&runs.display().to_string()) {
            continue;
        }
        let Ok(file) = parse_avl_in(&text, &runs) else {
            continue;
        };
        let written = write_avl(&file).unwrap();
        let back = parse_avl_in(&written, &runs).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(kept(&back), kept(&file), "{name}");
        // The same shape-file warnings, apart from their line numbers.
        let messages = |f: &AvlFile| -> Vec<String> {
            let mut m: Vec<String> = f
                .warnings
                .iter()
                .map(|w| w.message.clone())
                .filter(|m| !m.starts_with("line ignored") && !m.starts_with("misplaced line"))
                // A dropped body is not in the model, so it is not written.
                .filter(|m| !m.contains("dropped, as AVL 3.52 drops it"))
                .collect();
            m.sort();
            m
        };
        assert_eq!(messages(&back), messages(&file), "{name}");
        checked += 1;
    }
    assert!(checked >= 50, "{checked}");
}

fn hand_body() -> Body {
    let mut b = Body::new("Fuse pod".into(), 24, 1.0);
    b.y_duplicate = Some(-0.0);
    b.translate = [0.5, 2.0, -0.25];
    b.angle_deg = -0.0;
    b.sections.push(BodySection {
        center: [0.0, 0.0, 0.0],
        rad_y: 0.1,
        rad_z: 0.2,
    });
    b.files.push(BodyFile {
        path: "fuse.dat".into(),
        x_range: None,
        line: 0,
    });
    b.files.push(BodyFile {
        path: "pod body.dat".into(),
        x_range: Some([0.0, 0.5]),
        line: 0,
    });
    b
}

#[test]
fn hand_body_text_is_exact() {
    let expected = "\
#==============================================================
BODY
Fuse pod
#Nbody  Bspace
24 1.0
YDUPLICATE
-0.0
TRANSLATE
0.5 2.0 -0.25
ANGLE
-0.0
BSEC
#Xc Yc Zc Rady Radz
0.0 0.0 0.0 0.1 0.2
BFILE
\"fuse.dat\"
BFILE 0.0 0.5
\"pod body.dat\"
";
    assert_eq!(write_body(&hand_body()).unwrap(), expected);
}

#[test]
fn hand_file_round_trips_bit_for_bit() {
    let mut f = parse_avl("t\n0\n0 0 0\n1 1 1\n0 0 0\n").unwrap();
    f.bodies.push(hand_body());
    let back = round_trip("hand", &f);
    let b = &back.bodies[0];
    assert_eq!(b.y_duplicate.map(f64::to_bits), Some((-0.0f64).to_bits()));
    assert_eq!(b.angle_deg.to_bits(), (-0.0f64).to_bits());
    assert_eq!(b.file().unwrap().path, "pod body.dat");
}

#[test]
fn unwritable_bodies_are_refused() {
    for name in ["", " B", "B ", "#B", "!B", "B!x", "B\nx"] {
        let mut b = hand_body();
        b.name = name.into();
        assert_eq!(
            write_body(&b),
            Err(WriteError::BadName {
                what: "body name".into(),
                name: name.into()
            }),
            "{name:?}"
        );
    }
    let mut b = hand_body();
    b.b_space = f64::NAN;
    assert_eq!(
        write_body(&b),
        Err(WriteError::NotFinite {
            what: "Bspace".into()
        })
    );
    let mut b = hand_body();
    b.sections[0].rad_z = f64::NEG_INFINITY;
    assert_eq!(
        write_body(&b).unwrap_err().to_string(),
        "BSEC values is not a finite number"
    );
    let mut b = hand_body();
    b.files[1].x_range = Some([0.0, f64::NAN]);
    assert_eq!(
        write_body(&b),
        Err(WriteError::NotFinite {
            what: "body x/L range".into()
        })
    );
    for path in ["a\"b", "a!b", " a", "a "] {
        let mut b = hand_body();
        b.files[0].path = path.into();
        assert_eq!(
            write_body(&b),
            Err(WriteError::BadFileName { path: path.into() })
        );
    }
    // BSEC lines are read by GETFLT (128 columns), but five numbers in
    // their longest form (24 bytes) still fit.
    let mut b = hand_body();
    let x = -2.225_073_858_507_201_4e-308;
    assert_eq!(format!("{x:?}").len(), 24);
    b.sections[0] = BodySection {
        center: [x; 3],
        rad_y: x,
        rad_z: x,
    };
    let text = write_body(&b).unwrap();
    assert!(text.lines().any(|l| l.len() == 124), "{text}");
    let mut f = parse_avl("t\n0\n0 0 0\n1 1 1\n0 0 0\n").unwrap();
    f.bodies.push(b);
    round_trip("longest BSEC", &f);
    // A whole file stops at the first refused block.
    let mut f = parse_avl("t\n0\n0 0 0\n1 1 1\n0 0 0\n").unwrap();
    f.bodies.push(hand_body());
    f.bodies[0].name = String::new();
    assert!(matches!(write_avl(&f), Err(WriteError::BadName { .. })));
}

#[test]
fn body_on_its_mirror_plane_needs_a_surface_after_it() {
    let mut f = parse_avl("t\n0\n0 0 0\n1 1 1\n0 0 0\n").unwrap();
    let mut b = hand_body();
    b.translate[1] = 0.0;
    b.y_duplicate = Some(0.0);
    f.bodies.push(b.clone());
    let e = write_avl(&f).unwrap_err();
    assert_eq!(
        e,
        WriteError::BodyOnSymmetryPlane {
            name: "Fuse pod".into()
        }
    );
    assert_eq!(
        e.to_string(),
        "body \"Fuse pod\" is mirrored on its own plane and no surface follows it; AVL \
         would refuse the file"
    );
    // The reader agrees: the same text with the body last is refused.
    let mut text = write_header(&f.header).unwrap();
    text.push_str(&write_body(&b).unwrap());
    assert!(parse_avl(&text).is_err());
    // A surface written after it (file order by line) is accepted.
    let sample = sample_files()
        .into_iter()
        .find(|(n, _)| n.ends_with("b28_on_plane_then_surface.avl"))
        .unwrap();
    let file = parse_avl(&sample.1).unwrap();
    assert!(
        file.bodies
            .iter()
            .any(|b| b.y_duplicate == Some(0.0) && b.translate[1] == 0.0)
    );
    round_trip("b28", &file);
    // Without line numbers, bodies come last and the same body is refused.
    let mut moved = kept(&file);
    for s in &mut moved.surfaces {
        s.line = 0;
    }
    assert!(matches!(
        write_avl(&moved),
        Err(WriteError::BodyOnSymmetryPlane { .. })
    ));
    // With a -0.0 mirror plane too (-0.0 == 0.0, as in AVL).
    b.y_duplicate = Some(-0.0);
    f.bodies[0] = b;
    assert!(write_avl(&f).is_err());
}

#[test]
fn blocks_without_line_numbers_are_surfaces_then_bodies() {
    let mut f = parse_avl("t\n0\n0 0 0\n1 1 1\n0 0 0\n").unwrap();
    f.bodies.push(hand_body());
    let mut s = sample_files()
        .into_iter()
        .find_map(|(_, t)| parse_avl(&t).ok().filter(|f| !f.surfaces.is_empty()))
        .unwrap()
        .surfaces[0]
        .clone();
    s.line = 0;
    f.surfaces.push(s.clone());
    let mut blocks = write_header(&f.header).unwrap();
    blocks.push_str(&write_surface(&s).unwrap());
    blocks.push_str(&write_body(&f.bodies[0]).unwrap());
    assert_eq!(write_avl(&f).unwrap(), blocks);
}

#[test]
fn an_empty_name_body_file_reads_back_empty() {
    let mut b = hand_body();
    b.files[0].path = String::new();
    let text = write_body(&b).unwrap();
    assert!(text.contains("BFILE\n\" \"\n"), "{text}");
    let mut f = parse_avl("t\n0\n0 0 0\n1 1 1\n0 0 0\n").unwrap();
    f.bodies.push(b);
    let back = round_trip("empty BFILE name", &f);
    assert_eq!(back.bodies[0].files[0].path, "");
}

proptest! {
    // 2,000 cases (T623): every generated file round trips bit for bit.
    #![proptest_config(ProptestConfig::with_cases(2000))]
    #[test]
    fn random_files_round_trip(
        header in header_strategy(),
        surfaces in prop::collection::vec(surface_strategy(), 0..3),
        bodies in prop::collection::vec(body_strategy(), 0..4),
    ) {
        let mut f = parse_avl("random\n0\n0 0 0\n1 1 1\n0 0 0\n").unwrap();
        f.header = header;
        f.surfaces = surfaces.into_iter().map(with_kept_names).collect();
        f.bodies = bodies;
        let written = match write_avl(&f) {
            Ok(w) => w,
            Err(WriteError::NumbersTooLong { line, limit }) => {
                prop_assert!(line.len() > limit);
                return Ok(());
            }
            Err(e) => return Err(TestCaseError::fail(e.to_string())),
        };
        let back = parse_avl(&written).map_err(|e| TestCaseError::fail(format!("{e}\n{written}")))?;
        // Bit for bit, through the Debug form (which tells -0.0 from 0.0).
        prop_assert_eq!(format!("{:?}", kept(&back)), format!("{:?}", kept(&f)), "{}", written);
        prop_assert_eq!(write_avl(&back).unwrap(), written);
    }
}
