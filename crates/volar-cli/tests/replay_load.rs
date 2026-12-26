//! T2786: the top-level `LOAD` of `volar replay` where no recorded session
//! goes (`tests/data/loadcmd` holds those; `replay.rs` checks them).
//!
//! - `a.avl` then `b.avl` of `tests/data/secondload` (T266): the total
//!   forces of AVL's two-load session, not those of `b.avl` alone.
//! - Keystrokes that end where `LOAD` asks for the name exit 1, a file AVL
//!   stops on exits 2 with AVL's reason, both naming the command.
//! - A configuration with more controls than the `.run` file's cases have:
//!   OPER and MODE exit 2 and name the control and the way out; after
//!   `CINI` they run, and without a `.run` file they always did.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

/// `volar replay AVL` of `keys`, in a new folder that holds `files`.
fn replay(avl: &Path, files: &[PathBuf], keys: &str, options: &[&str]) -> Output {
    let dir = std::env::temp_dir().join(format!("volar-replay-load-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in files {
        std::fs::copy(f, dir.join(f.file_name().unwrap())).unwrap();
    }
    std::fs::write(dir.join("case.keys"), keys).unwrap();
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(&dir)
        .arg("replay")
        .arg(avl)
        .arg("case.keys")
        .args(options)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    out
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// The `name = value` pairs of the last FT listing.
fn forces(text: &str) -> Vec<(String, String)> {
    let ft = &text[text.rfind(" Vortex Lattice Output").expect("an FT listing")..];
    let words: Vec<&str> = ft[..ft.find("elevator").unwrap()]
        .split_whitespace()
        .collect();
    words
        .windows(3)
        .filter(|w| w[1] == "=")
        // Round-off of a symmetric state: AVL's sign of zero is its own.
        .map(|w| {
            let zero = w[2].parse().is_ok_and(|x: f64| x == 0.0);
            let value = if zero { "0" } else { w[2] };
            (w[0].to_string(), value.to_string())
        })
        .collect()
}

#[test]
fn the_wing_keeps_the_first_models_flap() {
    let dir = workspace_root().join("tests/data/secondload");
    let rest = "oper\na a 3\nd1 d1 10\nx\nft\n\n\nquit\n";
    let b = [dir.join("b.avl")];
    let two = replay(&dir.join("a.avl"), &b, &format!("load b.avl\n{rest}"), &[]);
    assert_eq!(two.status.code(), Some(0), "{}", text(&two.stderr));
    let log =
        |name: &str| String::from_utf8_lossy(&std::fs::read(dir.join(name)).unwrap()).into_owned();
    let got = forces(&text(&two.stdout));
    assert!(got.len() >= 25, "{got:?}");
    assert_eq!(got, forces(&log("a-then-b.log")));
    assert_ne!(got, forces(&log("b-alone.log")));
    assert!(got.contains(&("CLtot".to_string(), "0.88904".to_string())));
    // `b.avl` over itself has nothing to keep.
    let same = replay(&b[0], &b, &format!("load b\n{rest}"), &[]);
    assert_eq!(forces(&text(&same.stdout)), forces(&log("b-alone.log")));
}

#[test]
fn stops_name_the_command() {
    let plane = runs_dir().join("plane.avl");
    let ended = replay(&plane, &[], "load\n", &[]);
    assert_eq!(ended.status.code(), Some(1));
    assert!(text(&ended.stdout).ends_with(" Enter input filename: plane.avl\n"));
    let err = text(&ended.stderr);
    assert!(err.contains("case.keys") && err.contains("LOAD"), "{err}");

    // More vortices along the chord than AVL's arrays take: AVL stops.
    let dir = workspace_root().join("tests/data/avl-quirks/ndmax");
    let bad = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            std::fs::read(p).is_ok_and(|b| volar_geom::input::load_avl_bytes(&b, &dir).is_err())
        })
        .expect("a file AVL stops on");
    let name = bad.file_name().unwrap().to_str().unwrap();
    let refused = replay(
        &plane,
        std::slice::from_ref(&bad),
        &format!("load {name}\noper\n\nquit\n"),
        &[],
    );
    assert_eq!(refused.status.code(), Some(2));
    let err = text(&refused.stderr);
    for part in [
        "the top-level command \"LOAD\" is not replayed by VOLAR here",
        name,
        "AVL does not load the file",
        "and stops",
    ] {
        assert!(err.contains(part), "{part}: {err}");
    }
}

#[test]
fn run_cases_without_the_new_models_controls() {
    let runs = runs_dir();
    // plane.run constrains three controls, d81.avl has five.
    let mut files: Vec<PathBuf> = std::fs::read_dir(&runs)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "dat"))
        .collect();
    files.push(runs.join("d81.avl"));
    files.push(runs.join("plane.avl"));
    let plane = runs.join("plane.avl");
    for menu in ["oper", "mode"] {
        let out = replay(
            &plane,
            &files,
            &format!("load d81.avl\n{menu}\n\nquit\n"),
            &[],
        );
        assert_eq!(out.status.code(), Some(2), "{menu}");
        let err = text(&out.stderr);
        for part in [
            &format!("{:?}", menu.to_uppercase()) as &str,
            "run case 1 has no constraint of d81.avl for control 4",
            "CASE or CINI after LOAD",
        ] {
            assert!(err.contains(part), "{menu}, {part}: {err}");
        }
        assert!(text(&out.stdout).contains(" Existing run cases will be used.\n"));
        let set_up = replay(
            &plane,
            &files,
            &format!("load d81.avl\ncini\n{menu}\n\nquit\n"),
            &[],
        );
        assert_eq!(set_up.status.code(), Some(0), "{}", text(&set_up.stderr));
        // Back on the first model the cases fit again.
        let back = replay(
            &plane,
            &files,
            &format!("load d81.avl\nload plane.avl\n{menu}\n\nquit\n"),
            &[],
        );
        assert_eq!(back.status.code(), Some(0), "{}", text(&back.stderr));
    }
}
