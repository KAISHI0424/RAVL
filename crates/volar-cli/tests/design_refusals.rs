//! T1265: every subcommand that takes `--design` refuses a name the
//! configuration doesn't have with one line on stderr, exit code 1 and
//! nothing on stdout, as docs/cli-exit-codes.md's rows say: test.avl
//! (`polar.avl`, no design variables) says it has none, a copy with a
//! `DESIGN twist 1.0` line on its wing tip (`design.avl`) lists `twist`.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

fn scratch() -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-design-refusals-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    // Windows checks text files out with CRLF line ends.
    let avl = std::fs::read_to_string(runs_dir().join("test.avl"))
        .unwrap()
        .replace("\r\n", "\n");
    let tip = "0.2     5.0    1.0     0.6     0.0   0          0\n";
    assert_eq!(avl.matches(tip).count(), 1);
    std::fs::write(d.join("polar.avl"), &avl).unwrap();
    std::fs::write(
        d.join("design.avl"),
        avl.replace(tip, &format!("{tip}DESIGN\ntwist 1.0\n")),
    )
    .unwrap();
    std::fs::copy(runs_dir().join("sd7037.dat"), d.join("sd7037.dat")).unwrap();
    let data = workspace_root().join("tests/data/polars");
    for name in ["polar", "design"] {
        for ext in ["run", "polars"] {
            std::fs::copy(
                data.join(format!("test.{ext}")),
                d.join(format!("{name}.{ext}")),
            )
            .unwrap();
        }
    }
    for f in ["root.csv", "tip.csv"] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    d
}

fn refusal(dir: &Path, args: &[&str]) -> String {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{args:?}");
    assert!(out.stdout.is_empty(), "{args:?}");
    String::from_utf8(out.stderr).unwrap()
}

#[test]
fn every_design_subcommand_refuses_unknown_names() {
    let d = scratch();
    for (sub, extra) in [
        ("solve", &[][..]),
        ("derivs", &[]),
        ("hinge", &[]),
        ("trim", &[]),
        ("shear", &[]),
        ("grid", &["--vary", "alpha=0:2:2"]),
        ("polars", &["--alpha", "0"]),
        ("loads", &[]),
        ("run", &[]),
    ] {
        let file = |name: &str| {
            if sub == "run" {
                format!("{name}.run")
            } else {
                format!("{name}.avl")
            }
        };
        let (plain, twisted) = (file("polar"), file("design"));
        let none = refusal(
            &d,
            &[&[sub, plain.as_str()][..], extra, &["--design", "twist=1"]].concat(),
        );
        assert_eq!(
            none,
            format!(
                "volar {sub}: --design twist=1: polar.avl has no design variable named \
                 \"twist\" (it has none)\n"
            )
        );
        let unknown = refusal(
            &d,
            &[
                &[sub, twisted.as_str()][..],
                extra,
                &["--design", "camber=1"],
            ]
            .concat(),
        );
        assert_eq!(
            unknown,
            format!(
                "volar {sub}: --design camber=1: design.avl has no design variable named \
                 \"camber\" (its design variables: twist)\n"
            )
        );
    }
}
