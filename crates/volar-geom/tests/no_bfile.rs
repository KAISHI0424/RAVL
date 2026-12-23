//! T238: `volar check` warns about a body without a usable `BFILE`. AVL 3.52
//! builds it with all its nodes at one point; with strips in the file its
//! zero-length segments make the whole solution NaN, without strips it just
//! gives no forces. The `no-bfile` scenarios and four older ones (log
//! `no-bfile.txt`: AVL's body count after LOAD and its CLtot after OPER, X)
//! decide which warning each file must get.

use std::collections::BTreeMap;

use volar_geom::input::{load_avl_bytes, shapeless_body_warnings};
use volar_io::avl::read_body_shapes;
use volar_testdata::workspace_root;

const NAN_TEXT: &str = "and its zero-length segments make AVL's whole solution NaN";
const NO_FORCE_TEXT: &str = "so it gives no forces";

#[test]
fn warnings_follow_avls_cltot() {
    let root = workspace_root().join("tests/data/avl-quirks");
    let log = std::fs::read_to_string(root.join("no-bfile.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut runs: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for l in log.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = l.split_whitespace().collect();
        let e = runs.entry(f[0].to_string()).or_default();
        match f[1] {
            "bodies" => e.0 = f[2].parse().unwrap(),
            "CLtot" => e.1 = f[2].to_string(),
            _ => panic!("{l}"),
        }
    }
    assert_eq!(runs.len(), 13);
    let (mut nan_files, mut quiet_files, mut no_force) = (0, 0, 0);
    for (name, (nbody, cltot)) in &runs {
        let path = root.join("no-bfile").join(format!("{name}.avl"));
        let dir = path.parent().unwrap();
        let file = load_avl_bytes(&std::fs::read(&path).unwrap(), dir).unwrap();
        let shapes = read_body_shapes(&file, dir);
        let ws = shapeless_body_warnings(&file, &shapes);
        // AVL's body count: kept bodies plus images.
        let kept: usize = file
            .bodies
            .iter()
            .zip(&shapes)
            .filter(|(_, s)| s.is_kept())
            .map(|(b, _)| 1 + usize::from(b.y_duplicate.is_some()))
            .sum();
        assert_eq!(kept, *nbody, "{name}");
        // Each warning is in the file's warnings, on its body's line.
        for w in &ws {
            assert!(file.warnings.contains(w), "{name}");
            assert!(
                file.bodies.iter().any(|b| b.line == w.line && b.line > 0),
                "{name}"
            );
        }
        if cltot == "NaN" {
            assert!(!ws.is_empty(), "{name}");
            assert!(
                ws.iter().all(|w| w.message.ends_with(NAN_TEXT)),
                "{name}: {ws:?}"
            );
            nan_files += 1;
        } else {
            cltot.parse::<f64>().unwrap();
            assert!(
                ws.iter().all(|w| w.message.ends_with(NO_FORCE_TEXT)),
                "{name}: {ws:?}"
            );
            no_force += ws.len();
            quiet_files += usize::from(ws.is_empty());
        }
    }
    assert_eq!((nan_files, quiet_files, no_force), (7, 2, 4));
}

#[test]
fn warning_text_and_line() {
    let dir = workspace_root().join("tests/data/avl-quirks/no-bfile");
    let read = |n: &str| {
        let f = load_avl_bytes(&std::fs::read(dir.join(n)).unwrap(), &dir).unwrap();
        let shapes = read_body_shapes(&f, &dir);
        shapeless_body_warnings(&f, &shapes)
    };
    let ws = read("n04_two_shapeless.avl");
    assert_eq!(ws.len(), 2);
    assert_eq!(ws[0].line, 15);
    assert_eq!(
        ws[0].message,
        "body 'G1' has no usable BFILE: AVL 3.52 builds it with all its nodes at one point, and \
         its zero-length segments make AVL's whole solution NaN"
    );
    assert_eq!(ws[1].line, 18);
    let ws = read("n01_alone_no_surface.avl");
    assert_eq!(
        ws[0].message,
        "body 'Bare' has no usable BFILE: AVL 3.52 builds it with all its nodes at one point, so \
         it gives no forces"
    );
    assert!(read("n07_good_only.avl").is_empty());
    assert!(read("n09_bad_quotes_then_good.avl").is_empty());
}

/// No sample file has a shapeless body.
#[test]
fn no_sample_has_a_shapeless_body() {
    let dir = workspace_root().join("reference/avl-3.52/runs");
    let mut n = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "avl") {
            let f = load_avl_bytes(&std::fs::read(&p).unwrap(), &dir).unwrap();
            assert!(
                shapeless_body_warnings(&f, &read_body_shapes(&f, &dir)).is_empty(),
                "{}",
                p.display()
            );
            n += 1;
        }
    }
    assert_eq!(n, 55);
}
