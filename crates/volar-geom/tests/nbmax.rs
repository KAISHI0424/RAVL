//! T248: AVL's 20-body arrays (`NBMAX`). Every `nbmax` scenario file was
//! loaded and run (`OPER`, `X`) by the reference AVL (log `nbmax.txt`):
//!
//! - a `YDUPLICATE` body image that would be body 21 stops AVL in BDUPL
//!   ("Body array overflow"), whatever keyword closes the body;
//! - INPUT keeps a body past 20 (built over body 20's slot), AVL loads the
//!   file and then crashes when it runs a case;
//! - a body AVL drops (a shape file with 2 points or fewer) doesn't count.
//!
//! VOLAR refuses where AVL stops, quoting it, and otherwise its body count
//! (images included) is AVL's, with one warning exactly when it is over 20,
//! which is exactly when AVL's run crashed.

use volar_geom::input::load_avl_bytes;
use volar_io::avl::{BODY_LIMIT, bdupl_body_overflow_message};
use volar_testdata::workspace_root;

const OVER: &str = "-body arrays: AVL 3.52 builds it over body 20 and crashes when it runs a case";

#[test]
fn body_limit_like_avl() {
    let root = workspace_root().join("tests/data/avl-quirks");
    let dir = root.join("nbmax");
    let log = std::fs::read_to_string(root.join("nbmax.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "avl"))
        .map(|p| p.file_stem().unwrap().to_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names.len(), 12);
    let (mut stops, mut crashed, mut ran) = (0, 0, 0);
    for name in &names {
        let field = |key: &str| {
            log.lines()
                .find_map(|l| l.strip_prefix(&format!("{name} {key}")))
                .map(str::trim)
        };
        let got = load_avl_bytes(
            &std::fs::read(dir.join(format!("{name}.avl"))).unwrap(),
            &dir,
        );
        if let Some(msg) = field("say") {
            assert_eq!(msg, bdupl_body_overflow_message(), "{name}");
            assert_eq!(field("bodies"), None, "{name}");
            let e = got.expect_err(name);
            assert!(
                e.message.ends_with(&format!("\"{msg}\" and stops")),
                "{name}: {}",
                e.message
            );
            stops += 1;
            continue;
        }
        let file = got.unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let images = file
            .bodies
            .iter()
            .filter(|b| b.y_duplicate.is_some())
            .count();
        let n = file.bodies.len() + images;
        assert_eq!(field("bodies"), Some(n.to_string().as_str()), "{name}");
        let warned = file
            .warnings
            .iter()
            .filter(|w| w.message.contains(OVER))
            .count();
        let avl_crashed = field("run crashed").is_some();
        assert_eq!(avl_crashed, n > BODY_LIMIT, "{name}");
        assert_eq!(warned, usize::from(n > BODY_LIMIT), "{name}");
        if avl_crashed {
            crashed += 1;
        } else {
            assert!(field("CLtot").is_some(), "{name}");
            ran += 1;
        }
    }
    assert_eq!((stops, crashed, ran), (3, 6, 3));
}

#[test]
fn texts_and_lines() {
    let dir = workspace_root().join("tests/data/avl-quirks/nbmax");
    let read = |n: &str| load_avl_bytes(&std::fs::read(dir.join(n)).unwrap(), &dir);
    assert_eq!(
        bdupl_body_overflow_message(),
        "BDUPL: Body array overflow. Increase NBMAX currently           20"
    );
    // Body 20 has an image, closed by the end of the file (line 194).
    let e = read("g03_19_then_ydup.avl").unwrap_err();
    assert_eq!((e.line, e.column), (194, 1));
    assert_eq!(
        e.message,
        format!(
            "body 'B20': its YDUPLICATE image would be body 21, over AVL's limit of 20 bodies; \
             AVL 3.52 prints \"{}\" and stops",
            "BDUPL: Body array overflow. Increase NBMAX currently           20"
        )
    );
    // Closed by a SURFACE keyword: refused on that line.
    let src = std::fs::read_to_string(dir.join("g12_19_then_ydup_then_surface.avl")).unwrap();
    let surface_line = src.lines().position(|l| l == "SURFACE").unwrap() + 1;
    let e = read("g12_19_then_ydup_then_surface.avl").unwrap_err();
    assert_eq!(e.line, surface_line);
    // The warning sits on body 21's Nbody line; after 10 imaged bodies the
    // 11th from the file is body 21.
    let f = read("g09_ydup_then_21.avl").unwrap();
    let w: Vec<_> = f
        .warnings
        .iter()
        .filter(|w| w.message.contains(OVER))
        .collect();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].line, f.bodies[10].line);
    assert_eq!(
        w[0].message,
        "body 'B11' is body 21, past AVL's 20-body arrays: AVL 3.52 builds it over body 20 \
         and crashes when it runs a case"
    );
    // A dropped body doesn't count: B22 is body 21.
    let f = read("g10_20_dropped_then_one.avl").unwrap();
    let w: Vec<_> = f
        .warnings
        .iter()
        .filter(|w| w.message.contains(OVER))
        .collect();
    assert_eq!(w.len(), 1);
    assert!(
        w[0].message.starts_with("body 'B22' is body 21,"),
        "{}",
        w[0].message
    );
}

/// No sample comes near the body limit.
#[test]
fn samples_are_within_the_limit() {
    let dir = workspace_root().join("reference/avl-3.52/runs");
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "avl") {
            let f = load_avl_bytes(&std::fs::read(&p).unwrap(), &dir).unwrap();
            assert!(
                !f.warnings.iter().any(|w| w.message.contains(OVER)),
                "{}",
                p.display()
            );
        }
    }
}
