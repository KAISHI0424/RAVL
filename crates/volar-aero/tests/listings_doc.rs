//! T741: `docs/listings.md` names, for each AVL listing, the Rust writers,
//! the command-line call and the tests that check it. This test keeps the
//! page true: every writer it names is a public function of its module,
//! every test file exists, every `volar_aero::Listing` has a row, and a
//! command-line call whose task is done is a subcommand of `volar`.

use volar_aero::Listing;
use volar_testdata::workspace_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .replace("\r\n", "\n")
}

/// The words in backticks of a table cell.
fn quoted(cell: &str) -> Vec<&str> {
    cell.split('`').skip(1).step_by(2).collect()
}

/// The rows of the command table: the cells of each line after the
/// header and its rule.
fn rows(page: &str) -> Vec<Vec<String>> {
    let lines: Vec<&str> = page.lines().collect();
    let head = lines
        .iter()
        .position(|l| l.starts_with("| Command |"))
        .expect("the command table");
    assert!(lines[head + 1].starts_with("|---"));
    lines[head + 2..]
        .iter()
        .take_while(|l| l.starts_with('|'))
        .map(|l| {
            l.trim_matches('|')
                .split(" | ")
                .map(|c| c.trim().to_string())
                .collect()
        })
        .collect()
}

/// The status cell of a task in `TASKS.md`.
fn task_status(tasks: &str, id: &str) -> String {
    let row = tasks
        .lines()
        .find(|l| l.starts_with(&format!("| {id} |")))
        .unwrap_or_else(|| panic!("{id} is not in TASKS.md"));
    let cells: Vec<&str> = row.trim_end_matches('|').rsplit('|').collect();
    cells[0].trim().to_string()
}

/// The task IDs in a cell (`T` and three digits).
fn task_ids(cell: &str) -> Vec<String> {
    let b = cell.as_bytes();
    (0..b.len().saturating_sub(3))
        .filter(|&i| {
            b[i] == b'T'
                && b[i + 1..i + 4].iter().all(u8::is_ascii_digit)
                && (i == 0 || !b[i - 1].is_ascii_alphanumeric())
                && b.get(i + 4).is_none_or(|c| !c.is_ascii_alphanumeric())
        })
        .map(|i| cell[i..i + 4].to_string())
        .collect()
}

#[test]
fn the_listings_page_names_real_writers_and_tests() {
    let page = read("docs/listings.md");
    let tasks = read("TASKS.md");
    let cli = read("crates/volar-cli/src/main.rs");
    let rows = rows(&page);
    let mut commands: Vec<String> = Vec::new();
    let (mut writers, mut tests, mut planned) = (0, 0, 0);
    for row in &rows {
        assert_eq!(row.len(), 6, "{row:?}");
        let command = quoted(&row[0]);
        assert_eq!(command.len(), 1, "{row:?}");
        commands.push(command[0].to_lowercase());
        // The writers: volar_aero::<module>::<function>, a `pub fn` there.
        for cell in &row[2..4] {
            for path in quoted(cell) {
                let parts: Vec<&str> = path.split("::").collect();
                assert_eq!(parts.len(), 3, "{path}");
                assert_eq!(parts[0], "volar_aero", "{path}");
                let src = read(&format!("crates/volar-aero/src/{}.rs", parts[1]));
                assert!(
                    src.contains(&format!("pub fn {}(", parts[2])),
                    "{path} is not a public function"
                );
                writers += 1;
            }
        }
        // The command-line calls: a done task's subcommand exists.
        for (call, ids) in row[4]
            .split("), ")
            .map(|c| (quoted(c), task_ids(c)))
            .filter(|(q, _)| !q.is_empty())
        {
            assert_eq!(ids.len(), 1, "{row:?}");
            let sub = call[0]
                .strip_prefix("volar ")
                .unwrap_or_else(|| panic!("{call:?}"));
            let name = sub.split(' ').next().unwrap();
            if task_status(&tasks, &ids[0]).starts_with("done") {
                assert!(
                    cli.contains(&format!("\"{name}\""))
                        || cli.contains(&format!("{}(", capital(name)))
                        || cli.contains(&format!("Command::{} {{", capital(name))),
                    "`volar {name}` ({}) is done but not in volar-cli",
                    ids[0]
                );
            }
            planned += 1;
        }
        // The tests: files that exist.
        for path in quoted(&row[5]) {
            assert!(path.ends_with(".rs"), "{path}");
            assert!(workspace_root().join(path).is_file(), "{path} is missing");
            tests += 1;
        }
        // Every task the row names is in TASKS.md.
        for cell in row {
            for id in task_ids(cell) {
                task_status(&tasks, &id);
            }
        }
    }
    // Every listing VOLAR builds has a row.
    let mut want: Vec<String> = Listing::ALL
        .iter()
        .map(|l| l.command().to_string())
        .collect();
    want.sort();
    commands.sort();
    assert_eq!(commands, want);
    assert_eq!((writers, tests, planned), (23, 29, 9));
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

#[test]
fn the_page_names_the_listing_test() {
    let page = read("docs/listings.md");
    assert!(page.contains("`crates/volar-aero/tests/listings_doc.rs`"));
    assert!(
        workspace_root()
            .join("crates/volar-aero/tests/listings_doc.rs")
            .is_file()
    );
}
