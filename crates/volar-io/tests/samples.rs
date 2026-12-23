//! Every AVL sample `.avl` file parses, and the parser sees the same surfaces,
//! bodies and skipped lines as AVL 3.52 reports in its reference log.

use volar_io::avl::parse_avl;
use volar_testdata::{outputs_dir, sample_cases, sample_path};

/// Samples that AVL itself cannot read. None so far: every sample parses.
const KNOWN_BAD: &[&str] = &[];

fn log_lines(case: &str) -> Vec<String> {
    let log = std::fs::read_to_string(outputs_dir().join(case).join("avl.log")).unwrap();
    log.lines().map(str::to_string).collect()
}

#[test]
fn every_sample_parses() {
    let mut failures = Vec::new();
    for case in sample_cases() {
        let src = std::fs::read_to_string(sample_path(&format!("{case}.avl"))).unwrap();
        match (parse_avl(&src), KNOWN_BAD.contains(&case.as_str())) {
            (Ok(_), false) | (Err(_), true) => {}
            (Ok(_), true) => failures.push(format!("{case}: listed as bad but parses")),
            (Err(e), false) => failures.push(format!("{case}: {e}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn surfaces_and_bodies_match_avl_log() {
    let mut failures = Vec::new();
    let (mut n_surfaces, mut n_bodies) = (0, 0);
    for case in sample_cases() {
        let src = std::fs::read_to_string(sample_path(&format!("{case}.avl"))).unwrap();
        let f = parse_avl(&src).unwrap();
        n_surfaces += f.surfaces.len();
        n_bodies += f.bodies.len();
        let log = log_lines(&case);
        let avl_surfaces: Vec<String> = log
            .iter()
            .filter_map(|l| l.trim().strip_prefix("Building surface:"))
            .map(|s| s.trim().to_string())
            .collect();
        let avl_bodies: Vec<String> = log
            .iter()
            .filter_map(|l| l.trim().strip_prefix("Building body:"))
            .map(|s| s.trim().to_string())
            .collect();
        let ours: Vec<String> = f
            .surfaces
            .iter()
            .map(|s| s.name.trim().to_string())
            .collect();
        let our_bodies: Vec<String> = f.bodies.iter().map(|b| b.name.trim().to_string()).collect();
        // AVL prints names cut to its 40-character title field.
        let cut = |v: &[String]| -> Vec<String> {
            v.iter()
                .map(|s| s.chars().take(40).collect::<String>().trim().to_string())
                .collect()
        };
        if cut(&ours) != cut(&avl_surfaces) {
            failures.push(format!("{case}: surfaces {ours:?} vs AVL {avl_surfaces:?}"));
        }
        if cut(&our_bodies) != cut(&avl_bodies) {
            failures.push(format!(
                "{case}: bodies {our_bodies:?} vs AVL {avl_bodies:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    // Guard against a vacuous pass if the log format ever changes.
    assert_eq!((n_surfaces, n_bodies), (121, 10));
}

#[test]
fn skipped_lines_match_avl_log() {
    let mut failures = Vec::new();
    let mut total = 0;
    for case in sample_cases() {
        let src = std::fs::read_to_string(sample_path(&format!("{case}.avl"))).unwrap();
        let f = parse_avl(&src).unwrap();
        // AVL: "  * Line   12 ignored: ..." and "** Misplaced line   12 ..."
        let mut avl: Vec<usize> = log_lines(&case)
            .iter()
            .filter_map(|l| {
                let t = l.trim();
                let rest = t
                    .strip_prefix("* Line")
                    .or_else(|| t.strip_prefix("** Misplaced line"))?;
                rest.split_whitespace().next()?.parse().ok()
            })
            .collect();
        let mut ours: Vec<usize> = f
            .warnings
            .iter()
            .filter(|w| w.message.starts_with("line ignored") || w.message.starts_with("misplaced"))
            .map(|w| w.line)
            .collect();
        avl.sort_unstable();
        ours.sort_unstable();
        total += avl.len();
        if avl != ours {
            failures.push(format!("{case}: skipped lines {ours:?} vs AVL {avl:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    // One sample has a line AVL skips (an `END` line); make sure it was seen.
    assert_eq!(total, 1);
}
