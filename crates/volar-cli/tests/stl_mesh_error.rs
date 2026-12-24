//! T2569: when `--chord-points` gives a surface an outline that folds,
//! `volar stl` names the surface and writes no file.

use assert_cmd::Command;
use volar_geom::loft::{MeshOptions, WingMeshError};
use volar_geom::outline::OutlineError;
use volar_geom::solids::{WingOptionsError, case_solids};

/// A bent, thin airfoil: AVL's stations give a good outline, and 40 chord
/// points give one whose upper and lower sides cross near the tail (found
/// by a search over random airfoils).
const BENT: &str = "AIRFOIL\n1.0000 0.0000\n0.9600 -0.0540\n0.8500 -0.0445\n0.7300 0.0035\n\
    0.5100 -0.0010\n0.2700 0.1205\n0.1800 0.0260\n0.0000 0.0000\n0.1800 -0.0780\n0.2700 0.0015\n\
    0.5100 -0.1430\n0.7300 -0.0555\n0.8500 -0.1695\n0.9600 -0.1740\n1.0000 0.0000\n";

/// A plain wing, then a tail (with an image) of the bent airfoil from line 30 on.
fn text() -> String {
    let surface = |name: &str, x: i32, shape: &str| {
        let section = |y: i32| format!("SECTION\n{x} {y} 0 1 0\n{shape}");
        format!(
            "SURFACE\n{name}\n4 1.0 6 1.0\nYDUPLICATE\n0\n{}{}",
            section(0),
            section(1)
        )
    };
    format!(
        "bent tail\n0.0\n0 0 0.0\n1. 1. 1.\n0. 0. 0.\n{}{}",
        surface("Main wing", 0, "NACA\n0012\n"),
        surface("Bent tail  ", 5, BENT)
    )
}

#[test]
fn a_folded_outline_names_its_surface() {
    let dir = std::env::temp_dir().join(format!(
        "volar-stl-mesh-error-{}",
        volar_testdata::test_id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("t.avl"), text()).unwrap();
    let line = 1 + text().lines().position(|l| l.starts_with("5 0 0")).unwrap();
    let run = |args: &[&str]| {
        let out = Command::cargo_bin("volar")
            .unwrap()
            .current_dir(&dir)
            .args(["stl", "-q", "t.avl", "-o", "t.stl"])
            .args(args)
            .output()
            .unwrap();
        (out.status.code(), String::from_utf8(out.stderr).unwrap())
    };
    let want = format!("section at line {line}: outline edges 37 and 39 cross");
    assert_eq!(
        run(&["--chord-points", "40"]),
        (
            Some(1),
            format!("volar stl: can't mesh t.avl: surface Bent tail: {want}\n")
        )
    );
    assert!(!dir.join("t.stl").exists(), "no file after an error");
    // Without the tail, or at AVL's own stations, the same file is written.
    for good in [&["--chord-points", "40", "--skip", "bent tail"][..], &[]] {
        let (code, err) = run(good);
        assert_eq!(code, Some(0), "{err}");
        assert!(dir.join("t.stl").exists());
        std::fs::remove_file(dir.join("t.stl")).unwrap();
    }

    // The library's error carries the same facts.
    let file = volar_io::avl::parse_avl(&text()).unwrap();
    let c = case_solids(&file, &dir, false, 24).unwrap();
    assert_eq!(c.solids.len(), 4);
    let options = |chord_points, sharp_te| MeshOptions {
        chord_points,
        sharp_te,
        ..MeshOptions::default()
    };
    let e = c
        .with_wing_options(&file, &dir, &options(Some(40), None))
        .unwrap_err();
    let WingOptionsError::Surface { index, name, error } = &e else {
        panic!("{e:?}");
    };
    assert_eq!((*index, name.trim()), (1, "Bent tail"));
    assert_eq!(
        *error,
        WingMeshError::Outline {
            section: 0,
            line,
            error: OutlineError::SelfIntersecting {
                first: 36,
                second: 38
            }
        }
    );
    // Bad options are about no surface.
    for (o, want) in [
        (options(Some(1), None), WingMeshError::ChordPoints(1)),
        (options(None, Some(-0.5)), WingMeshError::SharpTe(-0.5)),
    ] {
        let e = c.with_wing_options(&file, &dir, &o).unwrap_err();
        assert_eq!(e.to_string(), want.to_string());
        assert_eq!(e, WingOptionsError::Options(want));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
