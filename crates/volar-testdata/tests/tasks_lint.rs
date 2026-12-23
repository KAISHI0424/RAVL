//! T722: `TASKS.md` passes the task-row lint (`volar_testdata::tasks_lint`).

use volar_testdata::tasks_lint::lint_tasks;
use volar_testdata::workspace_root;

#[test]
fn tasks_md_is_well_formed() {
    let md = std::fs::read_to_string(workspace_root().join("TASKS.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let errors = lint_tasks(&md);
    assert!(errors.is_empty(), "TASKS.md:\n{}", errors.join("\n"));
    // The lint saw the whole list.
    let rows = md
        .lines()
        .filter(|l| {
            l.strip_prefix("| T")
                .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
        })
        .count();
    assert!(rows > 500, "{rows} task rows");
}
