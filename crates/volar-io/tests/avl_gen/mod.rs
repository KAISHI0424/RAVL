//! Shared pieces of the `.avl` writer tests (T606, T607): the sample
//! files, model comparison without file positions, and proptest strategies
//! for models the reader accepts.
#![allow(dead_code)]

use proptest::prelude::*;
use volar_io::avl::{
    Airfoil, AirfoilSpec, Body, BodyFile, BodySection, CdCl, Control, Design, Header, Section,
    SpanSpacing, Surface, VortexCore,
};
use volar_testdata::workspace_root;

/// Every sample `.avl` file: the AVL 3.52 runs and the quirk scenarios.
pub fn sample_files() -> Vec<(String, String)> {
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
pub fn placeless(s: &Surface) -> Surface {
    let mut s = s.clone();
    s.line = 0;
    s.closed_at = None;
    for sec in &mut s.sections {
        sec.line = 0;
    }
    s
}

/// A body without its file positions.
pub fn placeless_body(b: &Body) -> Body {
    let mut b = b.clone();
    b.line = 0;
    for f in &mut b.files {
        f.line = 0;
    }
    b
}

pub fn finite() -> impl Strategy<Value = f64> {
    prop_oneof![
        -1e3..1e3f64,
        any::<f64>().prop_filter("finite", |x| x.is_finite()),
        Just(0.0),
        Just(-0.0),
        Just(1.0),
    ]
}

pub fn spacing() -> impl Strategy<Value = Option<SpanSpacing>> {
    proptest::option::of(
        (-20..40i32, finite()).prop_map(|(n_span, s_space)| SpanSpacing { n_span, s_space }),
    )
}

pub fn polar() -> impl Strategy<Value = Option<CdCl>> {
    proptest::option::of(
        prop::array::uniform3(prop::array::uniform2(-2.0..2.0f64))
            .prop_map(|points| CdCl { points }),
    )
}

pub fn airfoil() -> impl Strategy<Value = Option<AirfoilSpec>> {
    let shape = prop_oneof![
        (0..10000i32).prop_map(Airfoil::Naca),
        prop::collection::vec(prop::array::uniform2(-1.0..2.0f64), 2..8)
            .prop_map(Airfoil::Coordinates),
        "[a-z][a-z0-9_. /]{0,12}[a-z0-9]".prop_map(Airfoil::File),
    ];
    let range = proptest::option::of(prop::array::uniform2(-0.5..1.5f64));
    proptest::option::of((shape, range).prop_map(|(shape, x_range)| AirfoilSpec { shape, x_range }))
}

pub fn variable_name() -> impl Strategy<Value = String> {
    "[a-zA-Z_][a-zA-Z0-9_.é]{0,20}"
}

pub fn section_strategy() -> impl Strategy<Value = Section> {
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

pub fn surface_strategy() -> impl Strategy<Value = Surface> {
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
pub fn with_kept_names(mut s: Surface) -> Surface {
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

pub fn header_strategy() -> impl Strategy<Value = Header> {
    (
        "[A-Za-z0-9][A-Za-z0-9 ._()-]{0,60}[A-Za-z0-9]",
        finite(),
        (-3i32..4, -3i32..4, finite()),
        prop::array::uniform3(finite()),
        prop::array::uniform3(finite()),
        proptest::option::of(finite()),
        proptest::option::of(prop::array::uniform3(finite())),
    )
        .prop_map(
            |(title, mach, (iysym, izsym, zsym), r, xyz_ref, cdp, core)| Header {
                title,
                mach,
                iysym,
                izsym,
                zsym,
                sref: r[0],
                cref: r[1],
                bref: r[2],
                xyz_ref,
                cdp,
                core: core.map(|c| VortexCore {
                    chord_factor: c[0],
                    width_factor: c[1],
                    source_factor: c[2],
                }),
            },
        )
}

pub fn body_strategy() -> impl Strategy<Value = Body> {
    (
        "[A-Za-z][A-Za-z0-9 _#-]{0,30}[A-Za-z0-9]",
        (-5..60i32, finite()),
        (
            proptest::option::of(finite()),
            prop::array::uniform3(finite()),
            prop::array::uniform3(finite()),
            finite(),
        ),
        prop::collection::vec(
            (prop::array::uniform3(-1e3..1e3f64), finite(), finite()),
            0..4,
        ),
        prop::collection::vec(
            (
                "[a-z][a-z0-9_. /]{0,12}[a-z0-9]",
                proptest::option::of(prop::array::uniform2(-0.5..1.5f64)),
            ),
            0..3,
        ),
    )
        .prop_map(
            |(name, (n_body, b_space), (y_duplicate, scale, translate, angle_deg), secs, files)| {
                let mut b = Body::new(name, n_body, b_space);
                // AVL refuses to mirror a body on its own plane.
                b.y_duplicate = y_duplicate.filter(|y| *y != 0.0);
                b.scale = scale;
                b.translate = translate;
                b.angle_deg = angle_deg;
                b.sections = secs
                    .into_iter()
                    .map(|(center, rad_y, rad_z)| BodySection {
                        center,
                        rad_y,
                        rad_z,
                    })
                    .collect();
                b.files = files
                    .into_iter()
                    .map(|(path, x_range)| BodyFile {
                        path,
                        x_range,
                        line: 0,
                    })
                    .collect();
                b
            },
        )
}
