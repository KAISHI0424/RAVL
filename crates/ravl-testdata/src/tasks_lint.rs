//! A lint of `TASKS.md` (T722): every task row is a well-formed table row
//! whose tag, size, dependencies and status the rules in its head allow.

use std::collections::BTreeMap;

/// The cells of a markdown table row, split at each `|` not escaped as
/// `\|` (GitHub splits a cell at a `|` even inside a code span).
fn cells(line: &str) -> Vec<&str> {
    let body = line.trim();
    let body = body.strip_prefix('|').unwrap_or(body);
    let body = body.strip_suffix('|').unwrap_or(body);
    let mut out = Vec::new();
    let (mut start, mut prev) = (0, '\0');
    for (k, c) in body.char_indices() {
        if c == '|' && prev != '\\' {
            out.push(body[start..k].trim());
            start = k + 1;
        }
        prev = c;
    }
    out.push(body[start..].trim());
    out
}

/// The task number of `T123`.
fn task_number(id: &str) -> Option<u32> {
    let digits = id.strip_prefix('T')?;
    (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

/// The status word: `todo`, `doing`, `blocked`, `done` or `split`, if the
/// status cell is one of the forms the file's head allows.
fn status_word(status: &str) -> Option<&'static str> {
    let after = |word: &str| status.strip_prefix(word);
    for word in ["todo", "doing"] {
        if status == word {
            return Some(if word == "todo" { "todo" } else { "doing" });
        }
    }
    for (word, name) in [("done", "done"), ("blocked", "blocked")] {
        if let Some(rest) = after(word)
            && (rest.is_empty() || rest.starts_with([' ', '(']))
        {
            return Some(name);
        }
    }
    status.starts_with("split (into ").then_some("split")
}

/// One dependency cell entry: `T12` or a range `T19–T22`; the task numbers
/// it names.
fn dependency(entry: &str) -> Option<Vec<u32>> {
    if let Some((a, b)) = entry.split_once('–') {
        let (a, b) = (task_number(a.trim())?, task_number(b.trim())?);
        return (a < b).then(|| (a..=b).collect());
    }
    Some(vec![task_number(entry)?])
}

/// Every problem of `tasks_md`'s task rows, each naming its line: a row
/// without exactly 7 cells (a stray `|`), a repeated or malformed ID, an
/// unknown tag, size or status, a dependency that is not a task of the
/// file, and a `done` task with a dependency that is neither done nor
/// split.
#[must_use]
pub fn lint_tasks(tasks_md: &str) -> Vec<String> {
    let mut errors = Vec::new();
    // ID -> (line, status word, dependencies)
    let mut tasks: BTreeMap<u32, (usize, &'static str, Vec<u32>)> = BTreeMap::new();
    for (i, line) in tasks_md.lines().enumerate() {
        let n = i + 1;
        let Some(rest) = line.strip_prefix("| T") else {
            continue;
        };
        if !rest.starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let c = cells(line);
        if c.len() != 7 {
            errors.push(format!(
                "line {n}: {} cells, not 7 (a `|` in a description must be written `\\|`)",
                c.len()
            ));
            continue;
        }
        let Some(id) = task_number(c[0]) else {
            errors.push(format!("line {n}: malformed task ID {:?}", c[0]));
            continue;
        };
        if !["[auto]", "[needs-you]"].contains(&c[1]) {
            errors.push(format!("line {n}: T{id} has an unknown tag {:?}", c[1]));
        }
        if !["XS", "S", "M", "L", "XL", "–"].contains(&c[2]) {
            errors.push(format!("line {n}: T{id} has an unknown size {:?}", c[2]));
        }
        let mut deps = Vec::new();
        if c[4] != "–" {
            for entry in c[4].split(',').map(str::trim) {
                match dependency(entry) {
                    Some(d) => deps.extend(d),
                    None => errors.push(format!(
                        "line {n}: T{id} has a malformed dependency {entry:?}"
                    )),
                }
            }
        }
        let Some(word) = status_word(c[6]) else {
            errors.push(format!("line {n}: T{id} has an unknown status {:?}", c[6]));
            continue;
        };
        if let Some((first, _, _)) = tasks.insert(id, (n, word, deps)) {
            errors.push(format!(
                "line {n}: T{id} is listed twice (first on line {first})"
            ));
        }
    }
    for (id, (n, word, deps)) in &tasks {
        for d in deps {
            match tasks.get(d) {
                None => errors.push(format!(
                    "line {n}: T{id} depends on T{d}, which is not a task"
                )),
                Some((_, w, _)) if *word == "done" && !matches!(*w, "done" | "split") => {
                    errors.push(format!(
                        "line {n}: T{id} is done but its dependency T{d} is {w}"
                    ));
                }
                Some(_) => {}
            }
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "| ID | Tag | Size | Task | Depends on | Check | Status |\n";

    fn row(id: &str, deps: &str, status: &str) -> String {
        format!("| {id} | [auto] | S | Do it | {deps} | Strict | {status} |\n")
    }

    #[test]
    fn a_clean_list_passes() {
        let md = HEAD.to_string()
            + &row("T1", "–", "done (2026-12-07, `task/T1`)")
            + &row("T2", "T1", "todo")
            + &row("T3", "T1, T2", "blocked (waits)")
            + &row("T4", "T1–T3", "split (into T5–T6)")
            + &row("T5", "T4", "doing")
            + "| T6 | [needs-you] | M | A `\\|` in code | T1 | Check | done 2026-12-07 (x) |\n";
        assert_eq!(lint_tasks(&md), Vec::<String>::new());
    }

    #[test]
    fn every_fault_is_named_with_its_line() {
        let md = HEAD.to_string()
            + &row("T1", "–", "todo")
            + &row("T1", "–", "todo")
            + "| T2 | [auto] | S | A `|` in code | – | Check | todo |\n"
            + &row("T3", "T9", "todo")
            + &row("T4", "T1", "done (x)")
            + &row("T5", "–", "finished")
            + "| T6 | [maybe] | XXL | x | T7–T7 | y | todo |\n";
        assert_eq!(
            lint_tasks(&md),
            [
                "line 3: T1 is listed twice (first on line 2)",
                "line 4: 8 cells, not 7 (a `|` in a description must be written `\\|`)",
                "line 7: T5 has an unknown status \"finished\"",
                "line 8: T6 has an unknown tag \"[maybe]\"",
                "line 8: T6 has an unknown size \"XXL\"",
                "line 8: T6 has a malformed dependency \"T7–T7\"",
                "line 5: T3 depends on T9, which is not a task",
                "line 6: T4 is done but its dependency T1 is todo",
            ]
        );
    }
}
