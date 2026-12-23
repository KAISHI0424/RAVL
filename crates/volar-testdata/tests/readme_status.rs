//! T145: the status table in README.md matches TASKS.md.

use volar_testdata::status::{END, START, count_tasks, status_table};
use volar_testdata::workspace_root;

#[test]
fn readme_status_table_is_current() {
    let root = workspace_root();
    let read = |f: &str| {
        std::fs::read_to_string(root.join(f))
            .unwrap()
            .replace("\r\n", "\n")
    };
    let (tasks, readme) = (read("TASKS.md"), read("README.md"));
    let want = status_table(&count_tasks(&tasks).unwrap());
    let start = readme.find(START).expect("README status start marker") + START.len() + 1;
    let end = readme.find(END).expect("README status end marker");
    let have = &readme[start..end];
    if have != want {
        // Name the first row that differs, so the failure says which phase.
        let row = want
            .lines()
            .zip(have.lines().chain(std::iter::repeat("<missing>")))
            .find(|(w, h)| w != h)
            .map_or_else(
                || "(extra rows)".to_string(),
                |(w, h)| format!("expected {w}\n   found {h}"),
            );
        panic!(
            "README.md status table is out of date; run `cargo run -p volar-testdata --bin readme-status`.\n{row}"
        );
    }
}
