//! T906: the examples in `docs/cli-json.md` have the keys of the real
//! output. For each command below, the first example of its section
//! (shortened with `...` or not) is read for its top-level keys and the
//! keys of its first case; both must equal those of the command's real
//! output on the file the example names. A key added to or removed from
//! an output without updating the page fails this test.

use std::collections::BTreeSet;
use std::path::Path;

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

/// The keys of an example (valid JSON or JSON shortened with `...`): the
/// top-level object's, and those of the first element of its `cases`
/// array.
fn example_keys(text: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut top, mut first) = (BTreeSet::new(), BTreeSet::new());
    let mut depth = 0usize;
    let mut open_key = String::new();
    // 0: before `cases`' first element, 1: inside it, 2: after it.
    let mut first_case = 0;
    let mut string = String::new();
    let (mut in_string, mut escaped) = (false, false);
    let mut last_string: Option<String> = None;
    for c in text.chars() {
        if in_string {
            if escaped {
                escaped = false;
                string.push(c);
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
                last_string = Some(std::mem::take(&mut string));
            } else {
                string.push(c);
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            ':' => {
                let key = last_string.take().expect("a key before ':'");
                if depth == 1 {
                    open_key = key.clone();
                    top.insert(key);
                } else if depth == 3 && first_case == 1 {
                    first.insert(key);
                }
            }
            '{' | '[' => {
                depth += 1;
                if depth == 3 && c == '{' && open_key == "cases" && first_case == 0 {
                    first_case = 1;
                }
            }
            '}' | ']' => {
                if depth == 3 && first_case == 1 {
                    first_case = 2;
                }
                depth -= 1;
            }
            _ => last_string = None,
        }
    }
    assert_eq!(depth, 0, "unbalanced example: {text}");
    (top, first)
}

/// The first code block (```json or ```text) of the section headed
/// `## \`volar <command> --json`.
fn first_example(page: &str, command: &str) -> String {
    let head = format!("\n## `volar {command} --json");
    let start = page
        .find(&head)
        .unwrap_or_else(|| panic!("no section for volar {command} --json"));
    let section = &page[start + 1..];
    let section = &section[..section[3..].find("\n## ").map_or(section.len(), |e| e + 3)];
    let open = section
        .find("\n```")
        .unwrap_or_else(|| panic!("volar {command}: the section has no example"));
    let body = &section[open + 4..];
    let body = &body[body.find('\n').unwrap() + 1..];
    body[..body.find("\n```").unwrap()].trim().to_string()
}

/// The real output's keys, as `example_keys` reads them.
fn output_keys(dir: &Path, args: &[&str]) -> (BTreeSet<String>, BTreeSet<String>) {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{args:?}");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let keys = |o: &serde_json::Value| -> BTreeSet<String> {
        o.as_object().unwrap().keys().cloned().collect()
    };
    (keys(&v), keys(&v["cases"][0]))
}

#[test]
fn examples_have_the_outputs_keys() {
    let page = std::fs::read_to_string(workspace_root().join("docs/cli-json.md")).unwrap();
    let dir = runs_dir();
    // Each command with the file its example names.
    let commands: [(&str, &str); 7] = [
        ("solve", "test.avl"),
        ("trim", "plane.avl"),
        ("derivs", "test.avl"),
        ("hinge", "b737.avl"),
        ("shear", "test.avl"),
        ("runcases", "b737.run"),
        ("modes", "supra.avl"),
    ];
    for (command, file) in commands {
        let example = first_example(&page, command);
        assert!(
            example.contains(&format!("\"file\":\"{file}\"")),
            "volar {command}: the example is not for {file}: {example}"
        );
        let (top, first) = example_keys(&example);
        let (want_top, want_first) = output_keys(&dir, &[command, file, "--json"]);
        assert_eq!(top, want_top, "volar {command}: top-level keys");
        assert_eq!(first, want_first, "volar {command}: keys of the first case");
    }
}

#[test]
fn the_key_reader() {
    let (top, first) = example_keys(
        r#"{"a":1,"cases":[{"b":[{"x":1}],"c":"q\"d:","d":{"y":2},...},{"e":3}],"f":[]}"#,
    );
    assert_eq!(top, ["a", "cases", "f"].map(String::from).into());
    assert_eq!(first, ["b", "c", "d"].map(String::from).into());
}
