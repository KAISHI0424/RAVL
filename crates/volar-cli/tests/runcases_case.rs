//! T918: `volar runcases --case N` prints only the run cases asked for
//! (lists and ranges as in T907), text and `--json`.
//!
//! - vanilla and supra (5 cases each): `--case k` for each k, put
//!   together in order, equals the full listing byte for byte, and each is
//!   a block of it; `--case 4,2` and `--case 2-3` are those blocks in that
//!   order; `--json --case 4,2` lists the full JSON's cases 4 and 2.
//! - A case past the file: the exact message (text and JSON), exit 1.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_testdata::runs_dir;

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn cases_are_blocks_of_the_full_listing() {
    let dir = runs_dir();
    for name in ["vanilla", "supra"] {
        let run = format!("{name}.run");
        let full = volar(&dir, &["runcases", &run]);
        assert_eq!(full.status.code(), Some(0));
        let one: Vec<Vec<u8>> = (1..=5)
            .map(|k| {
                let out = volar(&dir, &["runcases", &run, "--case", &k.to_string()]);
                assert_eq!(out.status.code(), Some(0), "{name} {k}");
                assert_eq!(out.stderr, full.stderr, "{name} {k}");
                assert!(
                    text(&out.stdout).starts_with(&format!(
                        "\n ---------------------------------------------\n Run case  {k}:"
                    )),
                    "{name} {k}"
                );
                out.stdout
            })
            .collect();
        assert!(one.concat() == full.stdout, "{name}");
        let all = volar(&dir, &["runcases", &run, "--case", "all"]);
        assert_eq!(all.stdout, full.stdout);
        let list = volar(&dir, &["runcases", &run, "--case", "4,2"]);
        assert!(
            list.stdout == [one[3].clone(), one[1].clone()].concat(),
            "{name}"
        );
        let range = volar(&dir, &["runcases", &run, "--case", "2-3"]);
        assert!(range.stdout == one[1..3].concat(), "{name}");
        let json_all: Value =
            serde_json::from_slice(&volar(&dir, &["runcases", &run, "--json"]).stdout).unwrap();
        let json: Value = serde_json::from_slice(
            &volar(&dir, &["runcases", &run, "--json", "--case", "4,2"]).stdout,
        )
        .unwrap();
        assert_eq!(json["cases"].as_array().unwrap().len(), 2);
        assert_eq!(json["cases"][0], json_all["cases"][3]);
        assert_eq!(json["cases"][1], json_all["cases"][1]);
        for key in ["file", "avl", "status", "latin1", "warnings"] {
            assert_eq!(json[key], json_all[key], "{key}");
        }
    }
}

#[test]
fn a_case_past_the_file() {
    let dir = runs_dir();
    let out = volar(&dir, &["runcases", "vanilla.run", "--case", "2,9"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(
        text(&out.stderr),
        "volar runcases: vanilla.run: run case 9 does not exist (5 read)\n"
    );
    let out = volar(&dir, &["runcases", "vanilla.run", "--case", "9", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stdout),
        "{\"error\":{\"line\":null,\"message\":\"vanilla.run: run case 9 does not exist (5 \
         read)\"},\"file\":\"vanilla.run\",\"status\":\"error\"}\n"
    );
    let out = volar(&dir, &["runcases", "vanilla.run", "--case", "0"]);
    assert_eq!(out.status.code(), Some(2));
}
