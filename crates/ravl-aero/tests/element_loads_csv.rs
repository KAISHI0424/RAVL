//! T987: the element-load CSV for the FEM export. b737's loads round-trip
//! bit for bit; the header and a line are exact; bad input gives the
//! exact error; a property test round-trips random loads including signed
//! zeros, subnormals and extreme values.

mod common;

use common::load_case;
use proptest::prelude::*;
use ravl_aero::loads::{CSV_HEADER, CsvError, ElementLoad, element_loads, read_csv, write_csv};
use ravl_aero::{OperatingPoint, Prepared};
use ravl_geom::Vec3;

fn bits(l: &[ElementLoad]) -> Vec<(usize, usize, usize, [u64; 6])> {
    l.iter()
        .map(|l| {
            let (p, f) = (l.point, l.force);
            (
                l.surface,
                l.strip,
                l.vortex,
                [p.x, p.y, p.z, f.x, f.y, f.z].map(f64::to_bits),
            )
        })
        .collect()
}

#[test]
fn b737_loads_round_trip() {
    let (case, mesh) = load_case("b737");
    let h = &case.avl.header;
    let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let point = OperatingPoint {
        alpha: 0.06,
        beta: 0.02,
        wrot: Vec3::new(0.0, 0.01, 0.0),
        delcon: vec![0.5; mesh.n_controls],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: h.cdp_used(),
    };
    let loads = element_loads(&mesh, &prep.vortex_forces(&mesh, &point, &[]).unwrap());
    let text = write_csv(&loads);
    assert!(text.starts_with("surface,strip,vortex,x,y,z,fx,fy,fz\n"));
    assert_eq!(text.lines().count(), loads.len() + 1);
    assert!(text.ends_with('\n'));
    assert_eq!(bits(&read_csv(&text).unwrap()), bits(&loads));
}

#[test]
fn exact_line_and_errors() {
    let l = ElementLoad {
        surface: 2,
        strip: 17,
        vortex: 301,
        point: Vec3::new(1.5, -0.0, 1e-300),
        force: Vec3::new(0.1, -2.0, 5e-324),
    };
    assert_eq!(
        write_csv(&[l]),
        format!("{CSV_HEADER}\n2,17,301,1.5,-0.0,1e-300,0.1,-2.0,5e-324\n")
    );
    assert_eq!(write_csv(&[]), format!("{CSV_HEADER}\n"));
    assert_eq!(read_csv(""), Err(CsvError::Header));
    assert_eq!(read_csv("surface,strip\n"), Err(CsvError::Header));
    let h = format!("{CSV_HEADER}\n");
    for (body, line) in [
        ("1,2,3,4,5,6,7,8\n", 2),
        ("0,0,0,1,2,3,4,5,6\n1,2,3,4,5,6,7,8,9,10\n", 3),
        ("-1,0,0,1,2,3,4,5,6\n", 2),
        ("0,0,0,1,2,x,4,5,6\n", 2),
        ("0,0,0,1,2,3,4,5,\n", 2),
    ] {
        assert_eq!(
            read_csv(&format!("{h}{body}")),
            Err(CsvError::Line { line }),
            "{body}"
        );
    }
    assert_eq!(
        CsvError::Line { line: 4 }.to_string(),
        "line 4: expected three indices and six numbers separated by commas"
    );
    assert_eq!(
        CsvError::Header.to_string(),
        "the first line is not \"surface,strip,vortex,x,y,z,fx,fy,fz\""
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

fn load() -> impl Strategy<Value = ElementLoad> {
    (
        any::<u32>(),
        any::<u32>(),
        any::<u32>(),
        [number(), number(), number(), number(), number(), number()],
    )
        .prop_map(|(a, b, c, v)| ElementLoad {
            surface: a as usize,
            strip: b as usize,
            vortex: c as usize,
            point: Vec3::new(v[0], v[1], v[2]),
            force: Vec3::new(v[3], v[4], v[5]),
        })
}

proptest! {
    #[test]
    fn random_loads_round_trip(loads in proptest::collection::vec(load(), 0..40)) {
        let back = read_csv(&write_csv(&loads)).unwrap();
        prop_assert_eq!(bits(&back), bits(&loads));
    }
}
