//! T171: the control and design variables of every AVL sample, against what
//! AVL 3.52 itself reports for it.
//!
//! Each `reference/outputs/<case>/avl.log` prints `N Control variables` and
//! `N Design parameters` after loading the file, and every `ft-<n>.txt` lists
//! the variables by name in AVL's order (its `CONTROL` and `DESIGN` blocks).

use volar_io::avl::parse_avl;
use volar_testdata::{outputs_dir, reference_case, sample_cases, sample_path};

/// The count AVL prints before `label` in its load summary, e.g.
/// `    5 Control variables`. `None` when the line is missing; the test then
/// fails for that case.
fn avl_count(log: &str, label: &str) -> Option<usize> {
    let counts: Vec<usize> = log
        .lines()
        .filter_map(|l| l.trim().strip_suffix(label))
        .filter_map(|n| n.trim().parse().ok())
        .collect();
    // AVL prints the summary once per LOAD; the sample runs load once.
    match counts.as_slice() {
        [n] => Some(*n),
        _ => None,
    }
}

#[test]
fn avl_count_reads_the_summary_line() {
    let log = "  137 Strips\n 1505 Vortices\n\n    5 Control variables\n    0 Design parameters\n";
    assert_eq!(avl_count(log, "Control variables"), Some(5));
    assert_eq!(avl_count(log, "Design parameters"), Some(0));
    assert_eq!(avl_count(log, "Bodies"), None);
    let twice = format!("{log}{log}");
    assert_eq!(avl_count(&twice, "Control variables"), None);
}

#[test]
fn variable_counts_match_every_avl_log() {
    let mut failures = Vec::new();
    let mut checked = 0;
    let (mut n_controls, mut n_designs) = (0, 0);
    for case in sample_cases() {
        let log_path = outputs_dir().join(&case).join("avl.log");
        let Ok(log) = std::fs::read_to_string(&log_path) else {
            continue;
        };
        let src = std::fs::read_to_string(sample_path(&format!("{case}.avl"))).unwrap();
        let f = parse_avl(&src).unwrap();
        let ours = (f.control_names().len(), f.design_names().len());
        let avl = (
            avl_count(&log, "Control variables"),
            avl_count(&log, "Design parameters"),
        );
        if avl != (Some(ours.0), Some(ours.1)) {
            failures.push(format!(
                "{case}: AVL lists {avl:?} control and design variables, VOLAR ({}, {})",
                ours.0, ours.1
            ));
        }
        checked += 1;
        n_controls += ours.0;
        n_designs += ours.1;
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    // Guard against a silently empty sweep: 55 samples have a log, and
    // between them they declare 97 controls and 12 design variables (the sums of their summary lines).
    assert_eq!(checked, 55);
    assert_eq!((n_controls, n_designs), (97, 12));
}

#[test]
fn variable_names_match_every_force_listing() {
    let mut failures = Vec::new();
    let mut listings = 0;
    for case in sample_cases() {
        let Ok(reference) = reference_case(&case) else {
            continue;
        };
        let src = std::fs::read_to_string(sample_path(&format!("{case}.avl"))).unwrap();
        let f = parse_avl(&src).unwrap();
        let (controls, designs) = (f.control_names(), f.design_names());
        for (n, ft) in reference.forces.iter().enumerate() {
            let avl_controls: Vec<&str> = ft.controls.iter().map(|(s, _)| s.trim_end()).collect();
            let avl_designs: Vec<&str> = ft.designs.iter().map(|(s, _)| s.trim_end()).collect();
            let ours_c: Vec<&str> = controls.iter().map(|s| s.trim_end()).collect();
            let ours_d: Vec<&str> = designs.iter().map(|s| s.trim_end()).collect();
            if avl_controls != ours_c || avl_designs != ours_d {
                failures.push(format!(
                    "{case} ft-{}: AVL {avl_controls:?} / {avl_designs:?}, VOLAR {ours_c:?} / {ours_d:?}",
                    n + 1
                ));
            }
            listings += 1;
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(listings >= 55, "only {listings} force listings checked");
}
