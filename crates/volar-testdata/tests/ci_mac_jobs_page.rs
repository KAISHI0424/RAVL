//! T2645: docs/ci-mac-jobs.md names every Mac job of the workflows a pull
//! request can start, its shares follow from its counts, and its two
//! tables count the same jobs.

use volar_testdata::workspace_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap()
        .replace("\r\n", "\n")
}

/// The cells of the rows of the table whose header starts with `head`.
fn table(page: &str, head: &str) -> Vec<Vec<String>> {
    page.lines()
        .skip_while(|l| !l.starts_with(head))
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .map(|l| {
            l.trim_matches('|')
                .split(" | ")
                .map(|c| c.trim().to_string())
                .collect()
        })
        .collect()
}

#[test]
fn the_page_names_the_workflows_mac_jobs() {
    let page = read("docs/ci-mac-jobs.md");
    let rows = table(&page, "| Job | Workflow |");
    assert_eq!(rows.len(), 7);
    for r in &rows {
        let workflow = read(&format!(".github/workflows/{}", r[1].trim_matches('`')));
        // `name (target)`: the target is in the job's matrix.
        let (name, target) = r[0].trim_end_matches(')').split_once(" (").unwrap();
        assert!(
            workflow.contains(&format!("name: {name} (${{{{ matrix.")),
            "{r:?}"
        );
        assert!(workflow.contains(target), "{r:?}");
    }
    // No other workflow that a pull request starts has a Mac job.
    let mut with_mac = Vec::new();
    for e in std::fs::read_dir(workspace_root().join(".github/workflows")).unwrap() {
        let name = e.unwrap().file_name().to_string_lossy().into_owned();
        let text = read(&format!(".github/workflows/{name}"));
        if text.contains("\n  pull_request:") && text.contains("macos-latest") {
            with_mac.push(format!("`{name}`"));
        }
    }
    with_mac.sort();
    let mut named: Vec<String> = rows.iter().map(|r| r[1].clone()).collect();
    named.sort();
    named.dedup();
    assert_eq!(named, with_mac);
}

#[test]
fn the_counts_agree() {
    let page = read("docs/ci-mac-jobs.md");
    let number = |s: &String| s.parse::<f64>().unwrap();
    let jobs = table(&page, "| Job | Workflow |");
    for r in &jobs {
        let (ran, dropped) = (number(&r[3]), number(&r[4]));
        let share = format!("{:.0}%", 100.0 * dropped / (ran + dropped));
        assert_eq!(r[5], share, "{r:?}");
    }
    let days = table(&page, "| Day | Ran |");
    assert_eq!(days.len(), 4);
    let sum = |rows: &[Vec<String>], k: usize| rows.iter().map(|r| number(&r[k])).sum::<f64>();
    let totals = (sum(&jobs, 3), sum(&jobs, 4));
    assert_eq!(totals, (sum(&days, 1), sum(&days, 2)));
    assert_eq!(totals, (351.0, 90.0));
    // The queries are written down.
    for part in ["/runs?per_page=100", "/jobs?filter=all", "/annotations"] {
        assert!(page.contains(part), "{part}");
    }
}
