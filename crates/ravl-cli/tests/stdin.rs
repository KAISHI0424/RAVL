//! T629: `-` reads the input from standard input for `ravl check` and
//! `ravl mass`.
//!
//! - b737 (AFILE), bd (BFILE and AFILE) and vanilla (AFILE) checked from stdin
//!   in the sample folder give the file-path run's output, with `-` for the
//!   name, in every output mode.
//! - AFILE/BFILE paths are then relative to the current folder: from
//!   another folder that holds only the shape files, stdin gives the same.
//! - `ravl mass -` gives the file-path run's summary (with `--avl` for the
//!   reference point, which stdin can't pair by name); without `--avl` it
//!   notes the 0 0 0 reference point.
//! - Empty standard input is an exact error (exit 1), in text and JSON.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use ravl_testdata::runs_dir;

fn ravl(dir: &Path, args: &[&str], stdin: Option<Vec<u8>>) -> Output {
    let mut c = Command::cargo_bin("ravl").unwrap();
    c.current_dir(dir).args(args);
    c.write_stdin(stdin.unwrap_or_default());
    c.output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// `out`'s text with the file name `name` written as `-`, as the stdin run
/// names it. The file-path run's `.run` lines (T628) and `.mass` lines and
/// JSON `mass` object (T298) are dropped: stdin has no file name to pair a
/// `.run` or `.mass` file with.
fn as_stdin(s: &str, name: &str) -> String {
    let stem = name.strip_suffix(".avl").unwrap_or(name);
    let (run, mass) = (format!("{stem}.run:"), format!("{stem}.mass:"));
    let s: String = s
        .split_inclusive('\n')
        .filter(|l| !l.starts_with(&run) && !l.starts_with(&mass))
        .map(|l| match serde_json::from_str::<serde_json::Value>(l) {
            // `ravl check`'s `mass` object (`ravl mass` has a `mass` number).
            Ok(serde_json::Value::Object(mut o))
                if o.get("mass").is_some_and(serde_json::Value::is_object) =>
            {
                o.remove("mass");
                format!("{}\n", serde_json::Value::Object(o))
            }
            _ => l.to_string(),
        })
        .collect();
    s.replace(&format!("{name}:"), "-:")
        .replace(&format!("\"file\":\"{name}\""), "\"file\":\"-\"")
}

#[test]
fn check_from_stdin() {
    let dir = runs_dir();
    for name in ["b737.avl", "bd.avl", "vanilla.avl"] {
        let bytes = std::fs::read(dir.join(name)).unwrap();
        for extra in [
            &[][..],
            &["--json"][..],
            &["--controls", "--limits", "--names"][..],
            &["--json", "--controls", "--limits"][..],
        ] {
            let mut by_path = vec!["check"];
            by_path.extend_from_slice(extra);
            let mut by_stdin = by_path.clone();
            by_path.push(name);
            by_stdin.push("-");
            let want = ravl(&dir, &by_path, None);
            let got = ravl(&dir, &by_stdin, Some(bytes.clone()));
            assert_eq!(got.status.code(), Some(0), "{name} {extra:?}");
            assert_eq!(got.status.code(), want.status.code(), "{name} {extra:?}");
            assert_eq!(
                text(&got.stdout),
                as_stdin(&text(&want.stdout), name),
                "{name} {extra:?}"
            );
            assert_eq!(
                text(&got.stderr),
                as_stdin(&text(&want.stderr), name),
                "{name} {extra:?}"
            );
        }
    }
}

#[test]
fn shape_files_come_from_the_current_folder() {
    let scratch = std::env::temp_dir().join(format!("ravl-stdin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();
    let dir = runs_dir();
    for (name, shapes) in [
        (
            "bd.avl",
            &["fuseBD.dat", "ag35.dat", "ag36.dat", "ag37.dat"][..],
        ),
        ("vanilla.avl", &["sd7037.dat"][..]),
    ] {
        let bytes = std::fs::read(dir.join(name)).unwrap();
        // Without the shape files the file reads differently.
        let empty = ravl(&scratch, &["check", "-"], Some(bytes.clone()));
        let want = ravl(&dir, &["check", name], None);
        assert_ne!(
            (text(&empty.stdout), text(&empty.stderr)),
            (text(&want.stdout), as_stdin(&text(&want.stderr), name)),
            "{name}"
        );
        for s in shapes {
            std::fs::copy(dir.join(s), scratch.join(s)).unwrap();
        }
        let got = ravl(&scratch, &["check", "-"], Some(bytes));
        assert_eq!(got.status.code(), want.status.code(), "{name}");
        assert_eq!(
            text(&got.stdout),
            as_stdin(&text(&want.stdout), name),
            "{name}"
        );
        assert_eq!(
            text(&got.stderr),
            as_stdin(&text(&want.stderr), name),
            "{name}"
        );
    }
    std::fs::remove_dir_all(&scratch).unwrap();
}

#[test]
fn mass_from_stdin() {
    let dir = runs_dir();
    for stem in ["b737", "bd", "supra"] {
        let mass = format!("{stem}.mass");
        let avl = format!("{stem}.avl");
        let bytes = std::fs::read(dir.join(&mass)).unwrap();
        for json in [false, true] {
            let mut by_path = vec!["mass", mass.as_str()];
            let mut by_stdin = vec!["mass", "-", "--avl", avl.as_str()];
            if json {
                by_path.push("--json");
                by_stdin.push("--json");
            }
            let want = ravl(&dir, &by_path, None);
            let got = ravl(&dir, &by_stdin, Some(bytes.clone()));
            assert_eq!(got.status.code(), Some(0), "{stem} {json}");
            assert_eq!(
                text(&got.stdout),
                as_stdin(&text(&want.stdout), &mass),
                "{stem} {json}"
            );
            assert_eq!(
                text(&got.stderr),
                as_stdin(&text(&want.stderr), &mass),
                "{stem} {json}"
            );
        }
        // Without --avl: no pairing, a 0 0 0 reference point.
        let got = ravl(&dir, &["mass", "-"], Some(bytes.clone()));
        let want = ravl(&dir, &["mass", &mass, "--avl", "no-such.avl"], None);
        assert_eq!(got.status.code(), Some(0), "{stem}");
        assert!(
            text(&got.stderr).ends_with("-: note: no .avl file, so the reference point is 0 0 0\n"),
            "{stem}: {}",
            text(&got.stderr)
        );
        assert_eq!(want.status.code(), Some(1), "{stem}");
        let json = ravl(&dir, &["mass", "-", "--json"], Some(bytes));
        assert!(text(&json.stdout).starts_with("{\"avl\":null,"), "{stem}");
    }
}

#[test]
fn empty_stdin() {
    let dir = runs_dir();
    for (args, stdout, stderr) in [
        (
            &["check", "-"][..],
            "",
            "ravl check: can't read -: standard input is empty\n",
        ),
        (
            &["check", "--json", "-"][..],
            "{\"error\":{\"column\":null,\"line\":null,\"message\":\"can't read -: standard input is empty\"},\"file\":\"-\",\"status\":\"error\"}",
            "",
        ),
        (
            &["mass", "-"][..],
            "",
            "ravl mass: can't read -: standard input is empty\n",
        ),
    ] {
        let out = ravl(&dir, args, None);
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        assert_eq!(text(&out.stdout).trim_end(), stdout, "{args:?}");
        assert_eq!(text(&out.stderr), stderr, "{args:?}");
    }
    let out = ravl(&dir, &["mass", "--json", "-"], None);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out.stdout).contains("\"can't read -: standard input is empty\""),
        "{}",
        text(&out.stdout)
    );
}
