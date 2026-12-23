//! T259: bodies with `Nbody` 0, 1 or negative, with and without
//! `YDUPLICATE`. Every `empty-bodies` scenario file was run through the
//! reference AVL (`LOAD`, `OPER`, `X`; log `empty-bodies.txt`): AVL loads
//! them all, counts the bodies (images included) and gives zero forces, not
//! NaN. Its node slots (`LFRST`, `NL`, `NLNODE`, the stray node an image of
//! an `Nbody` 0 body still writes, none for a negative `Nbody`) are compared
//! with VOLAR's in `build_bodies_port` (probe `input_bodies`).
//!
//! Here: VOLAR loads every file with AVL's body count and gives each such
//! body exactly one warning, which says it has no forces; none of them says
//! AVL's solution is NaN.

use volar_geom::input::{body_layout, empty_body_warnings, load_avl_bytes};
use volar_io::avl::read_body_shapes;
use volar_testdata::workspace_root;

fn dir() -> std::path::PathBuf {
    workspace_root().join("tests/data/avl-quirks/empty-bodies")
}

#[test]
fn bodies_and_warnings_like_avl() {
    let log =
        std::fs::read_to_string(workspace_root().join("tests/data/avl-quirks/empty-bodies.txt"))
            .unwrap()
            .replace("\r\n", "\n");
    let mut names: Vec<String> = std::fs::read_dir(dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "avl"))
        .map(|p| p.file_stem().unwrap().to_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names.len(), 10);
    let mut warned = 0;
    for name in &names {
        let field = |key: &str| {
            log.lines()
                .find_map(|l| l.strip_prefix(&format!("{name} {key} ")))
                .unwrap_or_else(|| panic!("{name} {key}"))
        };
        // AVL's forces are zero, not NaN.
        for key in ["CLtot", "CDtot"] {
            let v: f64 = field(key).parse().unwrap();
            assert_eq!(v, 0.0, "{name} {key}");
        }
        let bytes = std::fs::read(dir().join(format!("{name}.avl"))).unwrap();
        let file = load_avl_bytes(&bytes, &dir()).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let shapes = read_body_shapes(&file, &dir());
        let layout = body_layout(&file, &shapes).unwrap();
        let bodies: usize = field("bodies").parse().unwrap();
        assert_eq!(layout.bodies.len(), bodies, "{name}");
        // One warning per body with Nbody <= 1, on its BODY line; nothing
        // else for these bodies.
        let few: Vec<_> = file.bodies.iter().filter(|b| b.n_body <= 1).collect();
        assert_eq!(few.len(), 1, "{name}");
        let b = few[0];
        let w: Vec<_> = file.warnings.iter().collect();
        assert_eq!(w.len(), 1, "{name}: {w:?}");
        assert_eq!(w[0].line, b.line, "{name}");
        assert!(
            w[0].message.contains(&format!("has Nbody {}", b.n_body)),
            "{name}"
        );
        assert!(w[0].message.contains("so it gives no forces"), "{name}");
        assert!(!w[0].message.contains("NaN"), "{name}");
        // Its built size is zero.
        let built = layout.bodies.iter().find(|x| x.name == b.name).unwrap();
        assert_eq!(
            (built.length, built.surface_area, built.volume),
            (0.0, 0.0, 0.0),
            "{name}"
        );
        assert_eq!(built.n_nodes, usize::from(b.n_body == 1), "{name}");
        warned += 1;
    }
    assert_eq!(warned, 10);
}

#[test]
fn warning_texts() {
    let read = |n: &str| {
        let bytes = std::fs::read(dir().join(n)).unwrap();
        load_avl_bytes(&bytes, &dir()).unwrap()
    };
    let msgs = |n: &str| -> Vec<String> {
        empty_body_warnings(&read(n))
            .into_iter()
            .map(|w| w.message)
            .collect()
    };
    assert_eq!(
        msgs("e10_nbody0_no_bfile_ydup.avl"),
        [
            "body 'Pod' has Nbody 0: AVL 3.52 builds it with no nodes (length, area and volume 0), \
          so it gives no forces (MAKEBODY also writes outside its spacing array there)"
        ]
    );
    assert_eq!(
        msgs("e06_nbody_minus5_ydup.avl"),
        [
            "body 'Pod' has Nbody -5: AVL 3.52 builds it with no nodes (length, area and volume \
          0), so it gives no forces (MAKEBODY also writes outside its spacing array there)"
        ]
    );
    assert_eq!(
        msgs("e08_nbody1_ydup.avl"),
        [
            "body 'Pod' has Nbody 1: AVL 3.52 builds it with one node (length, area and volume 0), \
          so it gives no forces"
        ]
    );
    // A body with 2 or more nodes gets none.
    assert!(
        msgs("e03_nbody0_ydup_after_ydup_body.avl")
            .iter()
            .all(|m| m.starts_with("body 'Empty'"))
    );
}
