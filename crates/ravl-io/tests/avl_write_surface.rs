//! T606: the `.avl` surface and section writer. Every sample surface reads
//! back unchanged (all keywords, airfoils, polars, controls and design
//! variables), writing is stable, the text is exact for a hand case,
//! unwritable values are refused, and random surfaces round trip.

use proptest::prelude::*;
use ravl_io::avl::{
    Airfoil, AirfoilSpec, AvlFile, CdCl, Control, Design, NUMBERS_END, Section, SpanSpacing,
    Surface, WriteError, parse_avl, write_header, write_surface,
};
use ravl_io::userio::GETFLT_COLUMNS;
use ravl_testdata::workspace_root;

/// Every sample `.avl` file: the AVL 3.52 runs and the quirk scenarios.
fn sample_files() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let runs = workspace_root().join("reference/avl-3.52/runs");
    let quirks = workspace_root().join("tests/data/avl-quirks");
    let mut dirs = vec![runs];
    if let Ok(rd) = std::fs::read_dir(&quirks) {
        let mut subs: Vec<_> = rd
            .map(|e| e.unwrap().path())
            .filter(|p| p.is_dir())
            .collect();
        subs.sort();
        dirs.extend(subs);
    }
    for dir in dirs {
        let mut names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "avl"))
            .collect();
        names.sort();
        for p in names {
            let bytes = std::fs::read(&p).unwrap();
            let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
            out.push((p.display().to_string(), text));
        }
    }
    out
}

/// A surface without its file positions, which a written file can't keep.
fn placeless(s: &Surface) -> Surface {
    let mut s = s.clone();
    s.line = 0;
    s.closed_at = None;
    for sec in &mut s.sections {
        sec.line = 0;
    }
    s
}

/// The header and surfaces of `f` as one `.avl` text.
fn write_surfaces(f: &AvlFile) -> Result<String, WriteError> {
    let mut text = write_header(&f.header)?;
    for s in &f.surfaces {
        text.push_str(&write_surface(s)?);
    }
    Ok(text)
}

/// Reader warnings that would mean the writer wrote a line AVL takes
/// differently from what was meant. (A name over AVL's length warns, but
/// the writer keeps all its bytes on purpose; the model comparison checks
/// that the kept part is the same.)
fn is_layout_warning(message: &str) -> bool {
    message.starts_with("line ignored") || message.starts_with("misplaced line")
}

fn round_trip(name: &str, f: &AvlFile) -> AvlFile {
    let written = write_surfaces(f).unwrap_or_else(|e| panic!("{name}: {e}"));
    let back = parse_avl(&written).unwrap_or_else(|e| panic!("{name}: {e}\n{written}"));
    assert_eq!(back.header, f.header, "{name}");
    let a: Vec<_> = f.surfaces.iter().map(placeless).collect();
    let b: Vec<_> = back.surfaces.iter().map(placeless).collect();
    assert_eq!(b, a, "{name}\n{written}");
    assert!(back.bodies.is_empty(), "{name}");
    for w in &back.warnings {
        assert!(!is_layout_warning(&w.message), "{name}: {w:?}\n{written}");
    }
    // Writing is stable.
    assert_eq!(write_surfaces(&back).unwrap(), written, "{name}");
    back
}

#[test]
fn every_sample_surface_round_trips() {
    let (mut files, mut surfaces, mut sections) = (0, 0, 0);
    let (mut naca, mut coords, mut afile, mut ranged) = (0, 0, 0, 0);
    let (mut controls, mut designs, mut polars, mut clafs, mut lrange) = (0, 0, 0, 0, 0);
    let (mut long_names, mut negative_counts) = (0, 0);
    let mut refused = Vec::new();
    for (name, text) in sample_files() {
        let Ok(file) = parse_avl(&text) else {
            continue;
        };
        if let Err(e) = write_surfaces(&file) {
            // Only a NaN or infinite value read from the file can't be written.
            assert!(matches!(e, WriteError::NotFinite { .. }), "{name}: {e}");
            refused.push(format!("{}: {e}", name.rsplit('/').next().unwrap()));
            continue;
        }
        round_trip(&name, &file);
        files += 1;
        for s in &file.surfaces {
            surfaces += 1;
            lrange += usize::from(!s.full_range);
            polars += usize::from(s.cdcl.is_some());
            negative_counts += usize::from(s.n_chord < 0);
            for sec in &s.sections {
                sections += 1;
                polars += usize::from(sec.cdcl.is_some());
                clafs += usize::from(sec.claf.is_some());
                negative_counts += usize::from(sec.span.is_some_and(|sp| sp.n_span < 0));
                controls += sec.controls.len();
                designs += sec.designs.len();
                long_names += sec
                    .controls
                    .iter()
                    .filter(|c| c.name_bytes.len() > 16)
                    .count();
                if let Some(a) = &sec.airfoil {
                    ranged += usize::from(a.x_range.is_some());
                    match a.shape {
                        Airfoil::Naca(_) => naca += 1,
                        Airfoil::Coordinates(_) => coords += 1,
                        Airfoil::File(_) => afile += 1,
                    }
                }
            }
        }
    }
    println!(
        "{files} files, {surfaces} surfaces, {sections} sections; airfoils: {naca} NACA, \
         {coords} AIRFOIL, {afile} AFILE, {ranged} with a range; {controls} controls, \
         {designs} designs, {polars} polars, {clafs} CLAF, {lrange} LRANGE off, \
         {long_names} long control names, {negative_counts} negative counts"
    );
    assert_eq!(refused, ["c08_nan.avl: CDCL is not a finite number"]);
    // Every kind of block must be exercised by the samples.
    assert!(
        files >= 55 && surfaces >= 100 && sections >= 400,
        "{files} {surfaces} {sections}"
    );
    for (what, n) in [
        ("NACA", naca),
        ("AIRFOIL", coords),
        ("AFILE", afile),
        ("airfoil range", ranged),
        ("CONTROL", controls),
        ("DESIGN", designs),
        ("CDCL", polars),
        ("CLAF", clafs),
        ("LRANGE off", lrange),
    ] {
        assert!(n > 0, "no sample with {what}");
    }
}

fn section(y: f64) -> Section {
    Section {
        line: 0,
        xle: [0.0, y, 0.0],
        chord: 1.0,
        ainc_deg: 0.0,
        span: None,
        airfoil: None,
        claf: None,
        cdcl: None,
        controls: Vec::new(),
        designs: Vec::new(),
    }
}

fn hand_surface() -> Surface {
    let mut s = Surface::new(
        "Wing".into(),
        8,
        1.0,
        Some(SpanSpacing {
            n_span: 12,
            s_space: -2.0,
        }),
    );
    s.component = Some(3);
    s.y_duplicate = Some(0.0);
    s.angle_deg = 2.5;
    s.wake = false;
    s.cdcl = Some(CdCl {
        points: [[-1.0, 0.02], [0.2, 0.01], [1.2, 0.03]],
    });
    let mut root = section(0.0);
    root.airfoil = Some(AirfoilSpec {
        shape: Airfoil::Naca(12),
        x_range: None,
    });
    root.claf = Some(1.1);
    root.controls.push(Control {
        name: "flap".into(),
        name_bytes: b"flap".to_vec(),
        gain: 1.0,
        x_hinge: 0.75,
        hinge_axis: [0.0, 1.0, 0.0],
        sgn_dup: -1.0,
    });
    let mut tip = section(5.0);
    tip.xle[0] = 0.25;
    tip.chord = 0.5;
    tip.span = Some(SpanSpacing {
        n_span: -3,
        s_space: 1.0,
    });
    tip.airfoil = Some(AirfoilSpec {
        shape: Airfoil::File("af dir/tip.dat".into()),
        x_range: Some([0.0, 0.5]),
    });
    tip.designs.push(Design {
        name: "twist".into(),
        name_bytes: b"twist".to_vec(),
        weight: -0.5,
    });
    s.sections = vec![root, tip];
    // The tip's partial AFILE range: the reader turns AVL's LRANGE off.
    s.full_range = false;
    s
}

#[test]
fn hand_surface_text_is_exact() {
    let text = write_surface(&hand_surface()).unwrap();
    let expected = "\
#==============================================================
SURFACE
Wing
#Nchordwise  Cspace   [Nspanwise   Sspace]
8 1.0 12 -2.0
COMPONENT
3
YDUPLICATE
0.0
ANGLE
2.5
NOWAKE
CDCL
#CL1 CD1 CL2 CD2 CL3 CD3
-1.0 0.02 0.2 0.01 1.2 0.03
#--------------------------------------------------------------
SECTION
#Xle Yle Zle Chord Ainc [Nspanwise Sspace]
0.0 0.0 0.0 1.0 0.0
NACA
0012
CLAF
1.1
CONTROL
#Cname Cgain Xhinge HingeVec SgnDup
flap 1.0 0.75 0.0 1.0 0.0 -1.0
#--------------------------------------------------------------
SECTION
#Xle Yle Zle Chord Ainc [Nspanwise Sspace]
0.25 5.0 0.0 0.5 0.0 -3.5 1.0
AFILE 0.0 0.5
\"af dir/tip.dat\"
DESIGN
#Dname Dweight
twist -0.5
";
    assert_eq!(text, expected);
}

#[test]
fn hand_surface_round_trips() {
    let mut f = parse_avl("t\n0\n0 0 0\n1 1 1\n0 0 0\n").unwrap();
    f.surfaces.push(hand_surface());
    let back = round_trip("hand", &f);
    let s = &back.surfaces[0];
    assert!(!s.full_range);
    assert_eq!(s.sections[1].span.unwrap().n_span, -3);
}

#[test]
fn lrange_off_without_a_partial_airfoil_round_trips() {
    // An airfoil with a partial range that a later one replaced: AVL keeps
    // LRANGE off. The writer reproduces it with a skipped AFILE line.
    let text = "t\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n4 1.0 4 1.0\n\
                SECTION\n0 0 0 1 0\nNACA 0.0 0.5\n2412\nNACA\n0012\n\
                SECTION\n0 1 0 1 0\n";
    let f = parse_avl(text).unwrap();
    assert!(!f.surfaces[0].full_range);
    assert!(
        f.surfaces[0].sections[0]
            .airfoil
            .as_ref()
            .unwrap()
            .full_range()
    );
    let back = round_trip("replaced airfoil", &f);
    assert!(!back.surfaces[0].full_range);
    // Also when no section has an airfoil at all.
    let mut flat = f.clone();
    flat.surfaces[0].sections[0].airfoil = None;
    let back = round_trip("flat sections", &flat);
    assert!(!back.surfaces[0].full_range);
    assert!(back.surfaces[0].sections[0].airfoil.is_none());
}

#[test]
fn negative_and_zero_counts_read_back() {
    for n in [-1000, -3, -1, 0, 1, 7, 500] {
        let mut s = hand_surface();
        s.n_chord = n;
        s.sections[0].span = Some(SpanSpacing {
            n_span: n.clamp(-400, 400),
            s_space: 0.0,
        });
        let mut f = parse_avl("t\n0\n0 0 0\n1 1 1\n0 0 0\n").unwrap();
        f.surfaces.push(s);
        let text = write_surfaces(&f).unwrap();
        let back = parse_avl(&text).unwrap();
        assert_eq!(back.surfaces[0].n_chord, n, "{text}");
        assert_eq!(
            back.surfaces[0].sections[0].span.unwrap().n_span,
            n.clamp(-400, 400)
        );
    }
}

#[test]
fn long_and_unicode_control_names_keep_their_bytes() {
    let mut s = hand_surface();
    let long = "aileron_outboard_left"; // 21 bytes: AVL keeps 16, matches on all
    let uni = "ruddérvatorXXXXX"; // a 2-byte character inside the 16 bytes
    for (i, n) in [long, uni].iter().enumerate() {
        let mut c = s.sections[0].controls[0].clone();
        c.name_bytes = n.as_bytes().to_vec();
        c.name = String::new(); // filled by the reader
        s.sections[i].controls.push(c);
    }
    let mut f = parse_avl("t\n0\n0 0 0\n1 1 1\n0 0 0\n").unwrap();
    f.surfaces.push(s);
    let text = write_surfaces(&f).unwrap();
    let back = parse_avl(&text).unwrap();
    let c = &back.surfaces[0].sections[0].controls[1];
    assert_eq!(c.name_bytes, long.as_bytes());
    assert_eq!(c.name, "aileron_outboard");
    let c = &back.surfaces[0].sections[1].controls[0];
    assert_eq!(c.name_bytes, uni.as_bytes());
    assert_eq!(c.name, "ruddérvatorXXXX");
}

#[test]
fn unwritable_surfaces_are_refused() {
    let bad_name = |name: &str| {
        let mut s = hand_surface();
        s.name = name.into();
        write_surface(&s)
    };
    for name in ["", " Wing", "Wing ", "#Wing", "!Wing", "Wi!ng", "Wi\nng"] {
        assert_eq!(
            bad_name(name),
            Err(WriteError::BadName {
                what: "surface name".into(),
                name: name.into()
            }),
            "{name:?}"
        );
    }
    let e = bad_name("Wi!ng").unwrap_err();
    assert_eq!(
        e.to_string(),
        "surface name \"Wi!ng\" would not read back from an .avl file"
    );

    let mut s = hand_surface();
    s.sections[1].chord = f64::NAN;
    assert_eq!(
        write_surface(&s),
        Err(WriteError::NotFinite {
            what: "Xle Yle Zle Chord Ainc".into()
        })
    );
    let mut s = hand_surface();
    s.sections[0].cdcl = Some(CdCl {
        points: [[0.0, f64::INFINITY], [0.0; 2], [0.0; 2]],
    });
    assert_eq!(
        write_surface(&s).unwrap_err().to_string(),
        "CDCL is not a finite number"
    );

    for name in ["", "two words", "!x", "#x", "a!b"] {
        let mut s = hand_surface();
        s.sections[0].controls[0].name_bytes = name.as_bytes().to_vec();
        assert_eq!(
            write_surface(&s),
            Err(WriteError::BadName {
                what: "control name".into(),
                name: name.into()
            }),
            "{name:?}"
        );
        let mut s = hand_surface();
        s.sections[1].designs[0].name_bytes = name.as_bytes().to_vec();
        assert_eq!(
            write_surface(&s),
            Err(WriteError::BadName {
                what: "design variable name".into(),
                name: name.into()
            }),
            "{name:?}"
        );
    }

    for path in ["a\"b", "a!b", " a", "a ", "a\nb"] {
        let mut s = hand_surface();
        s.sections[1].airfoil.as_mut().unwrap().shape = Airfoil::File(path.into());
        assert_eq!(
            write_surface(&s),
            Err(WriteError::BadFileName { path: path.into() }),
            "{path:?}"
        );
    }

    // CONTROL numbers past column 120 would be cut off by AVL.
    let mut s = hand_surface();
    let x = 0.123_456_789_012_345_67;
    s.sections[0].controls[0].gain = x;
    s.sections[0].controls[0].x_hinge = x;
    s.sections[0].controls[0].hinge_axis = [x; 3];
    s.sections[0].controls[0].sgn_dup = -x;
    let line = format!("flap {x:?} {x:?} {x:?} {x:?} {x:?} {:?}", -x);
    assert!(line.len() > NUMBERS_END);
    assert_eq!(
        write_surface(&s),
        Err(WriteError::NumbersTooLong {
            line: line.clone(),
            limit: NUMBERS_END
        })
    );
    assert_eq!(
        WriteError::NumbersTooLong {
            line: line.clone(),
            limit: NUMBERS_END
        }
        .to_string(),
        format!(
            "line of {} bytes has numbers past column 120, where AVL stops reading them: {line}",
            line.len()
        )
    );
    // At exactly 120 bytes it is still read.
    let over = line.len() - NUMBERS_END;
    for c in &mut s.sections[0].controls[0].hinge_axis {
        *c = 0.5;
    }
    let shorter = line.len() - 3 * (format!("{x:?}").len() - 3);
    assert!(shorter <= NUMBERS_END, "{over} {shorter}");
    let name_len = 4 + NUMBERS_END - shorter;
    s.sections[0].controls[0].name_bytes = vec![b'f'; name_len];
    let text = write_surface(&s).unwrap();
    let written = text.lines().find(|l| l.starts_with("fff")).unwrap();
    assert_eq!(written.len(), NUMBERS_END);
    s.sections[0].controls[0].name_bytes.push(b'f');
    assert!(matches!(
        write_surface(&s),
        Err(WriteError::NumbersTooLong { .. })
    ));
}

#[test]
fn section_numbers_stop_at_getflt_columns() {
    // AVL's GETFLT reads 128 columns: a longer SECTION line would lose its
    // last digits (-4.5e-30 would read as -4.5e-3).
    let mut s = hand_surface();
    let long = -1.799_322_303_452_923e-308;
    s.sections[1].xle = [380.968_299_043_094_8, long, 432.876_460_473_619_2];
    s.sections[1].chord = -3.311_196_857_951_156e-68;
    s.sections[1].ainc_deg = 6.771_542_548_884_761e-84;
    s.sections[1].span = Some(SpanSpacing {
        n_span: 0,
        s_space: -4.542_993_058_621_023e-30,
    });
    let line = "380.9682990430948 -1.799322303452923e-308 432.8764604736192 \
                -3.311196857951156e-68 6.771542548884761e-84 0 -4.542993058621023e-30";
    assert_eq!(
        write_surface(&s),
        Err(WriteError::NumbersTooLong {
            line: line.into(),
            limit: GETFLT_COLUMNS
        })
    );
    // Shorter numbers fit: the whole line is read.
    s.sections[1].span.as_mut().unwrap().s_space = -4.5e-30;
    let mut f = parse_avl("t\n0\n0 0 0\n1 1 1\n0 0 0\n").unwrap();
    f.surfaces.push(s);
    let back = round_trip("128 columns", &f);
    assert_eq!(back.surfaces[0].sections[1].span.unwrap().s_space, -4.5e-30);
}

fn finite() -> impl Strategy<Value = f64> {
    prop_oneof![
        -1e3..1e3f64,
        any::<f64>().prop_filter("finite", |x| x.is_finite()),
        Just(0.0),
        Just(-0.0),
        Just(1.0),
    ]
}

fn spacing() -> impl Strategy<Value = Option<SpanSpacing>> {
    proptest::option::of(
        (-20..40i32, finite()).prop_map(|(n_span, s_space)| SpanSpacing { n_span, s_space }),
    )
}

fn polar() -> impl Strategy<Value = Option<CdCl>> {
    proptest::option::of(
        prop::array::uniform3(prop::array::uniform2(-2.0..2.0f64))
            .prop_map(|points| CdCl { points }),
    )
}

fn airfoil() -> impl Strategy<Value = Option<AirfoilSpec>> {
    let shape = prop_oneof![
        (0..10000i32).prop_map(Airfoil::Naca),
        prop::collection::vec(prop::array::uniform2(-1.0..2.0f64), 2..8)
            .prop_map(Airfoil::Coordinates),
        "[a-z][a-z0-9_. /]{0,12}[a-z0-9]".prop_map(Airfoil::File),
    ];
    let range = proptest::option::of(prop::array::uniform2(-0.5..1.5f64));
    proptest::option::of((shape, range).prop_map(|(shape, x_range)| AirfoilSpec { shape, x_range }))
}

fn variable_name() -> impl Strategy<Value = String> {
    "[a-zA-Z_][a-zA-Z0-9_.é]{0,20}"
}

fn section_strategy() -> impl Strategy<Value = Section> {
    (
        prop::array::uniform3(finite()),
        finite(),
        finite(),
        spacing(),
        airfoil(),
        proptest::option::of(finite()),
        polar(),
        prop::collection::vec(
            (
                variable_name(),
                -2.0..2.0f64,
                -1.0..1.0f64,
                prop::array::uniform3(-1.0..1.0f64),
                -1.0..1.0f64,
            ),
            0..3,
        ),
        prop::collection::vec((variable_name(), finite()), 0..3),
    )
        .prop_map(
            |(xle, chord, ainc_deg, span, airfoil, claf, cdcl, cs, ds)| Section {
                line: 0,
                xle,
                chord,
                ainc_deg,
                span,
                airfoil,
                claf,
                cdcl,
                controls: cs
                    .into_iter()
                    .map(|(n, gain, x_hinge, hinge_axis, sgn_dup)| Control {
                        name: String::new(),
                        name_bytes: n.into_bytes(),
                        gain,
                        x_hinge,
                        hinge_axis,
                        sgn_dup,
                    })
                    .collect(),
                designs: ds
                    .into_iter()
                    .map(|(n, weight)| Design {
                        name: String::new(),
                        name_bytes: n.into_bytes(),
                        weight,
                    })
                    .collect(),
            },
        )
}

fn surface_strategy() -> impl Strategy<Value = Surface> {
    (
        "[A-Za-z][A-Za-z0-9 _#-]{0,30}[A-Za-z0-9]",
        (-5..30i32, finite(), spacing()),
        (
            proptest::option::of(-5..10i32),
            proptest::option::of(finite()),
            prop::array::uniform3(finite()),
            prop::array::uniform3(finite()),
            finite(),
        ),
        (any::<bool>(), any::<bool>(), any::<bool>(), any::<bool>()),
        polar(),
        prop::collection::vec(section_strategy(), 2..5),
    )
        .prop_map(
            |(
                name,
                (n_chord, c_space, span),
                (component, y_duplicate, scale, translate, angle_deg),
                (wake, albe, load, lrange_off),
                cdcl,
                sections,
            )| {
                let mut s = Surface::new(name, n_chord, c_space, span);
                s.component = component;
                s.y_duplicate = y_duplicate.filter(|y| *y != 0.0);
                s.scale = scale;
                s.translate = translate;
                s.angle_deg = angle_deg;
                s.wake = wake;
                s.albe = albe;
                s.load = load;
                s.cdcl = cdcl;
                s.sections = sections;
                // AVL refuses negative section counts (and sums over 500)
                // without a surface Nspanwise.
                if s.span.is_none_or(|sp| sp.n_span == 0) {
                    for sec in &mut s.sections {
                        if let Some(sp) = &mut sec.span {
                            sp.n_span = sp.n_span.max(0);
                        }
                    }
                }
                // The reader's LRANGE: off if any airfoil range is partial,
                // and otherwise as chosen.
                let partial = s
                    .sections
                    .iter()
                    .any(|sec| sec.airfoil.as_ref().is_some_and(|a| !a.full_range()));
                s.full_range = !partial && !lrange_off;
                s
            },
        )
}

/// The names the reader keeps (16 bytes of the full name), so a generated
/// surface compares equal to what it reads back.
fn with_kept_names(mut s: Surface) -> Surface {
    let keep = |bytes: &[u8]| {
        let text = std::str::from_utf8(bytes).unwrap();
        let mut end = 0;
        for (i, c) in text.char_indices() {
            if i + c.len_utf8() > 16 {
                break;
            }
            end = i + c.len_utf8();
        }
        text[..end].to_string()
    };
    for sec in &mut s.sections {
        for c in &mut sec.controls {
            c.name = keep(&c.name_bytes);
        }
        for d in &mut sec.designs {
            d.name = keep(&d.name_bytes);
        }
    }
    s
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]
    #[test]
    fn random_surfaces_round_trip(surfaces in prop::collection::vec(surface_strategy(), 1..3)) {
        let mut f = parse_avl("random\n0\n0 0 0\n1 1 1\n0 0 0\n").unwrap();
        f.surfaces = surfaces.into_iter().map(with_kept_names).collect();
        let written = match write_surfaces(&f) {
            Ok(w) => w,
            // Random CONTROL lines can run past column 120, SECTION lines
            // past GETFLT's 128.
            Err(WriteError::NumbersTooLong { line, limit }) => {
                prop_assert!(limit == NUMBERS_END || limit == GETFLT_COLUMNS);
                prop_assert!(line.len() > limit);
                return Ok(());
            }
            Err(e) => return Err(TestCaseError::fail(e.to_string())),
        };
        let back = parse_avl(&written).map_err(|e| TestCaseError::fail(format!("{e}\n{written}")))?;
        let a: Vec<_> = f.surfaces.iter().map(placeless).collect();
        let b: Vec<_> = back.surfaces.iter().map(placeless).collect();
        // Bit for bit, through the Debug form (which tells -0.0 from 0.0).
        prop_assert_eq!(format!("{b:?}"), format!("{a:?}"), "{}", written);
        prop_assert_eq!(write_surfaces(&back).unwrap(), written);
    }
}
