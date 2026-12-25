//! T2719: tools/coverage_by_crate.py, the coverage job's table by crate, on
//! the summary that the job printed for #741 (tests/data/ci). Linux only, as
//! the other tests that need python3.
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::process::Command;
use volar_testdata::{test_id, workspace_root};

/// The script's exit code, output and error output for the summary `text`.
fn script(text: &str) -> (i32, String, String) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let file = std::env::temp_dir().join(format!(
        "volar-coverage-{}-{}",
        test_id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&file, text).unwrap();
    let out = Command::new("python3")
        .arg(workspace_root().join("tools/coverage_by_crate.py"))
        .arg(&file)
        .output()
        .expect("run python3");
    std::fs::remove_file(&file).unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

fn summary() -> String {
    std::fs::read_to_string(workspace_root().join("tests/data/ci/coverage-summary.txt")).unwrap()
}

/// `volar-io/src/a.rs` and the like with their functions and lines.
fn row(name: &str, functions: (u32, u32), lines: (u32, u32)) -> String {
    let (f, g, l, m) = (functions.0, functions.1, lines.0, lines.1);
    format!("{name}  9  1  88.89%  {f}  {g}  0.00%  {l}  {m}  0.00%  0  0  -\n")
}

#[test]
fn each_crate_is_the_sum_of_its_files() {
    let text = summary();
    let mut want: BTreeMap<String, [u64; 4]> = BTreeMap::new();
    let mut files = 0;
    for line in text.lines().filter(|l| l.contains(".rs ")) {
        let cells: Vec<&str> = line.split_whitespace().collect();
        let crate_name = cells[0].split('/').next().unwrap().to_string();
        let sum = want.entry(crate_name).or_default();
        for (s, k) in sum.iter_mut().zip([7, 8, 4, 5]) {
            *s += cells[k].parse::<u64>().unwrap();
        }
        files += 1;
    }
    assert_eq!((files, want.len()), (221, 11));
    let (code, out, err) = script(&text);
    assert_eq!((code, err.as_str()), (0, ""));
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2 + 11 + 1);
    let mut least = 0.0;
    for line in &lines[2..13] {
        let cells: Vec<&str> = line.trim_matches(['|', ' ']).split(" | ").collect();
        let got = [1, 2, 4, 5].map(|k| cells[k].parse::<u64>().unwrap());
        assert_eq!(want.remove(cells[0]), Some(got), "{line}");
        let ran = 1.0 - got[1] as f64 / got[0] as f64;
        assert!(ran >= least, "{line}: the least covered come first");
        least = ran;
        // Rounded down to two decimals.
        let shown: f64 = cells[3].strip_suffix('%').unwrap().parse().unwrap();
        let off = 100.0 * ran - shown;
        assert!((-1e-9..0.01).contains(&off), "{line}");
    }
    assert!(want.is_empty(), "{want:?}");
    assert_eq!(
        lines[13],
        "| **All** | 69019 | 2021 | 97.07% | 8007 | 323 | 95.96% |"
    );
}

#[test]
fn a_file_without_functions_and_the_order_of_equals() {
    let text = [
        row("b/src/lib.rs", (3, 0), (10, 0)),
        row("a\\src\\lib.rs", (0, 0), (0, 0)),
        row("c/src/lib.rs", (2, 1), (30000, 1)),
        row("TOTAL", (5, 1), (30010, 1)),
    ]
    .concat();
    let (code, out, _) = script(&text);
    assert_eq!(code, 0);
    let rows: Vec<&str> = out.lines().skip(2).collect();
    assert_eq!(
        rows,
        [
            "| c | 30000 | 1 | 99.99% | 2 | 1 | 50.00% |",
            "| a | 0 | 0 | - | 0 | 0 | - |",
            "| b | 10 | 0 | 100.00% | 3 | 0 | 100.00% |",
            "| **All** | 30010 | 1 | 99.99% | 5 | 1 | 80.00% |",
        ]
    );
}

#[test]
fn a_summary_that_does_not_add_up_is_refused() {
    let good = row("a/src/lib.rs", (3, 1), (10, 2));
    let total = row("TOTAL", (3, 1), (10, 2));
    assert_eq!(script(&format!("{good}{total}")).0, 0);
    let needed = "no coverage summary: a file's row and the total are needed\n";
    for (text, want) in [
        (String::new(), needed.to_string()),
        (good.clone(), needed.to_string()),
        (total.clone(), needed.to_string()),
        (
            format!("{good}error: no profile\n{total}"),
            "line 2 is not a file's row: error: no profile\n".into(),
        ),
        (
            format!("{good}{total}").replace(" 10 ", " ten "),
            format!(
                "line 1 is not a file's row: {}",
                good.replace(" 10 ", " ten ")
            ),
        ),
        (
            row("a/src/lib.rs", (3, 1), (10, 11)),
            format!(
                "line 1 is not a file's row: {}",
                row("a/src/lib.rs", (3, 1), (10, 11))
            ),
        ),
        (
            format!("{good}{total}{good}"),
            "line 3 comes after the total\n".into(),
        ),
        (
            format!("{good}{good}{total}"),
            "the files add up to [20, 4, 6, 2], the total says [10, 2, 3, 1]\n".into(),
        ),
    ] {
        assert_eq!(script(&text), (1, String::new(), want), "{text}");
    }
}

/// The job writes the table above the list of files.
#[test]
fn the_job_uses_it() {
    let job = workspace_root().join(".github/workflows/coverage.yml");
    let job = std::fs::read_to_string(job).unwrap();
    let at = |what: &str| job.find(what).unwrap_or_else(|| panic!("{what}"));
    let table = at("python3 tools/coverage_by_crate.py coverage-summary.txt\n");
    assert!(at("| tee coverage-summary.txt") < table);
    assert!(table < at("cat coverage-summary.txt\n") && table < at("GITHUB_STEP_SUMMARY"));
}
