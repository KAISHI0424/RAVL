//! T250: AVL's 500 body-node arrays over all bodies (`NLMAX`). Every `nlmax`
//! scenario file was loaded and run by the reference AVL (log `nlmax.txt`).
//! MAKEBODY adds `NVB` nodes per body (`Nbody` cut to 101) and stops when
//! they would go past 500; BDUPL makes the same check for an image's `NVB`
//! nodes but writes `NVB + 1` (a stray node), so an image can take AVL to 501
//! nodes without a stop. VOLAR refuses where AVL stops, with its count and
//! text, on the line that closes the body, and warns exactly when the stray
//! node goes past the arrays.

use volar_geom::input::load_avl_bytes;
use volar_io::avl::{BODY_NODES_TOTAL_LIMIT, nlmax_overflow_message};
use volar_testdata::workspace_root;

const OVER: &str = "-node arrays: AVL 3.52's BDUPL checks its image's nodes but writes one more";

/// AVL's node count after the file's bodies, as MAKEBODY and BDUPL add them.
fn nodes(file: &volar_io::avl::AvlFile) -> i32 {
    file.bodies
        .iter()
        .map(|b| {
            let nvb = b.n_body.min(101);
            nvb + if b.y_duplicate.is_some() { nvb + 1 } else { 0 }
        })
        .sum()
}

#[test]
fn node_limit_like_avl() {
    let root = workspace_root().join("tests/data/avl-quirks");
    let dir = root.join("nlmax");
    let log = std::fs::read_to_string(root.join("nlmax.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "avl"))
        .map(|p| p.file_stem().unwrap().to_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names.len(), 9);
    let (mut stops, mut warned, mut fine) = (0, 0, 0);
    for name in &names {
        let field = |key: &str| {
            log.lines()
                .find_map(|l| l.strip_prefix(&format!("{name} {key} ")))
        };
        let said: Vec<&str> = log
            .lines()
            .filter_map(|l| l.strip_prefix(&format!("{name} say *** MAKEBODY")))
            .collect();
        let got = load_avl_bytes(
            &std::fs::read(dir.join(format!("{name}.avl"))).unwrap(),
            &dir,
        );
        if let [msg] = said[..] {
            let msg = format!("*** MAKEBODY{msg}");
            let n: i32 = msg.rsplit(' ').next().unwrap().parse().unwrap();
            assert!(n > BODY_NODES_TOTAL_LIMIT);
            assert_eq!(msg, nlmax_overflow_message(n));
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
        assert!(said.is_empty(), "{name}");
        let file = got.unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let images = file
            .bodies
            .iter()
            .filter(|b| b.y_duplicate.is_some())
            .count();
        assert_eq!(
            field("bodies"),
            Some((file.bodies.len() + images).to_string().as_str()),
            "{name}"
        );
        assert!(field("CLtot").is_some(), "{name}");
        let n = nodes(&file);
        let w = file
            .warnings
            .iter()
            .filter(|w| w.message.contains(OVER))
            .count();
        assert_eq!(w, usize::from(n > BODY_NODES_TOTAL_LIMIT), "{name}");
        if n > BODY_NODES_TOTAL_LIMIT {
            warned += 1;
        } else {
            fine += 1;
        }
    }
    assert_eq!((stops, warned, fine), (5, 1, 3));
}

#[test]
fn texts_and_lines() {
    let dir = workspace_root().join("tests/data/avl-quirks/nlmax");
    let read = |n: &str| load_avl_bytes(&std::fs::read(dir.join(n)).unwrap(), &dir);
    assert_eq!(
        nlmax_overflow_message(501),
        "*** MAKEBODY: Array overflow. Increase NLMAX to         501"
    );
    // Closed by the end of the file (its last line, 47).
    let e = read("n02_four_100_then_101.avl").unwrap_err();
    assert_eq!((e.line, e.column), (47, 1));
    assert_eq!(
        e.message,
        format!(
            "body 'B5' would bring AVL's body nodes to 501, over its limit of 500; AVL 3.52 \
             prints \"{}\" and stops",
            nlmax_overflow_message(501)
        )
    );
    // The image's own check: 450 + 60 + 60 = 520 (its stray node is not
    // counted there).
    let e = read("n06_image_check_stop.avl").unwrap_err();
    assert!(
        e.message.starts_with(
            "body 'B5': its YDUPLICATE image would bring AVL's body nodes to 520, over"
        ),
        "{}",
        e.message
    );
    // The stray node: 400 + 50 + 51 = 501, after a check of 400 + 50 + 50.
    let f = read("n05_stray_node_501.avl").unwrap();
    let w: Vec<_> = f
        .warnings
        .iter()
        .filter(|w| w.message.contains(OVER))
        .collect();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].line, f.bodies[4].line);
    assert_eq!(
        w[0].message,
        "body 'B5' brings AVL's body nodes to 501, over its 500-node arrays: AVL 3.52's BDUPL \
         checks its image's nodes but writes one more, past its arrays without a check, so its \
         results for this file can't be trusted"
    );
    // After the stray node, the next body counts from 501.
    let e = read("n08_after_stray_node.avl").unwrap_err();
    assert!(e.message.contains("body nodes to 511,"), "{}", e.message);
    // Nbody 150 counts as 101 (KLMAX), after AVL's KLMAX message.
    let e = read("n07_klmax_capped_501.avl").unwrap_err();
    assert!(e.message.contains("body nodes to 501,"), "{}", e.message);
}

/// The samples' bodies stay well within the limit.
#[test]
fn samples_are_within_the_limit() {
    let dir = workspace_root().join("reference/avl-3.52/runs");
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "avl") {
            let f = load_avl_bytes(&std::fs::read(&p).unwrap(), &dir).unwrap();
            assert!(nodes(&f) <= BODY_NODES_TOTAL_LIMIT, "{}", p.display());
            assert!(!f.warnings.iter().any(|w| w.message.contains(OVER)));
        }
    }
}
