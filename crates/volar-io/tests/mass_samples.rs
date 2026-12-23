//! Every AVL sample `.mass` file parses with no skipped lines (AVL 3.52 reports
//! none in its reference logs), `plane.mass` and `b737.mass` give the values AVL
//! reads, and the mass summary matches AVL's printout character for character.

use volar_io::avl::parse_avl;
use volar_io::mass::{Quantity, read_mass_file};
use volar_testdata::{outputs_dir, runs_dir, sample_cases, sample_path};

#[test]
fn every_sample_mass_file_parses_cleanly() {
    let mut names: Vec<_> = std::fs::read_dir(runs_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "mass"))
        .collect();
    names.sort();
    assert_eq!(names.len(), 10, "{names:?}");
    for path in names {
        let f = read_mass_file(&path).unwrap();
        assert!(
            f.warnings.is_empty(),
            "{}: {:?}",
            path.display(),
            f.warnings
        );
        assert!(!f.items.is_empty(), "{}", path.display());
    }
}

#[test]
fn plane_mass() {
    let f = read_mass_file(&sample_path("plane.mass")).unwrap();
    assert_eq!(
        f.length_unit,
        Quantity {
            value: 1.0,
            unit: "ft".into()
        }
    );
    assert_eq!(
        f.mass_unit,
        Quantity {
            value: 1.0,
            unit: "slug".into()
        }
    );
    assert_eq!(
        f.time_unit,
        Quantity {
            value: 1.0,
            unit: "s".into()
        }
    );
    assert_eq!(f.gravity.value, 32.18);
    assert_eq!(f.density.value, 0.002378);
    assert_eq!(f.items.len(), 1);
    let item = &f.items[0];
    assert_eq!(item.mass, 0.1773);
    assert_eq!(item.xyz, [0.02463, 0.0, 0.2239]);
    assert_eq!(item.inertia, [1.350, 0.7509, 2.095, 0.0, 0.0, 0.0]);
}

#[test]
fn b737_mass_applies_multipliers_and_adders() {
    let f = read_mass_file(&sample_path("b737.mass")).unwrap();
    assert_eq!(
        f.length_unit,
        Quantity {
            value: 0.3048,
            unit: "m".into()
        }
    );
    assert_eq!(
        f.mass_unit,
        Quantity {
            value: 0.4535,
            unit: "kg".into()
        }
    );
    assert_eq!(f.gravity.value, 9.81);
    assert_eq!(f.density.value, 0.38);
    let labels: Vec<_> = f
        .items
        .iter()
        .map(|i| i.label.as_deref().unwrap())
        .collect();
    assert_eq!(
        labels,
        [
            "cockpit",
            "wing",
            "fuselage",
            "tailcone",
            "HT",
            "VT",
            "Engines",
            "Main gear",
            "Nose gear",
            "fuel",
            "PAX"
        ]
    );
    // `* 1.25 ...` scales the first nine rows.
    let cockpit = &f.items[0];
    assert_eq!((cockpit.mass, cockpit.xyz), (3750.0, [10.0, 0.0, 6.25]));
    assert_eq!(f.items[1].inertia[0], 8.00e6 * 1.25);
    // `* 1. ...` resets the scale for the fuel.
    assert_eq!((f.items[9].mass, f.items[9].xyz[0]), (38000.0, 58.0));
    // `+ 0. 14.0 ...` shifts the passengers aft by 14.
    assert_eq!((f.items[10].mass, f.items[10].xyz[0]), (38700.0, 66.0));
    // AVL's log: "Mass = 0.1701E+06 Munit".
    let total: f64 = f.items.iter().map(|i| i.mass).sum();
    assert_eq!(total, 170_112.5);
}

/// The lines AVL's `MASSHO` printed after loading `<case>.mass`, if it did.
fn avl_mass_summary(case: &str) -> Option<String> {
    // Git may check the log out with CRLF line ends (Windows); AVL wrote LF.
    let log = std::fs::read_to_string(outputs_dir().join(case).join("avl.log"))
        .unwrap()
        .replace("\r\n", "\n");
    let start = log.find(" Mass distribution read ...\n")?;
    let block = &log[start..];
    let block = &block[block.find('\n').unwrap() + 1..];
    let end = block.find(" - - - -").unwrap();
    Some(block[..end].to_string())
}

#[test]
fn mass_summary_matches_avl_for_every_sample() {
    let mut checked = Vec::new();
    for case in sample_cases() {
        let Some(expected) = avl_mass_summary(&case) else {
            continue;
        };
        let avl = std::fs::read_to_string(sample_path(&format!("{case}.avl"))).unwrap();
        let xyz_ref = parse_avl(&avl).unwrap().header.xyz_ref;
        let mass = read_mass_file(&sample_path(&format!("{case}.mass"))).unwrap();
        assert_eq!(mass.report(xyz_ref), expected, "{case}");
        checked.push(case);
    }
    // Every sample with a .mass file, including the plane.mass acceptance case.
    assert_eq!(
        checked,
        [
            "allegro", "b737", "bd", "bd2", "bdc", "plane", "supergee", "supra", "supra0", "suprad"
        ]
    );
}

#[test]
fn b737_mass_properties() {
    let f = read_mass_file(&sample_path("b737.mass")).unwrap();
    let p = f.properties().unwrap();
    // AVL: "Mass = 0.7715E+05 kg", "C.G. x,y,z = 19.89 0.000 0.3553 m".
    assert!((p.mass - 170_112.5 * 0.4535).abs() < 1e-9);
    assert!((p.cg[0] - 19.89).abs() < 0.005 && (p.cg[2] - 0.3553).abs() < 0.00005);
    let units = f.derived_units();
    assert_eq!(units.inertia.unit, "kg-m^2");
    assert_eq!(units.force.unit, "N");
}
