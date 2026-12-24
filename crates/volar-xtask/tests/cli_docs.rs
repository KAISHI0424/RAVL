//! T631: `docs/cli.md` is the command-line reference generated from the
//! program's own argument definitions (`cargo run -p volar-xtask --
//! cli-docs docs/cli.md`).
//!
//! - The committed page equals the generated one, so changing an option
//!   without regenerating the page fails here.
//! - Every subcommand and every option (its long name, value and default)
//!   is on the page, in its subcommand's section.
//! - A changed help text, a new option or a changed default each change
//!   the generated page.
//! - `xtask cli-docs FILE` writes the page; an unwritable path fails.
//! - T1514: every subcommand is listed below as quiet or not; each quiet
//!   one has `-q, --quiet` with the one help text, and its page row says
//!   the same; the others have no such option. A new subcommand fails
//!   here until it is listed.

use std::path::PathBuf;

use clap::Arg;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn page() -> String {
    std::fs::read_to_string(root().join("docs/cli.md"))
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn committed_page_is_current() {
    assert!(
        page() == volar_xtask::cli_markdown(),
        "docs/cli.md is out of date; run `cargo run -p volar-xtask -- cli-docs docs/cli.md`"
    );
}

/// The page's section for `volar <name>`.
fn section(page: &str, name: &str) -> String {
    let head = format!("\n## `volar {name}`\n");
    let start = page
        .find(&head)
        .unwrap_or_else(|| panic!("no section {name}"));
    let rest = &page[start + head.len()..];
    rest[..rest.find("\n## ").unwrap_or(rest.len())].to_string()
}

#[test]
fn every_option_is_on_the_page() {
    let page = page();
    let mut cmd = volar_xtask::command();
    cmd.build();
    let mut options = 0;
    let subs: Vec<String> = cmd
        .get_subcommands()
        .map(|s| s.get_name().to_string())
        .filter(|n| n != "help")
        .collect();
    // The subcommands come from clap (T382), the same list the command-line
    // snapshot (tests/data/command-line.txt) shows.
    let names: Vec<String> = volar_xtask::subcommands_of(&volar_xtask::command())
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    assert_eq!(subs, names);
    assert!(subs.len() >= 17, "{subs:?}");
    for s in cmd.get_subcommands().filter(|s| s.get_name() != "help") {
        let text = section(&page, s.get_name());
        assert!(
            page.contains(&format!("| [`volar {0}`](#volar-{0}) |", s.get_name())),
            "{}",
            s.get_name()
        );
        for a in s.get_arguments() {
            if a.get_id() == "help" || a.get_id() == "version" {
                assert!(!text.contains(&format!("`--{}`", a.get_id())));
                continue;
            }
            match a.get_long() {
                Some(l) => {
                    let rows: Vec<&str> = text
                        .lines()
                        .filter(|r| r.contains(&format!("`--{l}`")))
                        .collect();
                    assert_eq!(rows.len(), 1, "{} --{l}", s.get_name());
                    let help = a.get_help().unwrap().to_string();
                    assert!(
                        rows[0].ends_with(&format!(" {} |", help.replace('|', "\\|"))),
                        "{} --{l}: {}",
                        s.get_name(),
                        rows[0]
                    );
                    // Flags (true/false) show no default.
                    let flag = matches!(a.get_action(), clap::ArgAction::SetTrue);
                    for d in a.get_default_values().iter().filter(|_| !flag) {
                        let d = d.to_string_lossy();
                        assert!(rows[0].contains(&format!("| `{d}` |")), "{l}");
                    }
                    options += 1;
                }
                None => {
                    assert!(text.contains(&format!("| `<{}>` |", a.get_value_names().unwrap()[0])))
                }
            }
        }
    }
    assert_eq!(options, 358);
}

#[test]
fn changes_change_the_page() {
    let base = volar_xtask::cli_markdown_of(volar_xtask::command());
    assert_eq!(base, volar_xtask::cli_markdown());
    let changed = [
        volar_xtask::command().mut_subcommand("stl", |s| s.mut_arg("ascii", |a| a.help("other"))),
        volar_xtask::command().mut_subcommand("mass", |s| {
            s.arg(Arg::new("extra").long("extra").help("new"))
        }),
        volar_xtask::command().mut_subcommand("stl", |s| {
            s.mut_arg("body_points", |a| a.default_value("32"))
        }),
        volar_xtask::command().mut_subcommand("fmt", |s| s.about("changed")),
    ];
    for (i, c) in changed.into_iter().enumerate() {
        assert_ne!(volar_xtask::cli_markdown_of(c), base, "change {i}");
    }
}

#[test]
fn xtask_writes_the_page() {
    let dir = std::env::temp_dir().join(format!("volar-clidocs-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("cli.md");
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["cli-docs", file.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!("{}\n", file.display())
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        volar_xtask::cli_markdown()
    );
    let bad = dir.join("no-folder/cli.md");
    let os = std::fs::write(&bad, b"").unwrap_err().to_string();
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["cli-docs", bad.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        format!("xtask cli-docs: {}: {os}\n", bad.display())
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// T1514: the subcommands with `-q, --quiet` (they read a configuration
/// and print its files' warnings on stderr).
const QUIET: [&str; 18] = [
    "fmt",
    "stl",
    "solve",
    "derivs",
    "hinge",
    "modes",
    "trim",
    "shear",
    "run",
    "loads",
    "survey",
    "pressures",
    "grid",
    "response",
    "locus",
    "polars",
    "stall",
    "sweep",
];

/// T1514: the subcommands without it: `check` reports the warnings as its
/// output, `mass` and `runcases` report their own file's warnings as
/// theirs, and `diff-mrf`, `replay`, `airfoil` and `completions` print no `.avl`
/// warnings on stderr. (T1515 gave `fmt` and `stl` -q, T1555 `sweep`.)
const NOT_QUIET: [&str; 7] = [
    "check",
    "mass",
    "runcases",
    "diff-mrf",
    "replay",
    "airfoil",
    "completions",
];

/// `--quiet`'s help text, the same everywhere.
const QUIET_HELP: &str =
    "Leave out the .avl and .run files' warnings on stderr (errors are still printed)";

/// T1518: the page's "Warnings and `-q`" paragraph names every quiet
/// command, and no other.
#[test]
fn quiet_paragraph_names_the_quiet_commands() {
    let page = page();
    let start = page
        .find("\n## Warnings and `-q`\n")
        .expect("the paragraph");
    let end = start + 1 + page[start + 1..].find("\n## ").unwrap();
    let para = &page[start..end];
    for name in QUIET.iter().chain(&NOT_QUIET) {
        assert_eq!(
            para.contains(&format!("`volar {name}`")),
            QUIET.contains(name),
            "{name}"
        );
    }
    assert!(para.contains("the same byte for byte"));
}

#[test]
fn every_solving_subcommand_is_quiet() {
    let quiet = QUIET;
    let cmd = volar_xtask::command();
    let page = page();
    let mut seen = 0;
    for sub in cmd.get_subcommands() {
        let name = sub.get_name();
        if name == "help" {
            continue;
        }
        let arg = sub.get_arguments().find(|a| a.get_id() == "quiet");
        if quiet.contains(&name) {
            let a = arg.unwrap_or_else(|| panic!("volar {name} has no --quiet"));
            assert_eq!(a.get_short(), Some('q'), "{name}");
            assert_eq!(a.get_long(), Some("quiet"), "{name}");
            assert_eq!(
                a.get_help().map(ToString::to_string).as_deref(),
                Some(QUIET_HELP),
                "{name}"
            );
            assert!(
                section(&page, name).contains(&format!("| `-q`, `--quiet` |  |  | {QUIET_HELP} |")),
                "{name}"
            );
        } else {
            assert!(
                NOT_QUIET.contains(&name),
                "volar {name}: list it in QUIET or NOT_QUIET"
            );
            assert!(arg.is_none(), "volar {name} has --quiet: move it to QUIET");
        }
        seen += 1;
    }
    assert_eq!(seen, quiet.len() + NOT_QUIET.len());
}

/// T1290: the page's subcommand table names every subcommand, and a
/// subcommand added (or a row left for one removed) is named.
#[test]
fn the_table_names_every_subcommand() {
    use volar_xtask::subcommand_rows_missing;
    let page = page();
    let cmd = volar_xtask::command();
    let none: (Vec<String>, Vec<String>) = (vec![], vec![]);
    assert_eq!(subcommand_rows_missing(&page, &cmd), none);
    let rows = page.lines().filter(|l| l.starts_with("| [`volar ")).count();
    assert!(rows >= 20, "{rows} rows");
    // A fixture command with an extra subcommand, and a hidden one.
    let more = cmd
        .clone()
        .subcommand(clap::Command::new("extra").about("A fixture"))
        .subcommand(clap::Command::new("secret").hide(true));
    assert_eq!(
        subcommand_rows_missing(&page, &more),
        (vec!["extra".to_string()], vec![])
    );
    // A row for a subcommand that is gone.
    let page2 = page.replacen(
        "| [`volar check`]",
        "| [`volar gone`](#volar-gone) | Removed |\n| [`volar check`]",
        1,
    );
    assert_eq!(
        subcommand_rows_missing(&page2, &cmd),
        (vec![], vec!["gone".to_string()])
    );
}

/// T1295: the page's option tables and the command-line snapshot list the
/// same options per subcommand, and a difference is named.
#[test]
fn option_tables_match_the_command_line_snapshot() {
    use volar_xtask::{command_line_of, option_differences};
    let page = page();
    let snapshot =
        std::fs::read_to_string(root().join("crates/volar-xtask/tests/data/command-line.txt"))
            .unwrap()
            .replace("\r\n", "\n");
    assert_eq!(option_differences(&page, &snapshot), Vec::<String>::new());
    // A fixture command with an extra flag: its snapshot names it, and so
    // does the page generated from it against the real snapshot.
    let more = volar_xtask::command().mut_subcommand("mass", |s| {
        s.arg(
            clap::Arg::new("fixture")
                .long("fixture")
                .action(clap::ArgAction::SetTrue)
                .help("A fixture flag"),
        )
    });
    assert_eq!(
        option_differences(&page, &command_line_of(&more)),
        ["volar mass: --fixture only in the snapshot"]
    );
    assert_eq!(
        option_differences(&volar_xtask::cli_markdown_of(more), &snapshot),
        ["volar mass: --fixture only on the page"]
    );
    // T1571: a short form added, or dropped from one side.
    let more =
        volar_xtask::command().mut_subcommand("mass", |s| s.mut_arg("json", |a| a.short('j')));
    assert_eq!(
        option_differences(&page, &command_line_of(&more)),
        ["volar mass: -j only in the snapshot"]
    );
    assert_eq!(
        option_differences(&volar_xtask::cli_markdown_of(more), &snapshot),
        ["volar mass: -j only on the page"]
    );
    assert_eq!(
        option_differences(
            &page,
            &snapshot.replacen("\nfmt --check --write -q ", "\nfmt --check --write ", 1)
        ),
        ["volar fmt: -q only on the page"]
    );
    // A subcommand without a section.
    assert_eq!(
        option_differences(&page, "nosuch --x\n"),
        ["volar nosuch: no section on the page"]
    );
}

/// T1569: each subcommand's man page defines the same options as
/// the page's section for it, and a difference is named.
#[test]
fn man_pages_match_the_page() {
    use volar_xtask::{man_page_options, man_pages_of, option_differences};
    let page = page();
    let as_line = |pages: &[(String, Vec<u8>)]| -> String {
        let mut text = String::new();
        for (file, bytes) in pages {
            let Some(sub) = file
                .strip_prefix("volar-")
                .and_then(|f| f.strip_suffix(".1"))
            else {
                continue;
            };
            if sub == "help" {
                continue;
            }
            let man = String::from_utf8_lossy(bytes).replace("\r\n", "\n");
            text += sub;
            for o in man_page_options(&man) {
                text.push(' ');
                text += &o;
            }
            text.push('\n');
        }
        text
    };
    let dir = root().join("crates/volar-xtask/tests/data/man");
    let committed: Vec<(String, Vec<u8>)> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            (
                p.file_name().unwrap().to_string_lossy().to_string(),
                std::fs::read(&p).unwrap(),
            )
        })
        .collect();
    let lines = as_line(&committed);
    assert!(lines.lines().count() >= 20, "{lines}");
    assert!(
        lines.contains("sweep ") && lines.contains("--no-summary"),
        "{lines}"
    );
    assert_eq!(option_differences(&page, &lines), Vec::<String>::new());
    // A fixture with an extra option: its man page names it.
    let more = volar_xtask::command().mut_subcommand("mass", |s| {
        s.arg(
            clap::Arg::new("fixture-flag")
                .long("fixture-flag")
                .action(clap::ArgAction::SetTrue)
                .help("A fixture flag"),
        )
    });
    assert_eq!(
        option_differences(&page, &as_line(&man_pages_of(more).unwrap())),
        ["volar mass: --fixture-flag only in the snapshot"]
    );
    // T1571: and one with a new short form.
    let more = volar_xtask::command()
        .mut_subcommand("mass", |s| s.mut_arg("json", |a| a.short('j')))
        .mut_subcommand("solve", |s| s.mut_arg("run", |a| a.short('r')));
    assert_eq!(
        option_differences(&page, &as_line(&man_pages_of(more).unwrap())),
        [
            "volar mass: -j only in the snapshot",
            "volar solve: -r only in the snapshot"
        ]
    );
}
