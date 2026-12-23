//! T987, T992: the load CSV for the FEM export. bd's loads (surface,
//! viscous on testcdcl, body) round-trip bit for bit; the header and a
//! line of each kind are exact; bad input (including files from before
//! the `kind` column) gives the exact error; a property test round-trips
//! random loads of all kinds (T1118: couples too) including signed zeros, subnormals and
//! extreme values.

mod common;

use common::load_case;
use proptest::prelude::*;
use volar_aero::loads::{
    BodyLoad, CSV_HEADER, CoupleLoad, CsvError, ElementLoad, Load, ViscousLoad, element_loads,
    read_csv, viscous_loads, write_csv,
};
use volar_aero::{OperatingPoint, Prepared};
use volar_geom::Vec3;

fn bits(l: &[Load]) -> Vec<(u8, usize, usize, usize, [u64; 6])> {
    l.iter()
        .map(|l| {
            let (kind, a, b, v, p, f) = match l {
                Load::Surface(l) => (0, l.surface, l.strip, l.vortex, l.point, l.force),
                Load::Viscous(l) => (1, l.surface, l.strip, 0, l.point, l.force),
                Load::Body(l) => (2, l.body, l.segment, 0, l.point, l.force),
                Load::Couple(l) => (3, l.surface, l.strip, 0, l.point, l.moment),
            };
            (
                kind,
                a,
                b,
                v,
                [p.x, p.y, p.z, f.x, f.y, f.z].map(f64::to_bits),
            )
        })
        .collect()
}

fn state(case: &volar_io::case::Case, n_controls: usize) -> OperatingPoint {
    let h = &case.avl.header;
    OperatingPoint {
        alpha: 0.06,
        beta: 0.02,
        wrot: Vec3::new(0.0, 0.01, 0.0),
        delcon: vec![0.5; n_controls],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: h.cdp_used(),
    }
}

#[test]
fn every_kind_round_trips() {
    let mut loads = Vec::new();
    for name in ["bd", "testcdcl-section"] {
        let (case, mesh) = load_case(name);
        let h = &case.avl.header;
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        let p = state(&case, mesh.n_controls);
        let deldes = vec![0.0; mesh.n_designs];
        let forces = prep.vortex_forces(&mesh, &p, &deldes).unwrap();
        loads.extend(element_loads(&mesh, &forces).into_iter().map(Load::Surface));
        loads.extend(
            viscous_loads(&mesh, &forces, &p)
                .unwrap()
                .into_iter()
                .map(Load::Viscous),
        );
        loads.extend(prep.body_loads(&p).into_iter().map(Load::Body));
    }
    for kind in 0..3 {
        assert!(bits(&loads).iter().any(|b| b.0 == kind), "kind {kind}");
    }
    let text = write_csv(&loads);
    assert!(text.starts_with(&format!("{CSV_HEADER}\n")));
    assert_eq!(text.lines().count(), loads.len() + 1);
    assert!(text.ends_with('\n'));
    assert_eq!(bits(&read_csv(&text).unwrap()), bits(&loads));
}

#[test]
fn exact_lines_and_errors() {
    let (p, f) = (Vec3::new(1.5, -0.0, 1e-300), Vec3::new(0.1, -2.0, 5e-324));
    let loads = [
        Load::Surface(ElementLoad {
            surface: 2,
            strip: 17,
            vortex: 301,
            point: p,
            force: f,
        }),
        Load::Viscous(ViscousLoad {
            surface: 1,
            strip: 4,
            point: p,
            force: f,
        }),
        Load::Body(BodyLoad {
            body: 0,
            segment: 9,
            point: p,
            force: f,
        }),
        Load::Couple(CoupleLoad {
            surface: 3,
            strip: 5,
            point: p,
            moment: f,
        }),
    ];
    assert_eq!(
        CSV_HEADER,
        "kind,surface_or_body,strip_or_segment,vortex,x,y,z,fx,fy,fz"
    );
    assert_eq!(
        write_csv(&loads),
        format!(
            "{CSV_HEADER}\n\
             surface,2,17,301,1.5,-0.0,1e-300,0.1,-2.0,5e-324\n\
             viscous,1,4,,1.5,-0.0,1e-300,0.1,-2.0,5e-324\n\
             body,0,9,,1.5,-0.0,1e-300,0.1,-2.0,5e-324\n\
             couple,3,5,,1.5,-0.0,1e-300,0.1,-2.0,5e-324\n"
        )
    );
    assert_eq!(bits(&read_csv(&write_csv(&loads)).unwrap()), bits(&loads));
    assert_eq!(write_csv(&[]), format!("{CSV_HEADER}\n"));
    assert_eq!(read_csv(""), Err(CsvError::Header));
    // A file from before the kind column.
    assert_eq!(
        read_csv("surface,strip,vortex,x,y,z,fx,fy,fz\n0,0,0,1,2,3,4,5,6\n"),
        Err(CsvError::Header)
    );
    let h = format!("{CSV_HEADER}\n");
    for (body, line) in [
        ("surface,1,2,3,4,5,6,7,8\n", 2),
        ("surface,0,0,0,1,2,3,4,5,6\nbody,1,2,,4,5,6,7,8,9,10\n", 3),
        ("surface,-1,0,0,1,2,3,4,5,6\n", 2),
        ("surface,0,0,,1,2,3,4,5,6\n", 2),
        ("viscous,0,0,7,1,2,3,4,5,6\n", 2),
        ("body,0,0,7,1,2,3,4,5,6\n", 2),
        ("couple,0,0,7,1,2,3,4,5,6\n", 2),
        ("couple,0,0,,1,2,3,4,5\n", 2),
        ("wing,0,0,0,1,2,3,4,5,6\n", 2),
        ("body,0,0,,1,2,x,4,5,6\n", 2),
    ] {
        assert_eq!(
            read_csv(&format!("{h}{body}")),
            Err(CsvError::Line { line }),
            "{body}"
        );
    }
    assert_eq!(
        CsvError::Line { line: 4 }.to_string(),
        "line 4: expected a kind (surface, viscous, body or couple), two indices, a vortex index for a \
         surface load only, and six numbers, separated by commas"
    );
    assert_eq!(
        CsvError::Header.to_string(),
        "the first line is not \"kind,surface_or_body,strip_or_segment,vortex,x,y,z,fx,fy,fz\""
    );
}

fn number() -> impl Strategy<Value = f64> {
    prop_oneof![
        any::<f64>().prop_filter("finite", |x| x.is_finite()),
        Just(0.0),
        Just(-0.0),
        Just(f64::MIN_POSITIVE / 3.0),
        Just(-5e-324),
        Just(f64::MAX),
    ]
}

fn load() -> impl Strategy<Value = Load> {
    (
        0u8..4,
        any::<u32>(),
        any::<u32>(),
        any::<u32>(),
        [number(), number(), number(), number(), number(), number()],
    )
        .prop_map(|(kind, a, b, c, v)| {
            let (point, force) = (Vec3::new(v[0], v[1], v[2]), Vec3::new(v[3], v[4], v[5]));
            let (a, b) = (a as usize, b as usize);
            match kind {
                0 => Load::Surface(ElementLoad {
                    surface: a,
                    strip: b,
                    vortex: c as usize,
                    point,
                    force,
                }),
                1 => Load::Viscous(ViscousLoad {
                    surface: a,
                    strip: b,
                    point,
                    force,
                }),
                2 => Load::Body(BodyLoad {
                    body: a,
                    segment: b,
                    point,
                    force,
                }),
                _ => Load::Couple(CoupleLoad {
                    surface: a,
                    strip: b,
                    point,
                    moment: force,
                }),
            }
        })
}

proptest! {
    #[test]
    fn random_loads_round_trip(loads in proptest::collection::vec(load(), 0..40)) {
        let back = read_csv(&write_csv(&loads)).unwrap();
        prop_assert_eq!(bits(&back), bits(&loads));
    }
}
