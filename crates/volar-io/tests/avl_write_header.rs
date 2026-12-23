//! T605: the `.avl` header writer. Every sample header (and `CORE` block)
//! reads back unchanged, writing is stable, the text is exact for a hand
//! case, unwritable values are refused, and random headers round trip.

use proptest::prelude::*;
use volar_io::avl::{Header, VortexCore, WriteError, parse_avl, write_header};
use volar_testdata::workspace_root;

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

#[test]
fn every_sample_header_round_trips() {
    let (mut checked, mut with_cdp, mut with_core) = (0, 0, 0);
    for (name, text) in sample_files() {
        let Ok(file) = parse_avl(&text) else {
            continue;
        };
        let h = &file.header;
        let written = write_header(h).unwrap_or_else(|e| panic!("{name}: {e}"));
        let back = parse_avl(&written).unwrap_or_else(|e| panic!("{name}: {e}\n{written}"));
        assert_eq!(&back.header, h, "{name}");
        assert!(back.surfaces.is_empty() && back.bodies.is_empty(), "{name}");
        // Writing is stable.
        assert_eq!(write_header(&back.header).unwrap(), written, "{name}");
        checked += 1;
        with_cdp += usize::from(h.cdp.is_some());
        with_core += usize::from(h.core.is_some());
    }
    assert!(checked >= 55, "{checked}");
    assert!(with_cdp > 0, "no sample with a CDp line");
    println!("{checked} headers, {with_cdp} with CDp, {with_core} with CORE");
}

fn vanilla() -> Header {
    Header {
        title: "Plane Vanilla".into(),
        mach: 0.0,
        iysym: 1,
        izsym: -1,
        zsym: -0.25,
        sref: 9.0,
        cref: 0.9,
        bref: 10.0,
        xyz_ref: [0.5, 0.0, 1e-7],
        cdp: Some(0.02),
        core: Some(VortexCore {
            chord_factor: 0.1,
            width_factor: 2.5,
            source_factor: 1.0,
        }),
    }
}

#[test]
fn exact_text() {
    assert_eq!(
        write_header(&vanilla()).unwrap(),
        "Plane Vanilla\n#Mach\n0.0\n#IYsym IZsym Zsym\n1 -1 -0.25\n#Sref Cref Bref\n\
         9.0 0.9 10.0\n#Xref Yref Zref\n0.5 0.0 1e-7\n#CDp\n0.02\nCORE\n0.1 2.5 1.0\n"
    );
    let plain = Header {
        cdp: None,
        core: None,
        ..vanilla()
    };
    let text = write_header(&plain).unwrap();
    assert!(text.ends_with("#Xref Yref Zref\n0.5 0.0 1e-7\n"), "{text}");
    assert_eq!(parse_avl(&text).unwrap().header, plain);
}

#[test]
fn unwritable_headers_are_refused() {
    for title in ["", "#x", "!x", "a!b", " lead", "trail ", "two\nlines"] {
        let h = Header {
            title: title.into(),
            ..vanilla()
        };
        assert_eq!(
            write_header(&h),
            Err(WriteError::BadName {
                what: "the title".into(),
                name: title.into()
            }),
            "{title:?}"
        );
    }
    let e = write_header(&Header {
        title: "".into(),
        ..vanilla()
    })
    .unwrap_err();
    assert_eq!(
        e.to_string(),
        "the title \"\" would not read back from an .avl file"
    );
    for (h, what) in [
        (
            Header {
                mach: f64::NAN,
                ..vanilla()
            },
            "Mach",
        ),
        (
            Header {
                zsym: f64::INFINITY,
                ..vanilla()
            },
            "Zsym",
        ),
        (
            Header {
                bref: f64::NEG_INFINITY,
                ..vanilla()
            },
            "Sref Cref Bref",
        ),
        (
            Header {
                xyz_ref: [0.0, f64::NAN, 0.0],
                ..vanilla()
            },
            "Xref Yref Zref",
        ),
        (
            Header {
                cdp: Some(f64::NAN),
                ..vanilla()
            },
            "CDp",
        ),
    ] {
        let e = write_header(&h).unwrap_err();
        assert_eq!(e, WriteError::NotFinite { what: what.into() });
        assert_eq!(e.to_string(), format!("{what} is not a finite number"));
    }
    let long = Header {
        title: "x".repeat(257),
        ..vanilla()
    };
    let e = write_header(&long).unwrap_err();
    assert_eq!(
        e,
        WriteError::LineTooLong {
            line: "x".repeat(257)
        }
    );
    assert!(
        e.to_string()
            .starts_with("line of 257 bytes is longer than AVL reads (256): xxx")
    );
}

fn finite() -> impl Strategy<Value = f64> {
    prop_oneof![
        -1e6f64..1e6,
        any::<f64>().prop_filter("finite", |x| x.is_finite()),
        Just(0.0),
        Just(-0.0),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(500))]

    #[test]
    fn random_headers_round_trip(
        title in "[A-Za-z0-9][A-Za-z0-9 ._()-]{0,60}[A-Za-z0-9]",
        mach in finite(), iysym in -3i32..4, izsym in -3i32..4, zsym in finite(),
        r in prop::array::uniform3(finite()), x in prop::array::uniform3(finite()),
        cdp in prop::option::of(finite()), core in prop::option::of(prop::array::uniform3(finite())),
    ) {
        let h = Header {
            title, mach, iysym, izsym, zsym, sref: r[0], cref: r[1], bref: r[2], xyz_ref: x, cdp,
            core: core.map(|c| VortexCore { chord_factor: c[0], width_factor: c[1], source_factor: c[2] }),
        };
        let text = write_header(&h).unwrap();
        let back = parse_avl(&text).unwrap().header;
        // Bit for bit, -0.0 included.
        prop_assert_eq!(format!("{back:?}"), format!("{h:?}"));
    }
}
