//! T1306: `Mesh::from_avl` refuses a file past AVL's strip (`NSMAX`),
//! vortex (`NVMAX`) and surface (`NFMAX`) limits wherever the loader
//! stops, with the loader's message word for word: on every file of the
//! recorded `nsmax`, `nvmax` and `nfmax` scenarios (AVL's logs beside
//! them), parsed without the loader's checks. A file the loader takes
//! (at a limit, or past one AVL only warns about) passes
//! `check_array_limits` and builds.

use ravl_geom::input::{check_array_limits, load_avl_bytes};
use ravl_geom::mesh::Mesh;
use ravl_io::avl::parse_avl_in;
use ravl_testdata::workspace_root;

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
