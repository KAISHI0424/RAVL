//! T132: shell completions and man pages of `ravl`. Every completion script
//! is for the `ravl` command and offers every subcommand and every long
//! option; the man pages match the snapshots in `tests/data/man`
//! (refresh with `cargo run -p ravl-xtask -- man crates/ravl-xtask/tests/data/man`
//! after changing the command line, and review the diff).

use std::path::PathBuf;
use std::process::Command;

use clap_complete::Shell;
use ravl_xtask::{SHELLS, command, completion, completion_file_name, man_pages, write_assets};

/// (subcommand, its long options) for every subcommand users run.
fn subcommands() -> Vec<(String, Vec<String>)> {
    command()
        .get_subcommands()
        .map(|s| {
            let longs = s
                .get_arguments()
                .filter_map(|a| a.get_long().map(str::to_string))
                .collect();
            (s.get_name().to_string(), longs)
        })
        .collect()
}

#[test]
fn the_command_line_is_the_programs() {
    // The generator documents what `ravl` parses: check, mass, fmt,
    // runcases, stl, diff-mrf, solve, derivs, hinge, modes, trim and shear, with check's four flags, mass's --avl and
    // --json, runcases' --avl and --json, stl's options and diff-mrf's
    // --tol, and solve's --case, --alpha, --beta, --mach, --control,
    // --surfaces, --strips, --elements, --bodies, --json, --mrf and --trace, and derivs's
    // --case, --alpha, --beta, --mach, --control and --body, and hinge's
    // --case and overrides, modes' --case, trim's --case and overrides, and shear's
    // --case, overrides, --mrf and --json.
    assert_eq!(
        subcommands(),
        [
            (
                "check".to_string(),
                vec![
                    "json".into(),
                    "controls".into(),
                    "designs".into(),
                    "limits".into(),
                    "names".into(),
                    "solve".into(),
                    "polars".into()
                ]
            ),
            (
                "mass".to_string(),
                vec!["avl".into(), "json".into(), "apparent".into()]
            ),
            ("fmt".to_string(), vec!["check".into(), "write".into()]),
            (
                "runcases".to_string(),
                vec![
                    "avl".into(),
                    "json".into(),
                    "needs-trim".into(),
                    "case".into()
                ]
            ),
            (
                "stl".to_string(),
                vec![
                    "output".into(),
                    "format".into(),
                    "ascii".into(),
                    "chord-points".into(),
                    "sharp-te".into(),
                    "body-points".into(),
                    "scale".into(),
                    "info".into()
                ]
            ),
            ("diff-mrf".to_string(), vec!["tol".into()]),
            (
                "solve".to_string(),
                vec![
                    "case".into(),
                    "run".into(),
                    "alpha".into(),
                    "beta".into(),
                    "mach".into(),
                    "control".into(),
                    "design".into(),
                    "polars".into(),
                    "surfaces".into(),
                    "strips".into(),
                    "elements".into(),
                    "bodies".into(),
                    "json".into(),
                    "mrf".into(),
                    "trace".into(),
                    "timing".into(),
                    "listing".into(),
                    "output".into(),
                    "force".into(),
                    "quiet".into()
                ]
            ),
            (
                "derivs".to_string(),
                vec![
                    "case".into(),
                    "run".into(),
                    "alpha".into(),
                    "beta".into(),
                    "mach".into(),
                    "control".into(),
                    "design".into(),
                    "body".into(),
                    "mixed".into(),
                    "alpha-dot".into(),
                    "mrf".into(),
                    "polars".into(),
                    "json".into(),
                    "output".into(),
                    "force".into(),
                    "quiet".into()
                ]
            ),
            (
                "hinge".to_string(),
                vec![
                    "case".into(),
                    "run".into(),
                    "alpha".into(),
                    "beta".into(),
                    "mach".into(),
                    "control".into(),
                    "design".into(),
                    "mrf".into(),
                    "polars".into(),
                    "json".into(),
                    "output".into(),
                    "force".into(),
                    "quiet".into()
                ]
            ),
            (
                "modes".to_string(),
                vec![
                    "case".into(),
                    "json".into(),
                    "eig".into(),
                    "table".into(),
                    "approximate".into(),
                    "rate-terms".into(),
                    "polars".into(),
                    "animate".into(),
                    "dt-frame".into(),
                    "movie-time".into(),
                    "quiet".into()
                ]
            ),
            (
                "trim".to_string(),
                vec![
                    "case".into(),
                    "run".into(),
                    "alpha".into(),
                    "beta".into(),
                    "mach".into(),
                    "control".into(),
                    "design".into(),
                    "max-iterations".into(),
                    "polars".into(),
                    "cl".into(),
                    "mrf".into(),
                    "json".into(),
                    "output".into(),
                    "force".into(),
                    "quiet".into()
                ]
            ),
            (
                "shear".to_string(),
                vec![
                    "case".into(),
                    "run".into(),
                    "alpha".into(),
                    "beta".into(),
                    "mach".into(),
                    "control".into(),
                    "design".into(),
                    "mrf".into(),
                    "polars".into(),
                    "json".into(),
                    "output".into(),
                    "force".into(),
                    "quiet".into()
                ]
            ),
            (
                "run".to_string(),
                vec![
                    "avl".into(),
                    "json".into(),
                    "polars".into(),
                    "design".into(),
                    "output".into(),
                    "force".into(),
                    "quiet".into()
                ]
            ),
            (
                "loads".to_string(),
                vec![
                    "case".into(),
                    "run".into(),
                    "q".into(),
                    "polars".into(),
                    "design".into(),
                    "json".into(),
                    "resultant".into(),
                    "output".into(),
                    "force".into()
                ]
            ),
            (
                "grid".to_string(),
                vec![
                    "case".into(),
                    "run".into(),
                    "design".into(),
                    "vary".into(),
                    "states".into(),
                    "fast".into(),
                    "polars".into(),
                    "derivatives".into(),
                    "json".into(),
                    "timing".into(),
                    "output".into(),
                    "force".into(),
                    "quiet".into()
                ]
            ),
            (
                "response".to_string(),
                vec![
                    "case".into(),
                    "control".into(),
                    "gust".into(),
                    "step".into(),
                    "doublet".into(),
                    "time".into(),
                    "dt".into(),
                    "degrees".into(),
                    "approximate".into(),
                    "rate-terms".into(),
                    "quiet".into()
                ]
            ),
            (
                "locus".to_string(),
                vec![
                    "case".into(),
                    "speed".into(),
                    "level".into(),
                    "mass".into(),
                    "approximate".into(),
                    "rate-terms".into(),
                    "quiet".into()
                ]
            ),
            (
                "polars".to_string(),
                vec![
                    "case".into(),
                    "run".into(),
                    "polars".into(),
                    "strips".into(),
                    "alpha".into(),
                    "mach".into(),
                    "beta".into(),
                    "control".into(),
                    "design".into(),
                    "timing".into(),
                    "output".into(),
                    "force".into(),
                    "json".into(),
                    "quiet".into()
                ]
            ),
            ("replay".to_string(), vec!["dir".into(), "check".into()]),
            ("completions".to_string(), vec![]),
        ]
    );
}

#[test]
fn every_completion_offers_every_subcommand_and_option() {
    let subs = subcommands();
    for shell in SHELLS {
        let text = String::from_utf8(completion(shell)).unwrap();
        assert!(text.len() > 1000, "{shell}: {} bytes", text.len());
        let marker = match shell {
            Shell::Bash => "complete -F _ravl -o nosort -o bashdefault -o default ravl",
            Shell::Zsh => "#compdef ravl",
            Shell::Fish => "complete -c ravl ",
            Shell::PowerShell => "Register-ArgumentCompleter -Native -CommandName 'ravl'",
            _ => unreachable!(),
        };
        assert!(text.contains(marker), "{shell}: no {marker:?}");
        for (name, longs) in &subs {
            assert!(
                text.contains(name.as_str()),
                "{shell}: no subcommand {name}"
            );
            for long in longs {
                let option = match shell {
                    Shell::Fish => format!("-l {long}"),
                    _ => format!("--{long}"),
                };
                assert!(text.contains(&option), "{shell}: no {option} for {name}");
            }
        }
        for global in ["help", "version"] {
            let option = match shell {
                Shell::Fish => format!("-l {global}"),
                _ => format!("--{global}"),
            };
            assert!(text.contains(&option), "{shell}: no {option}");
        }
    }
}

fn snapshot_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/man")
}

#[test]
fn man_pages_match_the_snapshots() {
    let pages = man_pages().unwrap();
    let names: Vec<&str> = pages.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "ravl.1",
            "ravl-check.1",
            "ravl-mass.1",
            "ravl-fmt.1",
            "ravl-runcases.1",
            "ravl-stl.1",
            "ravl-diff-mrf.1",
            "ravl-solve.1",
            "ravl-derivs.1",
            "ravl-hinge.1",
            "ravl-modes.1",
            "ravl-trim.1",
            "ravl-shear.1",
            "ravl-run.1",
            "ravl-loads.1",
            "ravl-grid.1",
            "ravl-response.1",
            "ravl-locus.1",
            "ravl-polars.1",
            "ravl-replay.1",
            "ravl-completions.1",
            "ravl-help.1"
        ]
    );
    let mut on_disk: Vec<String> = std::fs::read_dir(snapshot_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    on_disk.sort();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(on_disk, sorted, "stale or missing snapshots");
    for (name, text) in &pages {
        let want = std::fs::read_to_string(snapshot_dir().join(name))
            .unwrap()
            .replace("\r\n", "\n");
        assert_eq!(String::from_utf8(text.clone()).unwrap(), want, "{name}");
    }
}

#[test]
fn main_page_names_version_avl_and_license() {
    let pages = man_pages().unwrap();
    let main = String::from_utf8(pages[0].1.clone()).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    assert!(main.contains(&format!(".TH ravl 1  \"ravl {version}\"")));
    assert!(main.contains("Rust port of AVL 3.52 (Mark Drela and Harold Youngren, MIT)"));
    assert!(main.contains("License GPL\\-3.0\\-or\\-later"));
    for (name, _) in subcommands() {
        // Man pages escape every `-` (diff-mrf too).
        let escaped = name.replace('-', "\\-");
        assert!(main.contains(&format!("ravl\\-{escaped}(1)")), "{name}");
    }
}

fn xtask() -> Command {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
}

#[test]
fn xtask_writes_every_asset() {
    let dir = std::env::temp_dir().join(format!("ravl-xtask-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let out = xtask().arg("assets").arg(&dir).output().unwrap();
    assert!(out.status.success());
    assert_eq!(out.stderr, b"");
    let listed: Vec<String> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    let names = [
        "ravl.bash",
        "_ravl",
        "ravl.fish",
        "_ravl.ps1",
        "ravl.1",
        "ravl-check.1",
        "ravl-mass.1",
        "ravl-fmt.1",
        "ravl-runcases.1",
        "ravl-stl.1",
        "ravl-diff-mrf.1",
        "ravl-solve.1",
        "ravl-derivs.1",
        "ravl-hinge.1",
        "ravl-modes.1",
        "ravl-trim.1",
        "ravl-shear.1",
        "ravl-run.1",
        "ravl-loads.1",
        "ravl-grid.1",
        "ravl-response.1",
        "ravl-locus.1",
        "ravl-polars.1",
        "ravl-replay.1",
        "ravl-completions.1",
        "ravl-help.1",
    ];
    let expected: Vec<String> = names
        .iter()
        .map(|n| dir.join(n).display().to_string())
        .collect();
    assert_eq!(listed, expected);
    for shell in SHELLS {
        let file = std::fs::read(dir.join(completion_file_name(shell))).unwrap();
        assert_eq!(file, completion(shell), "{shell}");
    }
    for (name, text) in man_pages().unwrap() {
        assert_eq!(std::fs::read(dir.join(&name)).unwrap(), text, "{name}");
    }
    // The library call writes the same files.
    let again = write_assets(&dir).unwrap();
    assert_eq!(again.len(), names.len());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn xtask_usage_errors() {
    for args in [
        &[][..],
        &["assets"][..],
        &["build", "x"][..],
        &["man", "a", "b"][..],
        &["cli-docs"][..],
        &["cli-docs", "a", "b"][..],
    ] {
        let out = xtask().args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert_eq!(out.stdout, b"");
        assert_eq!(
            String::from_utf8(out.stderr).unwrap(),
            "usage: cargo run -p ravl-xtask -- (assets | man) <dir>\n       \
             cargo run -p ravl-xtask -- cli-docs <file>\n"
        );
    }
}

#[test]
fn xtask_reports_write_errors() {
    // A file where the folder should be.
    let file = std::env::temp_dir().join(format!("ravl-xtask-file-{}", std::process::id()));
    std::fs::write(&file, "x").unwrap();
    for task in ["assets", "man"] {
        let out = xtask().arg(task).arg(&file).output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{task}");
        assert_eq!(out.stdout, b"");
        let err = String::from_utf8(out.stderr).unwrap();
        assert!(err.starts_with(&format!("xtask {task}: ")), "{err}");
        assert!(err.ends_with('\n') && err.lines().count() == 1, "{err}");
    }
    std::fs::remove_file(&file).unwrap();
}
