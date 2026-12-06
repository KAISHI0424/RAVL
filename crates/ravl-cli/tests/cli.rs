//! T111: the `ravl` binary's skeleton, run as a user runs it.

use assert_cmd::Command;
use predicates::prelude::*;

fn ravl() -> Command {
    Command::cargo_bin("ravl").unwrap()
}

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[test]
fn version_flags() {
    ravl()
        .arg("--version")
        .assert()
        .success()
        .stdout(format!("ravl {VERSION} (Rust port of AVL 3.52)\n"))
        .stderr("");
    ravl()
        .arg("-V")
        .assert()
        .success()
        .stdout(format!("ravl {VERSION}\n"));
    // Subcommands share the version.
    ravl()
        .args(["check", "--version"])
        .assert()
        .success()
        .stdout(format!("ravl-check {VERSION} (Rust port of AVL 3.52)\n"));
}

#[test]
fn help_lists_every_subcommand() {
    for flag in ["--help", "-h", "help"] {
        ravl()
            .arg(flag)
            .assert()
            .success()
            .stdout(predicate::str::contains("Usage: ravl <COMMAND>"))
            .stdout(predicate::str::contains(
                "  check  Load a configuration (.avl) as AVL does and report its problems",
            ))
            .stdout(predicate::str::contains(
                "  mass   Print the mass summary of a mass file (.mass), as AVL's MASS command does",
            ))
            .stdout(predicate::str::contains("  help   "));
    }
    ravl()
        .args(["help", "check"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Usage: ravl check [OPTIONS] <FILE>",
        ))
        .stdout(predicate::str::contains("<FILE>  The .avl file"))
        .stdout(predicate::str::contains(
            "--json      Print the result as one JSON object (see docs/cli-json.md)",
        ))
        .stdout(predicate::str::contains(
            "--controls  After the report, print AVL's variable/constraint table with the D1 ... Dn control variables, as OPER first shows it",
        ));
}

#[test]
fn no_arguments_prints_help_and_fails() {
    ravl()
        .assert()
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains("Usage: ravl <COMMAND>"));
}

#[test]
fn usage_errors_exit_with_code_2() {
    ravl()
        .arg("frobnicate")
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "error: unrecognized subcommand 'frobnicate'",
        ));
    ravl()
        .arg("check")
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "error: the following required arguments were not provided:\n  <FILE>",
        ));
    ravl()
        .args(["mass", "a.mass", "b.mass"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "error: unexpected argument 'b.mass'",
        ));
    ravl()
        .arg("--frobnicate")
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "error: unexpected argument '--frobnicate'",
        ));
}

#[test]
fn pending_subcommands_say_so() {
    ravl()
        .args(["mass", "a.mass"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("ravl mass: not implemented yet (task T113)\n");
}
