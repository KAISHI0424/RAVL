//! T647: scale a case's solids by a number or by the `.mass` file's `Lunit`.
//!
//! Powers of two scale every coordinate bit for bit (and back), with the
//! volume and area scaled exactly by k^3 and k^2; each unit factor is exact;
//! every sample `.mass` gives its exact metres per unit; error texts are
//! exact.

use std::path::Path;

use volar_geom::input::load_avl_bytes;
use volar_geom::solids::{
    CaseSolids, ScaleError, case_solids, lunit_metres, mass_file_metres, metres_per_unit,
    solid_info,
};
use volar_io::mass::parse_mass;
use volar_testdata::runs_dir;

fn sample_solids(name: &str) -> CaseSolids {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let file = load_avl_bytes(&bytes, &dir).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    case_solids(&file, &dir, latin1, 12).unwrap()
}

/// Samples with surfaces and bodies meshed (bd has a body, b737 a wing
/// with thickness and images).
const SAMPLES: [&str; 4] = ["bd.avl", "b737.avl", "supra.avl", "allegro.avl"];

#[test]
fn unit_factors_are_exact() {
    assert_eq!(metres_per_unit("m"), Some(1.0));
    assert_eq!(metres_per_unit("cm"), Some(0.01));
    assert_eq!(metres_per_unit("mm"), Some(0.001));
    assert_eq!(metres_per_unit("ft"), Some(0.3048));
    assert_eq!(metres_per_unit("in"), Some(0.0254));
    for bad in [
        "", "M", "Ft", "IN", "meters", "m ", " m", "km", "yd", "Lunit",
    ] {
        assert_eq!(metres_per_unit(bad), None, "{bad:?}");
    }
}

#[test]
fn every_sample_mass_file() {
    let dir = runs_dir();
    let expect = [
        ("allegro.mass", 0.0254_f64),
        ("b737.mass", 0.3048),
        ("bd.mass", 0.0254),
        ("bd2.mass", 0.0254),
        ("bdc.mass", 0.0254),
        ("plane.mass", 0.3048),
        ("supergee.mass", 0.0254),
        ("supra.mass", 0.0254),
        ("supra0.mass", 0.0254),
        ("suprad.mass", 0.0254),
    ];
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".mass"))
        .collect();
    names.sort();
    let listed: Vec<&str> = expect.iter().map(|e| e.0).collect();
    assert_eq!(names, listed, "the sample .mass files changed");
    for (name, metres) in expect {
        let got = mass_file_metres(&dir.join(name)).unwrap();
        assert_eq!(got.to_bits(), metres.to_bits(), "{name}");
    }
}

#[test]
fn lunit_values_times_units() {
    let cases = [
        ("Lunit = 2 in\n", 2.0_f64 * 0.0254),
        ("Lunit = 0.5 ft\n", 0.5 * 0.3048),
        ("Lunit = 1 m\n", 1.0),
        ("Lunit = 3 cm\n", 3.0 * 0.01),
        ("Lunit = 25.4 mm\n", 25.4 * 0.001),
        ("Lunit = 1e-3 m\n", 1e-3),
        ("Lunit = 1.0e3 mm\n", 1.0e3 * 0.001),
        ("Lunit=4 in\n", 4.0 * 0.0254),
        ("Lunit = 0.0254 m\nMunit = 1 kg\n", 0.0254),
    ];
    for (text, metres) in cases {
        let got = lunit_metres(&parse_mass(text), "x.mass").unwrap();
        assert_eq!(got.to_bits(), metres.to_bits(), "{text:?}");
    }
}

#[test]
fn lunit_errors_are_exact() {
    let cases: [(&str, &str); 7] = [
        (
            "Munit = 1 kg\n",
            "x.mass: Lunit names no length unit (write it like `Lunit = 0.0254 m`)",
        ),
        (
            "Lunit = 0.0254\n",
            "x.mass: Lunit names no length unit (write it like `Lunit = 0.0254 m`)",
        ),
        (
            "Lunit = 1 furlong\n",
            "x.mass: unknown Lunit unit \"furlong\" (known units: m, cm, mm, ft, in)",
        ),
        (
            "Lunit = 1 M\n",
            "x.mass: unknown Lunit unit \"M\" (known units: m, cm, mm, ft, in)",
        ),
        (
            "Lunit = 1 m ! metres\n",
            "x.mass: unknown Lunit unit \"m ! metres\" (known units: m, cm, mm, ft, in)",
        ),
        (
            "Lunit = 0 m\n",
            "the scale factor must be a positive number, not 0",
        ),
        (
            "Lunit = -2 in\n",
            "the scale factor must be a positive number, not -0.0508",
        ),
    ];
    for (text, message) in cases {
        let e = lunit_metres(&parse_mass(text), "x.mass").unwrap_err();
        assert_eq!(e.to_string(), message, "{text:?}");
    }
}

#[test]
fn a_missing_mass_file() {
    let path = runs_dir().join("no-such-file.mass");
    let os = std::fs::read(&path).unwrap_err().to_string();
    let e = mass_file_metres(&path).unwrap_err();
    assert_eq!(
        e,
        ScaleError::MassUnreadable {
            path: path.display().to_string(),
            message: os.clone(),
        }
    );
    assert_eq!(
        e.to_string(),
        format!("cannot read the mass file {}: {os}", path.display())
    );
    // A folder is not a mass file either.
    let e = mass_file_metres(Path::new(&runs_dir())).unwrap_err();
    assert!(matches!(e, ScaleError::MassUnreadable { .. }), "{e:?}");
}

#[test]
fn bad_factors_are_refused() {
    let c = sample_solids("bd.avl");
    for (k, text) in [
        (0.0, "0"),
        (-0.0, "-0"),
        (-1.0, "-1"),
        (f64::NAN, "NaN"),
        (f64::INFINITY, "inf"),
        (f64::NEG_INFINITY, "-inf"),
    ] {
        let e = c.scaled(k).unwrap_err();
        assert!(matches!(e, ScaleError::BadFactor(_)));
        assert_eq!(
            e.to_string(),
            format!("the scale factor must be a positive number, not {text}")
        );
    }
}

#[test]
fn powers_of_two_scale_bit_for_bit() {
    for name in SAMPLES {
        let c = sample_solids(name);
        assert!(!c.solids.is_empty(), "{name}");
        let infos: Vec<_> = c.solids.iter().map(|s| solid_info(&s.triangles)).collect();
        for e in -12..=12 {
            let k = 2f64.powi(e);
            let s = c.scaled(k).unwrap();
            assert_eq!(s.skipped, c.skipped, "{name}");
            assert_eq!(s.solids.len(), c.solids.len());
            for ((a, b), info) in c.solids.iter().zip(&s.solids).zip(&infos) {
                assert_eq!(a.name, b.name);
                assert_eq!(a.kind, b.kind);
                assert_eq!(a.triangles.len(), b.triangles.len());
                for (ta, tb) in a.triangles.iter().zip(&b.triangles) {
                    for (pa, pb) in ta.vertices.iter().zip(&tb.vertices) {
                        for (x, y) in pa.iter().zip(pb) {
                            assert_eq!((x * k).to_bits(), y.to_bits(), "{name} 2^{e}");
                        }
                    }
                }
                let si = solid_info(&b.triangles);
                assert_eq!(si.triangles, info.triangles);
                assert_eq!(si.volume.to_bits(), (info.volume * k * k * k).to_bits());
                assert_eq!(si.area.to_bits(), (info.area * k * k).to_bits());
                let [lo, hi] = info.bounds.unwrap();
                let [slo, shi] = si.bounds.unwrap();
                for i in 0..3 {
                    assert_eq!(slo[i], lo[i] * k);
                    assert_eq!(shi[i], hi[i] * k);
                }
            }
            // And back.
            assert_eq!(s.scaled(1.0 / k).unwrap(), c, "{name} 2^{e}");
        }
    }
}

#[test]
fn unit_scales_keep_shapes() {
    for name in SAMPLES {
        let c = sample_solids(name);
        assert_eq!(c.scaled(1.0).unwrap(), c);
        for k in [0.0254, 0.3048, 0.01, 0.001, 3.0] {
            let s = c.scaled(k).unwrap();
            for (a, b) in c.solids.iter().zip(&s.solids) {
                for (ta, tb) in a.triangles.iter().zip(&b.triangles) {
                    for (pa, pb) in ta.vertices.iter().zip(&tb.vertices) {
                        for (x, y) in pa.iter().zip(pb) {
                            assert_eq!((x * k).to_bits(), y.to_bits());
                        }
                    }
                }
                let ia = solid_info(&a.triangles);
                let ib = solid_info(&b.triangles);
                let v = ia.volume * k * k * k;
                assert!((ib.volume - v).abs() <= 1e-12 * v.abs(), "{name} {k}");
                let ar = ia.area * k * k;
                assert!((ib.area - ar).abs() <= 1e-12 * ar, "{name} {k}");
            }
            // Still writes as ASCII STL.
            assert!(s.ascii_stl().is_ok());
        }
    }
}
