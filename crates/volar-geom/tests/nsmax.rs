//! T241: AVL's 500-strip arrays (`NSMAX`). Every `nsmax` and `strips500`
//! scenario file was loaded by the reference AVL (logs `nsmax.txt`,
//! `strips500.txt`): where AVL stops in SDUPL ("Strip array overflow"),
//! VOLAR refuses the file quoting it; where AVL loads it, VOLAR's strip count
//! (images included) is AVL's, and VOLAR warns exactly when that count is
//! over 500 (AVL's MAKESURF then writes past its arrays without a check).

use volar_geom::input::{NSMAX, load_avl_bytes, sdupl_strip_overflow_message};
use volar_geom::strips::surface_strips;
use volar_testdata::workspace_root;

const OVER: &str = "-strip arrays: AVL 3.52 builds them past its arrays without a check";

#[test]
fn strip_limit_like_avl() {
    let root = workspace_root().join("tests/data/avl-quirks");
    let (mut stops, mut warned, mut fine) = (0, 0, 0);
    for folder in ["nsmax", "strips500"] {
        let dir = root.join(folder);
        let log = std::fs::read_to_string(root.join(format!("{folder}.txt")))
            .unwrap()
            .replace("\r\n", "\n");
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "avl"))
            .map(|p| p.file_stem().unwrap().to_str().unwrap().to_string())
            .collect();
        names.sort();
        for name in &names {
            let said: Vec<&str> = log
                .lines()
                .filter_map(|l| l.strip_prefix(&format!("{name} say ")))
                .collect();
            let strips: Option<usize> = log
                .lines()
                .find_map(|l| l.strip_prefix(&format!("{name} strips ")))
                .map(|n| n.parse().unwrap());
            let got = load_avl_bytes(
                &std::fs::read(dir.join(format!("{name}.avl"))).unwrap(),
                &dir,
            );
            if said.iter().any(|s| s.starts_with("SDUPL")) {
                assert_eq!(strips, None, "{name}");
                let e = got.expect_err(name);
                assert_eq!(
                    said.last().copied(),
                    Some(sdupl_strip_overflow_message().as_str())
                );
                assert!(
                    e.message
                        .ends_with(&format!("\"{}\" and stops", sdupl_strip_overflow_message())),
                    "{name}: {}",
                    e.message
                );
                stops += 1;
                continue;
            }
            let file = got.unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let n: usize = file
                .surfaces
                .iter()
                .map(|s| {
                    let n = surface_strips(s).unwrap().len();
                    if s.y_duplicate.is_some() { 2 * n } else { n }
                })
                .sum();
            assert_eq!(Some(n), strips, "{name}");
            let over: Vec<_> = file
                .warnings
                .iter()
                .filter(|w| w.message.contains(OVER))
                .collect();
            if n > NSMAX {
                assert_eq!(over.len(), 1, "{name}");
                warned += 1;
            } else {
                assert!(over.is_empty(), "{name}");
                fine += 1;
            }
        }
    }
    assert_eq!((stops, warned, fine), (4, 3, 14));
}

#[test]
fn texts_and_lines() {
    let dir = workspace_root().join("tests/data/avl-quirks/nsmax");
    let read = |n: &str| load_avl_bytes(&std::fs::read(dir.join(n)).unwrap(), &dir);
    assert_eq!(
        sdupl_strip_overflow_message(),
        "SDUPL: Strip array overflow. Increase NSMAX currently          500"
    );
    let e = read("a04_second_ydup_over.avl").unwrap_err();
    assert_eq!((e.line, e.column), (15, 1));
    assert_eq!(
        e.message,
        "surface 'Tail': its YDUPLICATE image would bring the strips to 502, over AVL's limit of \
         500; AVL 3.52 prints \"SDUPL: Strip array overflow. Increase NSMAX currently          \
         500\" and stops"
    );
    // Already past the limit, any image stops AVL.
    let e = read("a06_over_then_ydup.avl").unwrap_err();
    assert!(
        e.message.contains("bring the strips to 602"),
        "{}",
        e.message
    );
    let f = read("a05_two_surfaces_501.avl").unwrap();
    let w: Vec<_> = f
        .warnings
        .iter()
        .filter(|w| w.message.contains(OVER))
        .collect();
    assert_eq!(w[0].line, 15);
    assert_eq!(
        w[0].message,
        "surface 'Tail' brings the strips to 501, over AVL's 500-strip arrays: AVL 3.52 builds \
         them past its arrays without a check, so its results for this file can't be trusted"
    );
}

/// No sample comes near the limit's messages.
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
