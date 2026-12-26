//! T2777: a model whose surfaces have no vortex elements (`Nchordwise` 0).
//! `volar check` says so in a note, the solving commands print AVL's text
//! (`volar-aero`'s `empty_strips_listings` compares the listings), and the
//! commands that need modes, where AVL stops with a segmentation fault,
//! refuse in one line. A model with a vortex, or with bodies only, gets none
//! of it. T3085: a surface without one beside others that have some has a
//! note of its own, also with an image and for a negative number, and
//! `volar check --json` names every such surface; none of AVL's samples.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const HEAD: &str = "T\n0.0\n0 0 0.0\n4.0 1.0 4.0\n0.0 0.0 0.0\n";
const WING: &str = "SURFACE\nWing\n4 1.0 6 1.0\nSECTION\n0.0 0.0 0 1 0\nSECTION\n0.1 2.0 0 0.6 0\n";
const BODY: &str = "BODY\nFuse\n12 1.0\nBFILE\nb.dat\n";
const WHAT: &str = "no surface has vortex elements (Nchordwise is 0)";

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_volar"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

/// `empty.avl` (the recorded `all-empty` tail), the same with a wing or a
/// body or both, a body alone, and each one's `.run` file.
fn set_up(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-no-vortices-{name}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let root = volar_testdata::workspace_root();
    let tail = std::fs::read_to_string(root.join("tests/data/empty-strips/all-empty.avl")).unwrap();
    assert!(tail.starts_with(HEAD));
    let run = std::fs::read_to_string(root.join("tests/data/polars/section.run")).unwrap();
    let run = run.replace("\r\n", "\n");
    let rate = " rb/2V        ->  rb/2V       =   0.00000    \n";
    assert!(run.contains(rate));
    let with_control = run.replace(
        rate,
        &format!("{rate} elevator     ->  elevator    =   2.00000    \n"),
    );
    let write = |file: &str, text: &str| std::fs::write(dir.join(file), text).unwrap();
    for (stem, avl, run) in [
        ("empty", tail.clone(), &with_control),
        ("wing", format!("{tail}{WING}"), &with_control),
        ("both", format!("{tail}{BODY}"), &with_control),
        ("body", format!("{HEAD}{BODY}"), &run),
    ] {
        write(&format!("{stem}.avl"), &avl);
        write(&format!("{stem}.run"), run);
    }
    write("b.dat", "fuse\n1 0\n0.5 0.1\n0 0\n0.5 -0.1\n1 0\n");
    dir
}

#[test]
fn check_notes_it() {
    let dir = set_up("check");
    for (stem, noted) in [
        ("empty", true),
        ("both", true),
        ("wing", false),
        ("body", false),
    ] {
        let out = volar(&dir, &["check", &format!("{stem}.avl")]);
        assert_eq!(out.status.code(), Some(0), "{stem}: {}", text(&out.stderr));
        let out = text(&out.stdout);
        let note = format!(
            "{stem}.avl: note: {WHAT}: the surfaces carry no load and the far field is NaN, as in AVL\n"
        );
        assert_eq!(out.matches(&note).count(), usize::from(noted), "{out}");
        assert_eq!(out.contains(WHAT), noted, "{out}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// The text's notes on empty surfaces, and the JSON's names.
fn noted(dir: &Path, file: &str) -> (Vec<String>, Option<serde_json::Value>) {
    let out = volar(dir, &["check", file]);
    assert_eq!(out.status.code(), Some(0), "{file}: {}", text(&out.stderr));
    let out = String::from_utf8_lossy(&out.stdout).into_owned();
    let notes = out.lines().filter(|l| l.contains("carr"));
    let notes = notes.map(str::to_string).collect();
    let out = volar(dir, &["check", "--json", file]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    (notes, v.get("empty_surfaces").cloned())
}

#[test]
fn check_names_each_empty_surface() {
    let dir = set_up("each");
    let one = |file: &str, name: &str| {
        format!(
            "{file}: note: surface `{name}` has no vortex elements (Nchordwise is below 1): \
             it carries no load, as in AVL"
        )
    };
    let all = |file: &str| {
        format!(
            "{file}: note: {WHAT}: the surfaces carry no load and the far field is NaN, as in AVL"
        )
    };
    let wing = |name: &str, spacing: &str| {
        WING.replace("Wing", name)
            .replace("4 1.0 6 1.0\n", &format!("{spacing}\n"))
    };
    let mirrored = "-3 1.0 6 1.0\nYDUPLICATE\n0.0";
    let (full, none) = ("4 1.0 6 1.0", "0 1.0 6 1.0");
    let cases = [
        ("full.avl", [full, full], vec![], vec![]),
        (
            "fin.avl",
            [full, none],
            vec![one("fin.avl", "Fin")],
            vec!["Fin"],
        ),
        (
            "left.avl",
            [mirrored, full],
            vec![one("left.avl", "Wing")],
            vec!["Wing"],
        ),
        (
            "two.avl",
            [none, mirrored],
            vec![all("two.avl")],
            vec!["Wing", "Fin"],
        ),
    ];
    for (file, [a, b], notes, names) in cases {
        let avl = format!("{HEAD}{}{}", wing("Wing", a), wing("Fin", b));
        std::fs::write(dir.join(file), avl).unwrap();
        let json = (!names.is_empty()).then(|| serde_json::json!(names));
        assert_eq!(noted(&dir, file), (notes, json), "{file}");
    }
    // Two empty ones beside a third: a line each, in the file's order.
    let avl = [HEAD, &wing("A", none), &wing("B", full), &wing("C", none)].concat();
    std::fs::write(dir.join("three.avl"), avl).unwrap();
    let notes = vec![one("three.avl", "A"), one("three.avl", "C")];
    let names = serde_json::json!(["A", "C"]);
    assert_eq!(noted(&dir, "three.avl"), (notes, Some(names)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn no_sample_has_an_empty_surface() {
    let dir = volar_testdata::runs_dir();
    let names = std::fs::read_dir(&dir).unwrap();
    let names = names.map(|e| e.unwrap().file_name().into_string().unwrap());
    let mut files: Vec<String> = names.filter(|n| n.ends_with(".avl")).collect();
    files.sort();
    assert!(files.len() > 20);
    for file in &files {
        assert_eq!(noted(&dir, file), (vec![], None), "{file}");
    }
}

#[test]
fn modes_are_refused() {
    let dir = set_up("modes");
    let commands: [(&str, &[&str]); 6] = [
        ("modes", &[]),
        ("modes", &["--json"]),
        ("modes", &["--approximate"]),
        ("locus", &["--speed", "10:20:2"]),
        ("bode", &["--control", "elevator"]),
        ("response", &["--step", "1", "--control", "elevator"]),
    ];
    for (command, args) in commands {
        for stem in ["empty", "both"] {
            let file = format!("{stem}.avl");
            let out = volar(&dir, &[&[command, file.as_str()], args].concat());
            assert_eq!(out.status.code(), Some(1), "{command} {stem} {args:?}");
            assert_eq!(text(&out.stdout), "", "{command} {stem} {args:?}");
            assert_eq!(
                text(&out.stderr),
                format!("volar {command}: {WHAT}, so there are no modes\n"),
                "{stem} {args:?}"
            );
        }
        let out = volar(&dir, &[&[command, "wing.avl"], args].concat());
        assert_eq!(
            out.status.code(),
            Some(0),
            "{command} {args:?}: {}",
            text(&out.stderr)
        );
        assert!(!text(&out.stdout).contains("NaN"), "{command} {args:?}");
    }
    let out = volar(&dir, &["modes", "body.avl"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let _ = std::fs::remove_dir_all(dir);
}

/// The solving commands still run, with a zero derivative for the control.
#[test]
fn solves_run() {
    let dir = set_up("solve");
    for command in ["solve", "derivs", "hinge", "shear", "loads"] {
        for json in [false, true] {
            let args = [
                &[command, "empty.avl"][..],
                if json { &["--json"] } else { &[] },
            ]
            .concat();
            let out = volar(&dir, &args);
            assert_eq!(
                out.status.code(),
                Some(0),
                "{args:?}: {}",
                text(&out.stderr)
            );
        }
    }
    let out = text(&volar(&dir, &["derivs", "empty.avl"]).stdout);
    assert!(
        out.contains(" z' force CL |   CLd01 =   0.000000\n"),
        "{out}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Surfaces without a single strip have a note of their own: AVL's far field
/// is 0 then, not NaN.
#[test]
fn no_strips_at_all() {
    let quirks = volar_testdata::workspace_root().join("tests/data/avl-quirks");
    let file = "n06_zero_strip_surface.avl";
    let dir = std::fs::read_dir(quirks)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.join(file).is_file())
        .unwrap();
    let out = text(&volar(&dir, &["check", file]).stdout);
    let note = "note: no surface has strips: the surfaces carry no load, as in AVL\n";
    assert!(out.ends_with(&format!("{file}: {note}")), "{out}");
    let out = text(&volar(&dir, &["solve", file]).stdout);
    assert!(out.contains("  CLtot =   0.00000\n"), "{out}");
    assert!(out.contains("CDff  = 0.0000000"), "{out}");
}
