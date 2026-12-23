//! The task status table in `README.md`, generated from `TASKS.md` (T145).
//!
//! `cargo run -p volar-testdata --bin readme-status` rewrites the table between
//! the `<!-- status:start -->` and `<!-- status:end -->` markers of the README;
//! a test fails when the committed table is out of date.

use std::collections::BTreeSet;

/// Marker before the generated table in `README.md`.
pub const START: &str = "<!-- status:start -->";
/// Marker after the generated table in `README.md`.
pub const END: &str = "<!-- status:end -->";

/// Task counts of one section of `TASKS.md` (a roadmap phase).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PhaseCount {
    /// The section heading without `## `.
    pub name: String,
    pub done: usize,
    /// `todo` or `doing`.
    pub open: usize,
    pub blocked: usize,
    /// Split into smaller tasks (not counted as open or done).
    pub split: usize,
}

impl PhaseCount {
    /// All tasks of the section.
    pub fn total(&self) -> usize {
        self.done + self.open + self.blocked + self.split
    }
}

/// Count the tasks of every section of `tasks_md` that has task rows, in
/// file order. An error names the line of an unknown status, a task row
/// outside any section, or a repeated task ID.
pub fn count_tasks(tasks_md: &str) -> Result<Vec<PhaseCount>, String> {
    let mut phases: Vec<PhaseCount> = Vec::new();
    let mut section: Option<String> = None;
    let mut seen = BTreeSet::new();
    for (i, line) in tasks_md.lines().enumerate() {
        let n = i + 1;
        if let Some(h) = line.strip_prefix("## ") {
            section = Some(h.trim().to_string());
            continue;
        }
        let Some(rest) = line.strip_prefix("| T") else {
            continue;
        };
        let id: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if id.is_empty() {
            continue;
        }
        if !seen.insert(id.clone()) {
            return Err(format!("line {n}: task T{id} is listed twice"));
        }
        let Some(name) = &section else {
            return Err(format!("line {n}: task T{id} is not under a '## ' section"));
        };
        let cells: Vec<&str> = line.trim().trim_end_matches('|').split(" | ").collect();
        let status = cells.last().map_or("", |c| c.trim());
        let word = status.split([' ', '(']).next().unwrap_or("");
        if phases.last().is_none_or(|p| &p.name != name) {
            phases.push(PhaseCount {
                name: name.clone(),
                ..PhaseCount::default()
            });
        }
        let p = phases.last_mut().unwrap();
        match word {
            "done" => p.done += 1,
            "todo" | "doing" => p.open += 1,
            "blocked" => p.blocked += 1,
            "split" => p.split += 1,
            _ => {
                return Err(format!(
                    "line {n}: task T{id} has an unknown status '{status}'"
                ));
            }
        }
    }
    Ok(phases)
}

/// The markdown table of `phases`, with a total row.
pub fn status_table(phases: &[PhaseCount]) -> String {
    let mut out = String::from(
        "| Section | Done | Open | Blocked | Split | Total |\n|---|---:|---:|---:|---:|---:|\n",
    );
    let mut sum = PhaseCount::default();
    for p in phases {
        out += &format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            p.name,
            p.done,
            p.open,
            p.blocked,
            p.split,
            p.total()
        );
        sum.done += p.done;
        sum.open += p.open;
        sum.blocked += p.blocked;
        sum.split += p.split;
    }
    out += &format!(
        "| **All** | **{}** | **{}** | **{}** | **{}** | **{}** |\n",
        sum.done,
        sum.open,
        sum.blocked,
        sum.split,
        sum.total()
    );
    out
}

/// `readme` with the text between the status markers replaced by `table`.
pub fn update_readme(readme: &str, table: &str) -> Result<String, String> {
    let start = readme
        .find(START)
        .ok_or_else(|| format!("README has no {START} marker"))?;
    let after = start + START.len();
    let end = readme[after..]
        .find(END)
        .map(|k| after + k)
        .ok_or_else(|| format!("README has no {END} marker after {START}"))?;
    Ok(format!("{}\n{}{}", &readme[..after], table, &readme[end..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# Tasks\n\n## Next up\n\n1. T002 first\n\n## Phase 0: Setup\n\n\
| ID | Tag | Size | Task | Deps | Check | Status |\n|---|---|---|---|---|---|---|\n\
| T001 | [auto] | S | a | – | c | done (2026-12-06, `task/T001`) |\n\
| T002 | [auto] | S | b | – | c | todo |\n\
| T003 | [auto] | S | b | – | c | doing |\n\n## Phase 1: Input\n\n\
| T004 | [auto] | M | d | – | c | blocked (needs data) |\n\
| T005 | [auto] | L | e | – | c | split (into T006–T007) |\n\
| T006 | [auto] | S | f | – | c | done(2026-12-07) |\n";

    #[test]
    fn counts_every_status() {
        let p = count_tasks(SAMPLE).unwrap();
        assert_eq!(
            p,
            [
                PhaseCount {
                    name: "Phase 0: Setup".into(),
                    done: 1,
                    open: 2,
                    blocked: 0,
                    split: 0
                },
                PhaseCount {
                    name: "Phase 1: Input".into(),
                    done: 1,
                    open: 0,
                    blocked: 1,
                    split: 1
                },
            ]
        );
        assert_eq!(p[1].total(), 3);
    }

    #[test]
    fn exact_table() {
        let t = status_table(&count_tasks(SAMPLE).unwrap());
        assert_eq!(
            t,
            "| Section | Done | Open | Blocked | Split | Total |\n\
             |---|---:|---:|---:|---:|---:|\n\
             | Phase 0: Setup | 1 | 2 | 0 | 0 | 3 |\n\
             | Phase 1: Input | 1 | 0 | 1 | 1 | 3 |\n\
             | **All** | **2** | **2** | **1** | **1** | **6** |\n"
        );
        assert_eq!(
            status_table(&[]),
            "| Section | Done | Open | Blocked | Split | Total |\n\
             |---|---:|---:|---:|---:|---:|\n\
             | **All** | **0** | **0** | **0** | **0** | **0** |\n"
        );
    }

    #[test]
    fn exact_errors() {
        let bad = SAMPLE.replace("| doing |", "| maybe |");
        assert_eq!(
            count_tasks(&bad),
            Err("line 13: task T003 has an unknown status 'maybe'".into())
        );
        let twice = format!("{SAMPLE}| T002 | [auto] | S | b | – | c | todo |\n");
        assert_eq!(
            count_tasks(&twice),
            Err("line 20: task T002 is listed twice".into())
        );
        assert_eq!(
            count_tasks("| T001 | [auto] | S | a | – | c | todo |\n"),
            Err("line 1: task T001 is not under a '## ' section".into())
        );
    }

    #[test]
    fn readme_round_trip() {
        let readme = format!("# R\n\nIntro\n\n{START}\nold\n{END}\n\nMore\n");
        let new = update_readme(&readme, "| x |\n").unwrap();
        assert_eq!(
            new,
            format!("# R\n\nIntro\n\n{START}\n| x |\n{END}\n\nMore\n")
        );
        // Updating again with the same table changes nothing.
        assert_eq!(update_readme(&new, "| x |\n").unwrap(), new);
        assert_eq!(
            update_readme("no markers", "t"),
            Err(format!("README has no {START} marker"))
        );
        assert_eq!(
            update_readme(&format!("{END} {START}"), "t"),
            Err(format!("README has no {END} marker after {START}"))
        );
    }
}
