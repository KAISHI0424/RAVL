//! T2992: a sweep file with section polars (`[sweep]` `polars`,
//! `karman_tsien`, `wave_drag`).
//!
//! - b737 over four Mach numbers at `CL` 0.5: every output, the trimmed
//!   alpha and elevator, the wave drag's share and the count of clamped
//!   strips are `volar trim --polars`' at each Mach number, bit for bit, with
//!   and without the wave drag and the Karman-Tsien rule;
//! - a swept geometry is solved as its edited `.avl` file (its own Reynolds
//!   numbers, sweep angles and thickness ratios), and a `swept` side file
//!   as `volar trim` reads it;
//! - a base case that needs no trim equals `volar solve --polars`;
//! - the mode columns are `volar modes --polars`', the `past_mcr` count
//!   `volar grid`'s with the wave drag's factor;
//! - the refusals name their lines, before anything is solved;
//! - `--summary` and `--rerun-failed` read such a table.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::Value;
use volar_testdata::{runs_dir, workspace_root};

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-sweep-polars-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn volar(dir: &Path, args: &[&str], code: i32) -> (String, String) {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(out.status.code(), Some(code), "{args:?}: {err}");
    (String::from_utf8(out.stdout).unwrap(), err)
}

/// b737 with its files and polars in a folder of its own.
fn b737(tag: &str) -> PathBuf {
    let d = scratch(tag);
    for name in ["b737.avl", "b737.mass", "b737.run", "a1.dat"] {
        std::fs::copy(runs_dir().join(name), d.join(name)).unwrap();
    }
    let data = workspace_root().join("tests/data");
    std::fs::copy(data.join("polars-b737/b737.polars"), d.join("wing.polars")).unwrap();
    std::fs::copy(data.join("polars/root.csv"), d.join("root.csv")).unwrap();
    d
}

/// A table's columns by name.
struct Table(Vec<String>, Vec<Vec<String>>);

impl Table {
    fn read(csv: &str) -> Self {
        let cells = |l: &str| l.split(',').map(str::to_string).collect::<Vec<_>>();
        let mut lines = csv.lines();
        Self(cells(lines.next().unwrap()), lines.map(cells).collect())
    }
    fn text(&self, row: usize, name: &str) -> &str {
        let k = self.0.iter().position(|c| c == name);
        &self.1[row][k.unwrap_or_else(|| panic!("{name} in {:?}", self.0))]
    }
    fn at(&self, row: usize, name: &str) -> f64 {
        self.text(row, name).parse().unwrap()
    }
}

/// The one case of a `--json` listing of `args`.
fn case(dir: &Path, args: &[&str]) -> Value {
    let (out, _) = volar(dir, args, 0);
    let v: Value = serde_json::from_str(&out).unwrap();
    v["cases"][0].clone()
}

/// Row `row` of `t` is the case `c` of `volar trim --json`, bit for bit.
fn assert_row(t: &Table, row: usize, c: &Value, what: &str) {
    for (column, key) in [
        ("CL", "CL"),
        ("CD", "CD"),
        ("CDff", "CDff"),
        ("e", "e"),
        ("Cm", "Cm"),
    ] {
        let want = c["totals"][key].as_f64().unwrap();
        assert_eq!(
            t.at(row, column).to_bits(),
            want.to_bits(),
            "{what} {column}"
        );
    }
    let clamped = c["clamped"].as_array().unwrap().len();
    assert_eq!(t.text(row, "clamped"), clamped.to_string(), "{what}");
}

/// Runs `jobs` side by side.
fn together<T: Send>(jobs: Vec<Box<dyn FnOnce() -> T + Send + '_>>) -> Vec<T> {
    std::thread::scope(|s| {
        let all: Vec<_> = jobs.into_iter().map(|j| s.spawn(j)).collect();
        all.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

#[test]
fn a_mach_sweep_equals_the_trims() {
    let d = b737("mach");
    let machs = ["0.6", "0.74", "0.78", "0.82"];
    let options: [(&str, &str, &[&str]); 3] = [
        ("plain", "", &[]),
        ("wave", "wave_drag = 0.87\n", &["--wave-drag", "0.87"]),
        (
            "both",
            "karman_tsien = true\nwave_drag = 0.95\n",
            &["--karman-tsien", "--wave-drag", "0.95"],
        ),
    ];
    let mut drags = Vec::new();
    for (tag, keys, args) in options {
        let text = format!(
            "[sweep]\nmodel = \"b737.avl\"\npolars = \"wing.polars\"\n{keys}\n\
             [[parameter]]\npath = \"Mach\"\nvalues = [{}]\n\n\
             [[parameter]]\npath = \"CL\"\nvalues = [0.5]\n\n\
             [output]\ncolumns = [\"CL\", \"CD\", \"CDff\", \"e\", \"Cm\"]\n",
            machs.join(", ")
        );
        let file = format!("{tag}.toml");
        std::fs::write(d.join(&file), text).unwrap();
        let t = Table::read(&volar(&d, &["sweep", &file, "--no-summary"], 0).0);
        let cdw = if keys.is_empty() { "" } else { "cdw," };
        assert_eq!(
            t.0.join(","),
            format!(
                "Mach,target(CL),CL,CD,CDff,e,Cm,iterations,trim(alpha),trim(elevator),\
                 {cdw}clamped,error"
            )
        );
        let trim = |mach: &str| {
            let mut all = vec![
                "trim",
                "b737.avl",
                "--cl",
                "0.5",
                "--mach",
                mach,
                "--polars",
                "wing.polars",
                "--json",
            ];
            all.extend(args);
            case(&d, &all)
        };
        let trim = &trim;
        let cases = together(
            machs
                .iter()
                .map(|m| Box::new(move || trim(m)) as _)
                .collect(),
        );
        assert_eq!(t.1.len(), machs.len());
        for (row, (mach, c)) in machs.iter().zip(&cases).enumerate() {
            let what = format!("{tag} at Mach {mach}");
            assert_row(&t, row, c, &what);
            let alpha = c["state"]["alpha"].as_f64().unwrap();
            assert_eq!(
                t.at(row, "trim(alpha)").to_bits(),
                alpha.to_bits(),
                "{what}"
            );
            let controls = c["controls"].as_array().unwrap();
            let elevator = controls.iter().find(|c| c["name"] == "elevator").unwrap();
            let elevator = elevator["deflection"].as_f64().unwrap();
            assert_eq!(
                t.at(row, "trim(elevator)").to_bits(),
                elevator.to_bits(),
                "{what}"
            );
            if keys.is_empty() {
                assert!(c.get("cdw").is_none());
            } else {
                let want = c["cdw"].as_f64().unwrap();
                assert_eq!(t.at(row, "cdw").to_bits(), want.to_bits(), "{what}");
            }
        }
        drags.push((0..4).map(|r| t.at(r, "CD")).collect::<Vec<_>>());
    }
    // The wave drag is there, and grows with the Mach number.
    let rise: Vec<f64> = (0..4).map(|r| drags[1][r] - drags[0][r]).collect();
    assert!(rise[0].abs() < 1e-6, "{rise:?}");
    assert!(rise[1] > 1e-4 && rise[2] > rise[1] && rise[3] > rise[2]);
}

/// testcdcl-section (a flat swept wing) with the polars of
/// `tests/data/polars`, `extra` lines at the end of its side file.
fn section(tag: &str, extra: &str) -> PathBuf {
    let d = scratch(tag);
    let data = workspace_root().join("tests/data/polars");
    std::fs::copy(runs_dir().join("testcdcl-section.avl"), d.join("w.avl")).unwrap();
    std::fs::copy(data.join("section.run"), d.join("w.run")).unwrap();
    for name in ["root.csv", "tip.csv"] {
        std::fs::copy(data.join(name), d.join(name)).unwrap();
    }
    let side = volar_testdata::doc_text("tests/data/polars/section.polars");
    std::fs::write(d.join("w.polars"), format!("{side}{extra}")).unwrap();
    d
}

/// A sweep of `w.avl` with its polars: `keys` more in `[sweep]`, one
/// parameter, `output` the rest of `[output]` after CL, CD, CDff, e, Cm.
fn sweep_text(keys: &str, path: &str, values: &str, output: &str) -> String {
    format!(
        "[sweep]\nmodel = \"w.avl\"\npolars = \"w.polars\"\n{keys}\
         [[parameter]]\npath = \"{path}\"\nvalues = [{values}]\n\
         [output]\ncolumns = [\"CL\", \"CD\", \"CDff\", \"e\", \"Cm\"]\n{output}"
    )
}

#[test]
fn a_direct_case_equals_solve() {
    for (tag, extra) in [("direct", ""), ("swept", "swept\n")] {
        let d = section(tag, extra);
        let text = sweep_text("", "alpha", "-4, 0, 6, 13", "");
        std::fs::write(d.join("s.toml"), text).unwrap();
        let t = Table::read(&volar(&d, &["sweep", "s.toml", "--no-summary"], 0).0);
        assert_eq!(
            t.0.join(","),
            "alpha,CL,CD,CDff,e,Cm,iterations,clamped,error"
        );
        let mut clamped = 0.0;
        for (row, alpha) in ["-4", "0", "6", "13"].iter().enumerate() {
            // The run case at that alpha.
            let run = volar_testdata::doc_text("tests/data/polars/section.run");
            let edited = run.replacen("alpha       =   5.72958", &format!("alpha = {alpha}"), 1);
            assert_ne!(edited, run);
            std::fs::write(d.join("a.run"), edited).unwrap();
            let args = [
                "solve", "w.avl", "--run", "a.run", "--polars", "w.polars", "--json",
            ];
            assert_row(&t, row, &case(&d, &args), &format!("{tag} alpha {alpha}"));
            clamped += t.at(row, "clamped");
        }
        assert!(clamped > 0.0, "alpha 13 is past the tables");
    }
}

/// Each geometry's own chords (Reynolds numbers), sweep angles and strips'
/// place between the sections; the setups moved from one geometry to the
/// next.
#[test]
fn a_geometry_sweep_equals_the_edited_files() {
    let d = section("chord", "swept\n");
    let avl = volar_testdata::doc_text("reference/avl-3.52/runs/testcdcl-section.avl");
    let text = sweep_text("", "WING.section2.xle", "0, 1, 2.5", "")
        + "[[derived]]\npath = \"WING.section2.chord\"\nexpr = \"0.708 - WING.section2.xle / 10\"\n";
    std::fs::write(d.join("s.toml"), text).unwrap();
    let t = Table::read(&volar(&d, &["sweep", "s.toml", "--no-summary"], 0).0);
    let mut seen = Vec::new();
    for (row, xle) in ["0", "1", "2.5"].iter().enumerate() {
        let chord = t.text(row, "WING.section2.chord");
        let old = "1.000   2.75   0.000   0.708 ";
        let edited = avl.replacen(old, &format!("{xle}   2.75   0.000   {chord} "), 1);
        assert_ne!(edited, avl);
        std::fs::write(d.join("g.avl"), edited).unwrap();
        let args = [
            "solve", "g.avl", "--run", "w.run", "--polars", "w.polars", "--json",
        ];
        assert_row(&t, row, &case(&d, &args), &format!("xle {xle}"));
        seen.push(t.text(row, "CD").to_string());
    }
    seen.dedup();
    assert_eq!(seen.len(), 3);
}

#[test]
fn mode_and_past_mcr_columns_take_the_polars() {
    let d = b737("modes");
    let text = |keys: &str| {
        format!(
            "[sweep]\nmodel = \"b737.avl\"\n{keys}[[parameter]]\npath = \"CL\"\nvalues = [0.5]\n\
             [output]\ncolumns = [\"CD\", \"past_mcr\", \"short_period.re\", \"phugoid.re\", \"phugoid.im\", \"spiral.re\"]\n"
        )
    };
    let solve = |keys: &str| {
        std::fs::write(d.join("s.toml"), text(keys)).unwrap();
        Table::read(&volar(&d, &["sweep", "s.toml", "--no-summary"], 0).0)
    };
    let t = solve("polars = \"wing.polars\"\nwave_drag = 0.8\n");
    let args = [
        "modes",
        "b737.avl",
        "--cl",
        "0.5",
        "--polars",
        "wing.polars",
        "--wave-drag",
        "0.8",
        "--json",
    ];
    let c = case(&d, &args);
    let mode = |name: &str| {
        let all = c["modes"].as_array().unwrap();
        let m = |m: &&Value| m["name"] == name && m["im"].as_f64().unwrap() >= 0.0;
        all.iter().find(m).unwrap().clone()
    };
    for (column, name, part) in [
        ("short_period.re", "short_period", "re"),
        ("phugoid.re", "phugoid", "re"),
        ("phugoid.im", "phugoid", "im"),
        ("spiral.re", "spiral", "re"),
    ] {
        let want = mode(name)[part].as_f64().unwrap();
        assert_eq!(t.at(0, column).to_bits(), want.to_bits(), "{column}");
    }
    // Drag damps the phugoid: without the polars it is another.
    let plain = solve("");
    assert!(t.at(0, "phugoid.re") < plain.at(0, "phugoid.re"));
    assert!(t.at(0, "CD") > plain.at(0, "CD"));
    // The factor of the wave drag is the count's too.
    let args = [
        "trim",
        "b737.avl",
        "--cl",
        "0.5",
        "--polars",
        "wing.polars",
        "--wave-drag",
        "0.8",
        "--critical-mach",
        "--json",
    ];
    let c = case(&d, &args);
    let past = c["critical_mach_strips"].as_array().unwrap().len();
    assert!(past > 0);
    assert_eq!(t.text(0, "past_mcr"), past.to_string());
    let conventional = solve("polars = \"wing.polars\"\n");
    assert!(conventional.at(0, "past_mcr") < t.at(0, "past_mcr"));
}

#[test]
fn refusals_name_their_lines() {
    let d = section("refuse", "");
    let refused = |text: &str, side: Option<&str>, want: &str| {
        std::fs::write(d.join("s.toml"), text).unwrap();
        if let Some(side) = side {
            std::fs::write(d.join("w.polars"), side).unwrap();
        }
        let (out, err) = volar(&d, &["sweep", "s.toml", "--quiet"], 1);
        assert_eq!(out, "");
        assert!(err.starts_with(&format!("volar sweep: {want}")), "{err}");
    };
    let plain = |keys: &str| sweep_text(keys, "alpha", "1", "");
    refused(
        &plain("").replace("w.polars", "gone.polars"),
        None,
        "line 3: polars file gone.polars: ",
    );
    refused(
        &sweep_text("", "alpha", "1", "sensitivities = [\"Cref\"]\n"),
        None,
        "line 9: `sensitivities` can't go with [sweep] `polars`",
    );
    refused(
        &plain(""),
        Some("WING, 1, root.csv\nWING, 3, tip.csv\n"),
        "line 3: w.polars: line 2: ",
    );
    refused(
        &plain(""),
        Some("WING, 1, gone.csv\n"),
        "line 3: w.polars: line 1: gone.csv: ",
    );
    // The run case must give the Reynolds numbers.
    std::fs::write(d.join("w.polars"), "WING, 1, root.csv\n").unwrap();
    let run = volar_testdata::doc_text("tests/data/polars/section.run");
    for (old, new, want) in [
        (
            "velocity  =   30.0000",
            "velocity  =   0.00000",
            "line 3: `polars` needs a positive velocity in run case 1 for the strips' Reynolds numbers (it is 0)",
        ),
        (
            "density   =   1.22500",
            "density   =   90.0000",
            "line 3: polars: ",
        ),
    ] {
        let edited = run.replacen(old, new, 1);
        assert_ne!(edited, run);
        std::fs::write(d.join("w.run"), edited).unwrap();
        refused(&plain(""), None, want);
    }
    // `--sensitivities` solves without them.
    let (_, err) = volar(&d, &["sweep", "s.toml", "--sensitivities", "Cref"], 1);
    assert!(
        err.contains("line 3: sensitivities can't go with [sweep] `polars`"),
        "{err}"
    );
}

#[test]
fn the_table_reads_back() {
    let d = section("read", "");
    let keys = "wave_drag = 0.87\n";
    std::fs::write(
        d.join("s.toml"),
        sweep_text(keys, "Mach", "0.3, 1.2, 0.5", ""),
    )
    .unwrap();
    volar(
        &d,
        &["sweep", "s.toml", "--output", "out.csv", "--quiet"],
        0,
    );
    let csv = std::fs::read_to_string(d.join("out.csv")).unwrap();
    let t = Table::read(&csv);
    assert_eq!(t.1.len(), 3);
    assert_eq!((t.text(1, "cdw"), t.text(1, "clamped")), ("", ""));
    let (summary, _) = volar(&d, &["sweep", "--summary", "out.csv"], 0);
    for column in ["cdw", "clamped"] {
        assert!(summary.contains(&format!("\n  {column} ")), "{summary}");
    }
    let args = ["sweep", "s.toml", "--rerun-failed", "out.csv", "--quiet"];
    assert_eq!(volar(&d, &args, 0).0, csv);
}
