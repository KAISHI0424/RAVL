//! T1306: `Mesh::from_avl` refuses a file past AVL's strip (`NSMAX`),
//! vortex (`NVMAX`) and surface (`NFMAX`) limits wherever the loader
//! stops, with the loader's message word for word: on every file of the
//! recorded `nsmax`, `nvmax` and `nfmax` scenarios (AVL's logs beside
//! them), parsed without the loader's checks. A file the loader takes
//! (at a limit, or past one AVL only warns about) passes
//! `check_array_limits` and builds. T1310: MAKESURF's coinciding-sections
//! stop gives the loader's error too, and the first stop in file order
//! wins as in the loader.

use volar_geom::input::{check_array_limits, load_avl_bytes};
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl_in;
use volar_testdata::workspace_root;

/// (files the loader refuses, files it takes) in the scenario folder.
fn check(scenario: &str) -> (usize, usize) {
    let dir = workspace_root()
        .join("tests/data/avl-quirks")
        .join(scenario);
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "avl"))
        .collect();
    paths.sort();
    let (mut refused, mut taken) = (0, 0);
    for p in &paths {
        let name = p.file_name().unwrap().to_str().unwrap();
        let bytes = std::fs::read(p).unwrap();
        let text = String::from_utf8(bytes.clone()).unwrap();
        let loaded = load_avl_bytes(&bytes, &dir);
        let parsed = parse_avl_in(&text, &dir);
        match loaded {
            Err(l) => {
                refused += 1;
                // Every stop in these scenarios is a limit the parser
                // itself does not check.
                let Ok(f) = parsed else {
                    panic!("{name}: the plain parser refuses it too");
                };
                let e = check_array_limits(&f).expect_err(name);
                assert_eq!((e.line, &e.message), (l.line, &l.message), "{name}");
                let m = Mesh::from_avl(&f, &dir, false).expect_err(name);
                assert_eq!(m.0, l.message, "{name}");
            }
            Ok(_) => {
                taken += 1;
                let f = parsed.unwrap();
                assert!(check_array_limits(&f).is_ok(), "{name}");
                assert!(Mesh::from_avl(&f, &dir, false).is_ok(), "{name}");
            }
        }
    }
    (refused, taken)
}

#[test]
fn the_strip_limit_scenarios() {
    assert_eq!(check("nsmax"), (3, 5));
}

#[test]
fn the_vortex_limit_scenarios() {
    assert_eq!(check("nvmax"), (7, 10));
}

#[test]
fn the_surface_limit_scenarios() {
    assert_eq!(check("nfmax"), (8, 6));
}

// T1310: MAKESURF's coinciding-sections stop, in file order with the
// limits above.

const HEAD: &str = "T\n0\n0 0 0\n1 1 1\n0 0 0\n";

/// A surface with sections at `ys`, its `Nchord Cspace [Nspan Sspace]`
/// line `p`, and `designs` new design variables on its first section.
fn surface(name: &str, p: &str, ys: &[f64], designs: std::ops::Range<usize>) -> String {
    let mut s = format!("SURFACE\n{name}\n{p}\n");
    for (i, y) in ys.iter().enumerate() {
        s += &format!("SECTION\n0 {y} 0 1 0\n");
        if i == 0 {
            for k in designs.clone() {
                s += &format!("DESIGN\nd{k:02} 1.0\n");
            }
        }
    }
    s
}

/// The loader's error, which `check_array_limits` and `Mesh::from_avl`
/// must both give for the parsed text.
fn same_stop(text: &str) -> String {
    let dir = std::path::Path::new(".");
    let l = load_avl_bytes(text.as_bytes(), dir).unwrap_err();
    let f = volar_io::avl::parse_avl(text).unwrap();
    let e = check_array_limits(&f).unwrap_err();
    assert_eq!((e.line, &e.message), (l.line, &l.message));
    assert_eq!(Mesh::from_avl(&f, dir, false).unwrap_err().0, l.message);
    l.message
}

#[test]
fn the_spanwise_stop_gives_the_loaders_error() {
    let text = format!(
        "{HEAD}{}{}{}",
        surface("Ok", "4 1 8 1", &[0.0, 1.0, 2.0], 0..0),
        surface("Bad", "4 1 1 0", &[0.0, 1.0, 2.0], 0..0),
        surface("Worse", "4 1 1 0", &[0.0, 1.0, 2.0, 3.0], 0..0),
    );
    assert_eq!(
        same_stop(&text),
        "surface 'Bad': Nspanwise 1 is too few for its sections; AVL 3.52 prints \
         \"*** Cannot adjust spanwise spacing at section  2, on surface Bad *** Insufficient \
         number of spanwise vortices to work with\" and stops"
    );
    // Without the bad surfaces the file builds.
    let ok = format!("{HEAD}{}", surface("Ok", "4 1 8 1", &[0.0, 1.0, 2.0], 0..0));
    let f = volar_io::avl::parse_avl(&ok).unwrap();
    assert!(check_array_limits(&f).is_ok());
    assert!(Mesh::from_avl(&f, std::path::Path::new("."), false).is_ok());
}

#[test]
fn the_first_stop_in_file_order_wins() {
    let over = volar_geom::input::NGMAX + 1;
    // The spanwise stop on the first surface comes before the design
    // limit on the second.
    let text = format!(
        "{HEAD}{}{}",
        surface("Bad", "4 1 1 0", &[0.0, 1.0, 2.0], 0..0),
        surface("Many", "4 1 8 1", &[0.0, 1.0, 2.0], 0..over),
    );
    assert!(same_stop(&text).starts_with("surface 'Bad': Nspanwise 1"));
    // The other way round: the design limit first.
    let text = format!(
        "{HEAD}{}{}",
        surface("Many", "4 1 8 1", &[0.0, 1.0, 2.0], 0..over),
        surface("Bad", "4 1 1 0", &[0.0, 1.0, 2.0], 0..0),
    );
    assert!(same_stop(&text).starts_with(&format!(
        "surface 'Many': the file has declared {over} design variables"
    )));
    // On one surface the spanwise stop is checked first, as the loader
    // does.
    let text = format!(
        "{HEAD}{}",
        surface("Both", "4 1 1 0", &[0.0, 1.0, 2.0], 0..over)
    );
    assert!(same_stop(&text).starts_with("surface 'Both': Nspanwise 1"));
}
