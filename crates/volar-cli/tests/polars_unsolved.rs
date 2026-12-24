//! T1430: what `volar polars --wave-drag` does when a case can't be solved.
//! The wave drag's share (`cdw`, T1428) is worked out after the sweep, at
//! the states the sweep solved and by the same solve, so no state fails in
//! the share alone; the run stops at the sweep's own error. test.avl with
//! test.polars beside it and an infinite `Sref` in its header, which the
//! solve refuses at every state:
//!
//! - in the library the sweep and the share fail there with one and the
//!   same error;
//! - in the program the message and exit code 1 are the same with and
//!   without `--wave-drag` and `--json`, nothing goes to stdout and no
//!   output file is made; trimmed or not;
//! - with several cases, one that solves keeps its file and `cdw` when the
//!   next one can't be solved, and the later cases are not run;
//! - docs/cli-json.md says so.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use volar_aero::polar::{PolarSession, WaveDrag};
use volar_testdata::{runs_dir, workspace_root};

const TRIM: &str = " elevator     ->  Cm pitchmom =   0.00000";
const MACH: &str = " Mach      =   0.00000";

/// test.avl's folder with the run cases `runs` and the header's `sref`.
fn folder(name: &str, sref: &str, runs: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-polars-unsolved-{name}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(runs_dir().join("sd7037.dat"), dir.join("sd7037.dat")).unwrap();
    for f in ["test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(
            workspace_root().join("tests/data/polars").join(f),
            dir.join(f),
        )
        .unwrap();
    }
    let avl = std::fs::read_to_string(runs_dir().join("test.avl")).unwrap();
    let from = " 8.0     1.0     10.0";
    assert_eq!(avl.matches(from).count(), 1);
    let avl = avl.replace(from, &format!(" {sref}     1.0     10.0"));
    std::fs::write(dir.join("test.avl"), avl).unwrap();
    std::fs::write(dir.join("test.run"), runs).unwrap();
    dir
}

/// tests/data/polars/test.run's case, trimmed or with its elevator at 5
/// degrees, as case `number` at `mach`.
fn case(number: usize, trimmed: bool, mach: &str) -> String {
    let run = std::fs::read_to_string(workspace_root().join("tests/data/polars/test.run"))
        .unwrap()
        .replace("\r\n", "\n");
    assert!(run.contains(TRIM) && run.contains(MACH) && run.contains("Run case  1:"));
    let run = run
        .replace(MACH, &format!(" Mach      =   {mach}"))
        .replace("Run case  1:", &format!("Run case  {number}:"));
    if trimmed {
        run
    } else {
        run.replace(TRIM, " elevator     ->  elevator    =   5.00000")
    }
}

/// (exit code, stdout, stderr) of `volar polars test.avl --alpha=0,4 -q ARGS`.
fn polars(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(["polars", "test.avl", "--alpha=0,4", "-q"])
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

const REFUSED: &str = "the reference value Sref in the .avl header is inf; it must be a finite \
                       number (0 or less means 1)";

#[test]
fn the_share_fails_as_the_sweep_does() {
    let dir = folder("library", "1e999", &case(1, false, "0.70000"));
    let loaded = volar_io::case::load(&dir.join("test.avl")).unwrap();
    let mesh = volar_geom::mesh::Mesh::from_avl(&loaded.avl, &dir, false).unwrap();
    let mut session = PolarSession::for_case(&loaded, &mesh, 0).unwrap().unwrap();
    session.polars.wave_drag = Some(WaveDrag::new(&loaded.avl, &mesh, &dir, 0.87).unwrap());
    let point = volar_aero::operating_point(
        &loaded.run,
        &loaded.avl.header,
        mesh.n_controls,
        0,
        volar_aero::AxisOptions::default(),
    )
    .unwrap();
    let prep =
        volar_aero::Prepared::new(&loaded.avl, &mesh, point.mach, point.xyz_ref, point.xyz_ref)
            .unwrap();
    for alpha in [-30.0_f64, 0.0, 4.0, 30.0] {
        let mut p = point.clone();
        p.alpha = alpha.to_radians();
        let swept = session
            .strip_polars_csv_for_with(&prep, &loaded.avl, &mesh, &[p.clone()], &[])
            .unwrap_err()
            .to_string();
        let share = session
            .wave_drag_share(&prep, &loaded.avl, &mesh, &p, &[])
            .unwrap_err()
            .to_string();
        assert_eq!(swept, format!("state 1: {REFUSED}"), "{alpha}");
        assert_eq!(share, REFUSED, "{alpha}");
    }
}

#[test]
fn an_unsolvable_case_stops_the_run() {
    // Untrimmed the sweep fails; trimmed, the trim before it does, and the
    // message names the run file.
    for (trimmed, place) in [(false, "test.avl: state 1"), (true, "test.run")] {
        let dir = folder(
            if trimmed { "trimmed" } else { "direct" },
            "1e999",
            &case(1, trimmed, "0.70000"),
        );
        let want = format!("volar polars: run case 1 of {place}: {REFUSED}\n");
        for args in [
            &[][..],
            &["--json"],
            &["--wave-drag", "0.87"],
            &["--wave-drag", "0.87", "--json"],
            &["--wave-drag", "0.87", "--json", "--output", "out.json"],
        ] {
            assert_eq!(
                polars(&dir, args),
                (Some(1), String::new(), want.clone()),
                "{args:?}"
            );
        }
        assert!(!dir.join("out.json").exists());
    }
}

#[test]
fn a_solved_case_keeps_its_file() {
    let runs = case(1, false, "0.70000") + &case(2, false, "1.00000") + &case(3, false, "0.70000");
    let dir = folder("several", "8.0", &runs);
    let args = ["--wave-drag", "0.87", "--json"];
    let (code, out, err) = polars(&dir, &[&args[..], &["--case", "all", "-o", "out"]].concat());
    assert_eq!(code, Some(1), "{err}");
    let first = Path::new("out").join("test_case1.json");
    assert_eq!(out, format!("{}\n", first.display()));
    assert!(!err.contains("run case 3"), "{err}");
    let last = err.lines().last().unwrap();
    assert_eq!(
        last,
        "volar polars: can't solve run case 2: Mach 1 is outside the subsonic range 0 <= Mach < 1 \
         that the Prandtl-Glauert correction needs"
    );
    // Its file is whole: the one case's own output.
    let (code, alone, _) = polars(&dir, &args);
    assert_eq!(code, Some(0));
    let text = std::fs::read_to_string(dir.join(&first)).unwrap();
    assert_eq!(text, alone);
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    for a in v["alphas"].as_array().unwrap() {
        assert!(a["cdw"].is_number());
    }
    let files: Vec<_> = std::fs::read_dir(dir.join("out")).unwrap().collect();
    assert_eq!(files.len(), 1);
}

#[test]
fn the_docs_say_what_a_failed_case_does() {
    let page = std::fs::read_to_string(workspace_root().join("docs/cli-json.md")).unwrap();
    let row = page
        .lines()
        .find(|l| l.starts_with("| `alphas` |") && l.contains("(T1428)"))
        .unwrap();
    for part in ["(T1430)", "exit code 1", "nothing on stdout", "never null"] {
        assert!(row.contains(part), "{part}: {row}");
    }
}
