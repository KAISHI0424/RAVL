//! T247: AVL's 100-surface arrays (`NFMAX`). Every `nfmax` scenario file was
//! loaded by the reference AVL (log `nfmax.txt`):
//!
//! - a `YDUPLICATE` image that would be surface 101 stops AVL in SDUPL
//!   ("Surface array overflow"), before its strip and vortex checks;
//! - INPUT keeps a surface 101 from the file (it caps its index at NSMAX, not
//!   NFMAX), but building it breaks AVL's reading: the `SURFACE` or `BODY`
//!   keyword after it gives "Read error" on that line;
//! - when the file (or an `EOF` line) ends with surface 101, AVL loads it.
//!
//! VOLAR refuses where AVL stops or fails, quoting it, on the same line for
//! the read error; where AVL loads, VOLAR's surface and strip counts are
//! AVL's and it warns exactly when there are over 100 surfaces.

use volar_geom::input::{NFMAX, load_avl_bytes, sdupl_surface_overflow_message};
use volar_geom::strips::surface_strips;
use volar_testdata::workspace_root;

const OVER: &str = "-surface arrays: AVL 3.52 builds it outside them without a check";

#[test]
fn surface_limit_like_avl() {
    let root = workspace_root().join("tests/data/avl-quirks");
    let dir = root.join("nfmax");
    let log = std::fs::read_to_string(root.join("nfmax.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "avl"))
        .map(|p| p.file_stem().unwrap().to_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names.len(), 14);
    let (mut sdupl, mut read_errors, mut warned, mut fine) = (0, 0, 0, 0);
    for name in &names {
        let field = |key: &str| {
            log.lines()
                .find_map(|l| l.strip_prefix(&format!("{name} {key} ")))
                .map(|v| v.parse::<usize>().unwrap())
        };
        let said: Vec<&str> = log
            .lines()
            .filter_map(|l| l.strip_prefix(&format!("{name} say ")))
            .collect();
        let got = load_avl_bytes(
            &std::fs::read(dir.join(format!("{name}.avl"))).unwrap(),
            &dir,
        );
        if let Some(&msg) = said.first() {
            assert_eq!(said.len(), 1, "{name}");
            assert_eq!(field("surfaces"), None, "{name}");
            let e = got.expect_err(name);
            assert!(
                e.message.ends_with(&format!("\"{msg}\")"))
                    || e.message.ends_with(&format!("\"{msg}\" and stops")),
                "{name}: {}",
                e.message
            );
            if let Some(n) = msg.strip_prefix("** Read error on line") {
                let n: usize = n.trim_end_matches(" ...").trim().parse().unwrap();
                assert_eq!((e.line, e.column), (n, 1), "{name}");
                read_errors += 1;
            } else {
                assert_eq!(msg, sdupl_surface_overflow_message(), "{name}");
                sdupl += 1;
            }
            continue;
        }
        let file = got.unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let images = file
            .surfaces
            .iter()
            .filter(|s| s.y_duplicate.is_some())
            .count();
        let n = file.surfaces.len() + images;
        assert_eq!(Some(n), field("surfaces"), "{name}");
        let strips: usize = file
            .surfaces
            .iter()
            .map(|s| surface_strips(s).unwrap().len() * (1 + usize::from(s.y_duplicate.is_some())))
            .sum();
        assert_eq!(Some(strips), field("strips"), "{name}");
        let over: Vec<_> = file
            .warnings
            .iter()
            .filter(|w| w.message.contains(OVER))
            .collect();
        assert_eq!(over.len(), usize::from(n > NFMAX), "{name}");
        if n > NFMAX {
            warned += 1;
        } else {
            fine += 1;
        }
    }
    assert_eq!((sdupl, read_errors, warned, fine), (4, 4, 4, 2));
}

#[test]
fn texts_and_lines() {
    let dir = workspace_root().join("tests/data/avl-quirks/nfmax");
    let read = |n: &str| load_avl_bytes(&std::fs::read(dir.join(n)).unwrap(), &dir);
    assert_eq!(
        sdupl_surface_overflow_message(),
        "SDUPL: Surface array overflow. Increase NFMAX currently          100"
    );
    // 99 surfaces, then one with an image: the image would be surface 101.
    let e = read("f03_99_then_ydup.avl").unwrap_err();
    assert_eq!(e.line, 5 + 7 * 99 + 3);
    assert_eq!(
        e.message,
        format!(
            "surface 'S100': its YDUPLICATE image would be surface 101, over AVL's limit of 100 \
             surfaces; AVL 3.52 prints \"{}\" and stops",
            "SDUPL: Surface array overflow. Increase NFMAX currently          100"
        )
    );
    // Surface 101 is the 51st from the file (after 50 imaged ones); the
    // SURFACE keyword after it fails.
    let e = read("f10_ydup50_plain2.avl").unwrap_err();
    assert_eq!((e.line, e.column), (463, 1));
    assert_eq!(
        e.message,
        "surface 'S51' is surface 101, past AVL's 100-surface arrays: AVL 3.52 builds it \
         outside them and then fails on this line (\"** Read error on line  463 ...\")"
    );
    // A BODY keyword after surface 101 fails the same way.
    let e = read("f11_101_then_body.avl").unwrap_err();
    assert_eq!(e.line, 713);
    assert!(
        e.message.starts_with("surface 'S101' is surface 101,"),
        "{}",
        e.message
    );
    // Ended by the file, by trailing comments or by an EOF line: loaded,
    // with a warning on surface 101's Nchordwise line.
    for f in [
        "f05_plain_101.avl",
        "f12_101_then_eof_line.avl",
        "f14_101_then_comments.avl",
    ] {
        let file = read(f).unwrap();
        let w: Vec<_> = file
            .warnings
            .iter()
            .filter(|w| w.message.contains(OVER))
            .collect();
        assert_eq!(w.len(), 1, "{f}");
        assert_eq!(w[0].line, 5 + 7 * 100 + 3, "{f}");
        assert_eq!(
            w[0].message,
            "surface 'S101' is surface 101, past AVL's 100-surface arrays: AVL 3.52 builds it \
             outside them without a check, so its results for this file can't be trusted"
        );
    }
}

/// No sample comes near the surface limit.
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
