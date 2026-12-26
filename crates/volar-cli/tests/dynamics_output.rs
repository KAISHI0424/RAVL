//! T1522: `volar modes`, `volar response` and `volar locus` take `-o,
//! --output FILE` (with `--force`) as the listings do (T904): the file
//! holds exactly what stdout would (text, `--table` and `--json`), stdout
//! stays empty, and an existing file is refused before any work (exit 1,
//! T1523: `volar CMD: FILE exists; add --force to replace it`, as the
//! listings, grid and polars say it) unless `--force`.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::runs_dir;

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn output_files_hold_the_stdout() {
    let d = std::env::temp_dir().join(format!(
        "volar-dynamics-output-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in [
        "plane.avl",
        "plane.run",
        "plane.mass",
        "vanilla.avl",
        "vanilla.run",
        "vanilla.mass",
    ] {
        if runs_dir().join(f).is_file() {
            std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
        }
    }
    let runs: [&[&str]; 9] = [
        &["modes", "plane.avl"],
        &["modes", "plane.avl", "--json"],
        &["modes", "plane.avl", "--table"],
        &[
            "response",
            "vanilla.avl",
            "--control",
            "elevator",
            "--step",
            "1",
        ],
        &[
            "response",
            "vanilla.avl",
            "--control",
            "elevator",
            "--step",
            "1",
            "--json",
        ],
        &["bode", "vanilla.avl", "--control", "elevator"],
        &["bode", "vanilla.avl", "--gust", "w", "--json"],
        &["locus", "vanilla.avl", "--speed", "10:20:5"],
        &["locus", "vanilla.avl", "--speed", "10:20:5", "--json"],
    ];
    for (k, args) in runs.iter().enumerate() {
        let plain = volar(&d, args);
        assert_eq!(plain.status.code(), Some(0), "{args:?}");
        assert!(!plain.stdout.is_empty(), "{args:?}");
        let file = format!("out{k}.txt");
        for flag in ["-o", "--output"] {
            let _ = std::fs::remove_file(d.join(&file));
            let out = volar(&d, &[args, &[flag, &file][..]].concat());
            assert_eq!(out.status.code(), Some(0), "{args:?} {flag}");
            assert!(out.stdout.is_empty(), "{args:?} {flag}");
            assert_eq!(
                std::fs::read(d.join(&file)).unwrap(),
                plain.stdout,
                "{args:?} {flag}"
            );
        }
        // The file exists now: refused, then replaced with --force.
        std::fs::write(d.join(&file), "old").unwrap();
        let refused = volar(&d, &[args, &["-o", &file][..]].concat());
        assert_eq!(refused.status.code(), Some(1), "{args:?}");
        let err = String::from_utf8_lossy(&refused.stderr);
        // T1523: refused before any work, as the listings refuse it.
        assert_eq!(
            err,
            format!(
                "volar {}: {file} exists; add --force to replace it\n",
                args[0]
            ),
            "{args:?}"
        );
        assert!(refused.stdout.is_empty());
        assert_eq!(std::fs::read(d.join(&file)).unwrap(), b"old");
        let forced = volar(&d, &[args, &["-o", &file, "--force"][..]].concat());
        assert_eq!(forced.status.code(), Some(0), "{args:?}");
        assert_eq!(
            std::fs::read(d.join(&file)).unwrap(),
            plain.stdout,
            "{args:?}"
        );
    }
    // --force needs --output.
    let usage = volar(&d, &["modes", "plane.avl", "--force"]);
    assert_eq!(usage.status.code(), Some(2));
    let _ = std::fs::remove_dir_all(&d);
}
