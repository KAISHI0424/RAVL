//! T2712: `volar stall`, the lift curve past stall.
//!
//! test.avl with a polar that stalls at 19 deg on its wing and stabilizer
//! (tests/data/polars/stall.polars), up to 20 deg and back: every number of
//! the table and of the JSON is `stall_sweep`'s, `stall_onset`'s and the
//! lattice's bit for bit, worked out here from the files with the library's
//! own calls. The options change the state as they say; states without a
//! solution keep their row; every refusal's message.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::{Value, json};
use volar_aero::Prepared;
use volar_aero::decamber::{
    DecamberOptions, StallOnset, StallSweep, StripSection, stall_margins, stall_onset, stall_sweep,
};
use volar_aero::polar::strip_weights;
use volar_aero::strip_sections::strip_sections;
use volar_geom::mesh::Mesh;
use volar_testdata::{GLIBC_MATH, runs_dir, workspace_root};

/// A folder with test.avl, its run file and airfoils, and the side files
/// `stall.polars` (also as test.polars) and `short.polars`, whose rows end
/// at 8 deg.
fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("volar-stall-{tag}-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        let name = p.file_name().unwrap().to_str().unwrap().to_string();
        if ["test.avl", "test.run"].contains(&name.as_str()) || name.ends_with(".dat") {
            std::fs::copy(&p, d.join(name)).unwrap();
        }
    }
    let data = workspace_root().join("tests/data/polars");
    for (from, to) in [
        ("stall.csv", "stall.csv"),
        ("stall.polars", "stall.polars"),
        ("stall.polars", "test.polars"),
        ("root.csv", "root.csv"),
        ("tip.csv", "tip.csv"),
        ("test.polars", "short.polars"),
    ] {
        std::fs::copy(data.join(from), d.join(to)).unwrap();
    }
    d
}

fn run(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .arg("stall")
        .args(args)
        .output()
        .unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (out.status.code(), text(out.stdout), text(out.stderr))
}

/// What the library gives for `alphas` (degrees) at the state of test.avl's
/// run case 1 (everything zero) with `mach`, `beta` (degrees) and the first
/// control at `flap` degrees.
struct Want {
    sections: Vec<Option<StripSection>>,
    sweep: StallSweep,
    onset: Option<StallOnset>,
    /// The lattice's own strips at each angle.
    lattice: Vec<Vec<f64>>,
    mesh: Mesh,
    sref: f64,
}

fn library(dir: &Path, alphas: &[f64], mach: f64, beta: f64, flap: f64) -> Want {
    library_with(dir, alphas, mach, beta, flap, false)
}

/// [`library`], with simple sweep theory on the polars when `swept`.
fn library_with(dir: &Path, alphas: &[f64], mach: f64, beta: f64, flap: f64, swept: bool) -> Want {
    let case = volar_io::case::load(&dir.join("test.avl")).unwrap();
    let file = &case.avl;
    let mesh = Mesh::from_avl(file, dir, false).unwrap();
    // The side file puts one table on both sections of the wing and of the
    // stabilizer, and none on the fin.
    let csv = std::fs::read_to_string(dir.join("stall.csv")).unwrap();
    let on = |name: &str| (name.trim() != "V-stab").then_some(0);
    let polars = volar_aero::polar::SpanPolars {
        tables: vec![volar_io::polar::read_polar_csv(&csv).unwrap()],
        sections: file
            .surfaces
            .iter()
            .map(|s| vec![on(&s.name); s.sections.len()])
            .collect(),
        karman_tsien: false,
        wave_drag: None,
        sweep_cos: None,
    };
    let polars = if swept { polars.swept(&mesh) } else { polars };
    let weights = strip_weights(file).unwrap();
    // One Reynolds number in the table: which one a strip has changes nothing.
    let sections = strip_sections(&polars, &weights, &vec![1e6; mesh.strips.len()], mach)
        .unwrap()
        .sections;
    let xyz = file.header.xyz_ref;
    let mut delcon = vec![0.0; mesh.n_controls];
    delcon[0] = flap;
    let base = volar_aero::OperatingPoint {
        alpha: 0.0,
        beta: beta.to_radians(),
        wrot: volar_geom::Vec3::ZERO,
        delcon,
        mach,
        xyz_ref: xyz,
        cdref: 0.0,
    };
    let prep = Prepared::new(file, &mesh, mach, xyz, xyz).unwrap();
    let camber = prep.strip_camber(&mesh).unwrap();
    let radians: Vec<f64> = alphas.iter().map(|a| a.to_radians()).collect();
    let opts = DecamberOptions {
        follow: true,
        ..DecamberOptions::default()
    };
    let sweep = stall_sweep(&prep, &mesh, &camber, &base, &radians, &sections, opts);
    let tolerance = 0.01_f64.to_radians();
    let onset = stall_onset(
        &prep, &mesh, &camber, &base, &sections, opts, &sweep, tolerance,
    )
    .unwrap();
    let lattice = radians
        .iter()
        .map(|&alpha| {
            let at = volar_aero::OperatingPoint {
                alpha,
                ..base.clone()
            };
            prep.strip_cl0(&mesh, &at, &[])
        })
        .collect();
    Want {
        sections,
        sweep,
        onset,
        lattice,
        sref: file.header.sref,
        mesh,
    }
}

impl Want {
    /// T2999: the strips' lift `cl` over their areas seen from above, on Sref.
    fn lift(&self, cl: &[f64]) -> f64 {
        let mut sum = 0.0;
        for (c, s) in cl.iter().zip(&self.mesh.strips) {
            sum += c * (s.chord * s.width * s.trefftz_normal_z);
        }
        sum / self.sref
    }

    /// [`Want::lift`] of state `k`'s decambered strips.
    fn cl(&self, k: usize) -> f64 {
        self.lift(&self.sweep.points[k].solution.as_ref().unwrap().cl)
    }

    /// The largest [`Want::cl`] and its angle in degrees.
    fn clmax(&self) -> (f64, f64) {
        let all = (0..self.sweep.points.len()).map(|k| (self.cl(k), k));
        let (cl, k) = all.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        (cl, self.sweep.points[k].alpha.to_degrees())
    }

    /// T2736: the strips' profile drag at state `k`, their polars' at the
    /// angles their sections see, on Sref; the fin, without a polar or a
    /// `CDCL` line, adds none.
    fn drag(&self, k: usize) -> f64 {
        let d = self.sweep.points[k].solution.as_ref().unwrap();
        let mut sum = 0.0;
        for (i, strip) in self.mesh.strips.iter().enumerate() {
            if let Some(s) = &self.sections[i] {
                let sees = s.curve.effective_alpha(d.cl[i], d.delta[i]).to_degrees();
                sum += s.polar.at_alpha(sees).unwrap().cd * strip.chord * strip.width;
            }
        }
        sum / self.sref
    }

    /// The strips (from 1) past their polar's largest lift at state `k`.
    fn stalled(&self, k: usize) -> Vec<usize> {
        let d = self.sweep.points[k].solution.as_ref().unwrap();
        let margins = stall_margins(&self.sections, d);
        (1..=margins.len())
            .filter(|j| margins[j - 1].is_some_and(|m| m < 0.0))
            .collect()
    }
}

/// Up past stall and back down, in degrees.
const UP_DOWN: [f64; 16] = [
    0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 16.0, 12.0, 8.0, 4.0, 0.0,
];
const LIST: &str = "0:20:11,16:0:5";

#[test]
fn the_table_is_the_librarys_bit_for_bit() {
    let dir = scratch("table");
    let want = library(&dir, &UP_DOWN, 0.0, 0.0, 0.0);
    let (code, csv, err) = run(&dir, &["test.avl", "--alpha", LIST]);
    assert_eq!(code, Some(0), "{err}");
    let mut lines = csv.lines();
    assert_eq!(
        lines.next(),
        Some("alpha,CL,CL_lattice,CDvis,stalled,on_branch,message")
    );
    let rows: Vec<Vec<&str>> = lines.map(|l| l.split(',').collect()).collect();
    assert_eq!(rows.len(), UP_DOWN.len());
    let mut kinds = [0; 2];
    for (k, row) in rows.iter().enumerate() {
        let p = &want.sweep.points[k];
        let bits = |i: usize| row[i].parse::<f64>().unwrap().to_bits();
        assert_eq!(row.len(), 7);
        assert_eq!(bits(0), UP_DOWN[k].to_bits());
        assert_eq!(bits(1), want.cl(k).to_bits(), "{row:?}");
        let lattice = want.lift(&want.lattice[k]);
        assert_eq!(bits(2), lattice.to_bits(), "{row:?}");
        let (cd, sum): (f64, f64) = (row[3].parse().unwrap(), want.drag(k));
        assert!((cd - sum).abs() <= 1e-12 * sum, "{cd} {sum}");
        assert_eq!(row[4], want.stalled(k).len().to_string(), "{row:?}");
        assert_eq!(row[5], if p.on_branch { "yes" } else { "no" });
        assert_eq!(row[6], "");
        kinds[usize::from(p.on_branch)] += 1;
    }
    // The sweep holds what the columns are for: both kinds of state, and
    // another lift on the way down than on the way up.
    assert!(kinds[0] > 0 && kinds[1] > 0, "{kinds:?}");
    assert_ne!(rows[8][1], rows[11][1], "16 deg, up and down");

    let (cl, at) = want.clmax();
    let onset = want.onset.as_ref().unwrap();
    let below = onset.below.unwrap();
    let step = (onset.alpha - below).to_degrees();
    assert!(step > 0.0 && step <= 0.01 + 1e-12, "{step}");
    let strip = &want.mesh.strips[onset.strip];
    let said: Vec<&str> = err
        .lines()
        .filter(|l| !l.starts_with("volar stall: warning: "))
        .collect();
    assert_eq!(
        said,
        [
            format!("volar stall: largest CL {cl:.5} at alpha {at:.4} deg"),
            format!(
                "volar stall: stall starts at alpha {:.4} deg, on strip {} (Wing, y {:.4})",
                onset.alpha.to_degrees(),
                onset.strip + 1,
                strip.le.y
            ),
        ]
    );
    // The polar has one Reynolds number: every strip with it is outside.
    assert!(err.contains(
        "volar stall: warning: section polars read past their tables' edges \
         (Reynolds or Mach number on strips 1-"
    ));

    // The side file named, and a file for the table.
    let named = ["test.avl", "--alpha", LIST, "--polars", "stall.polars"];
    assert_eq!(run(&dir, &named).1, csv);
    let into = [&named[..], &["-o", "t.csv", "-q"]].concat();
    let (code, out, _) = run(&dir, &into);
    assert_eq!((code, out.as_str()), (Some(0), ""));
    assert_eq!(std::fs::read_to_string(dir.join("t.csv")).unwrap(), csv);
    let (code, out, err) = run(&dir, &into);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert_eq!(
        err,
        "volar stall: t.csv exists; add --force to replace it\n"
    );
    std::fs::write(dir.join("t.csv"), "old").unwrap();
    assert_eq!(run(&dir, &[&into[..], &["--force"]].concat()).0, Some(0));
    assert_eq!(std::fs::read_to_string(dir.join("t.csv")).unwrap(), csv);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// T3007: the side file's `swept` line turns the polars with simple sweep
/// theory, on a wing whose tip is 2.2 behind its root over a half span of 5: every number is
/// the library's with [`volar_aero::polar::SpanPolars::swept`], and another
/// than without the line.
#[test]
fn the_swept_line_is_honoured() {
    let dir = scratch("swept");
    let avl = std::fs::read_to_string(dir.join("test.avl")).unwrap();
    let tip = "\n0.2     5.0    1.0 ";
    assert!(avl.contains(tip), "the wing's tip section");
    std::fs::write(
        dir.join("test.avl"),
        avl.replacen(tip, "\n2.2     5.0    1.0 ", 1),
    )
    .unwrap();
    let side = std::fs::read_to_string(dir.join("stall.polars")).unwrap();
    std::fs::write(dir.join("turned.polars"), format!("swept\n{side}")).unwrap();
    let alphas = [0.0, 4.0, 8.0, 12.0];
    let mut lifts = Vec::new();
    for (mach, name, swept) in [
        ("0", "stall.polars", false),
        ("0", "turned.polars", true),
        ("0.4", "turned.polars", true),
    ] {
        let at = format!("{name}, Mach {mach}");
        let want = library_with(&dir, &alphas, mach.parse().unwrap(), 0.0, 0.0, swept);
        let (code, out, err) = run(
            &dir,
            &[
                "test.avl",
                "--alpha=0:12:4",
                "--polars",
                name,
                "--mach",
                mach,
                "--json",
            ],
        );
        assert_eq!(code, Some(0), "{at}: {err}");
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["swept"], json!(swept), "{at}");
        let points = v["points"].as_array().unwrap();
        assert_eq!(points.len(), alphas.len());
        for (k, p) in points.iter().enumerate() {
            assert_eq!(p["alpha"], json!(alphas[k]));
            assert_eq!(p["CL"], json!(want.cl(k)), "{at}, state {k}");
            assert_eq!(p["stalled"], json!(want.stalled(k)), "{at}, state {k}");
            let (cd, sum) = (p["CDvis"].as_f64().unwrap(), want.drag(k));
            assert!((cd - sum).abs() <= 1e-12 * sum, "{at}: {cd} {sum}");
        }
        let onset = want.onset.as_ref().unwrap().alpha.to_degrees();
        assert_eq!(v["onset"]["alpha"], json!(onset), "{at}");
        lifts.push(want.cl(2));
    }
    // The line changes the answer: the test would not pass without it.
    assert!((lifts[0] - lifts[1]).abs() > 1e-4, "{lifts:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// T3008: a run case without a velocity gives every strip the Reynolds
/// number 0: the warning says so, once, with the numbers of the table's only
/// Reynolds number; with a velocity it doesn't.
#[test]
fn a_run_case_without_velocity() {
    let dir = scratch("velocity");
    let text = std::fs::read_to_string(dir.join("test.run")).unwrap();
    let still = " velocity  =   0.00000";
    assert_eq!(text.matches(still).count(), 1);
    let fast = text.replace(still, " velocity  =   30.0000");
    std::fs::write(dir.join("fast.run"), fast).unwrap();
    let args = ["test.avl", "--alpha=0,6,12", "--run"];
    let (code, zero, said) = run(&dir, &[&args[..], &["test.run"]].concat());
    assert_eq!(code, Some(0), "{said}");
    let why =
        "; the run case's velocity is 0, so each table is read at its lowest Reynolds number\n";
    assert_eq!(said.matches(why).count(), 1, "{said}");
    let (code, moving, quiet) = run(&dir, &[&args[..], &["fast.run"]].concat());
    assert_eq!(code, Some(0), "{quiet}");
    assert!(!quiet.contains("velocity"), "{quiet}");
    assert_eq!(moving, zero, "one Reynolds number in the table");
    // Nothing else on stderr changes.
    assert_eq!(said.replace(why, "\n"), quiet);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// T3006: with `--trim-with-polars` the curve is about the state `volar trim
/// --polars` finds: at its angle the lattice's lift is the trim's `CLff`,
/// whether alpha or CL is given, with a swept side file and the
/// Karman-Tsien rule too. Without the option it is another state.
#[test]
fn the_trim_with_the_polars() {
    let dir = scratch("trim");
    let volar = |args: &[&str]| -> Value {
        let mut cmd = Command::cargo_bin("volar").unwrap();
        let out = cmd.current_dir(&dir).args(args).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{args:?}: {err}");
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let side = std::fs::read_to_string(dir.join("stall.polars")).unwrap();
    std::fs::write(dir.join("turned.polars"), format!("swept\n{side}")).unwrap();
    // The elevator trims Cm to zero at 4 deg, or at a lift.
    let level = workspace_root().join("tests/data/polars/test.run");
    let level = std::fs::read_to_string(level).unwrap();
    let alpha = " alpha        ->  alpha       =   4.00000";
    let lift = " alpha        ->  CL          =   0.90000";
    assert_eq!(level.matches(alpha).count(), 1);
    std::fs::write(dir.join("level.run"), &level).unwrap();
    std::fs::write(dir.join("cl.run"), level.replace(alpha, lift)).unwrap();
    for (run, side, rule) in [
        ("level.run", "stall.polars", &[][..]),
        ("cl.run", "stall.polars", &[]),
        ("level.run", "turned.polars", &["--karman-tsien"]),
    ] {
        let at = format!("{run} {side}");
        let common = [
            &["test.avl", "--run", run, "--polars", side, "--json"],
            rule,
        ]
        .concat();
        let trimmed = volar(&[&["trim"], &common[..]].concat());
        let case = &trimmed["cases"][0];
        let clff = case["totals"]["CLff"].as_f64().unwrap();
        let angle = format!("--alpha={}", case["state"]["alpha"]);
        let with = volar(&[&["stall", &angle, "--trim-with-polars"], &common[..]].concat());
        assert_eq!(with["trim_with_polars"], json!(true), "{at}");
        let got = with["points"][0]["CL_lattice"].as_f64().unwrap();
        assert!((got - clff).abs() <= 1e-12 * clff, "{at}: {got} {clff}");
        assert_eq!(with["points"][0]["stalled"], json!([]), "{at}");
        let plain = volar(&[&["stall", &angle], &common[..]].concat());
        assert_eq!(plain.get("trim_with_polars"), None, "{at}");
        let own = plain["points"][0]["CL_lattice"].as_f64().unwrap();
        assert!((own - clff).abs() > 1e-4, "{at}: {own} {clff}");
    }

    // A state given directly needs no trim: the same bytes with the option.
    let args = ["test.avl", "--alpha=0,6,12"];
    let plain = run(&dir, &args);
    assert_eq!(plain.0, Some(0), "{}", plain.2);
    let with = run(&dir, &[&args[..], &["--trim-with-polars"]].concat());
    assert_eq!(with, plain);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_json_has_the_same_numbers() {
    let dir = scratch("json");
    let want = library(&dir, &UP_DOWN, 0.0, 0.0, 0.0);
    let (code, text, err) = run(&dir, &["test.avl", "--alpha", LIST, "--json"]);
    assert_eq!(code, Some(0), "{err}");
    let v: Value = serde_json::from_str(&text).unwrap();
    for (key, is) in [
        ("file", json!("test.avl")),
        ("run", json!("test.run")),
        ("case", json!(1)),
        ("polars", json!("test.polars")),
        ("Mach", json!(0.0)),
        ("beta", json!(0.0)),
        ("designs", json!({})),
    ] {
        assert_eq!(v[key], is, "{key}");
    }
    let points = v["points"].as_array().unwrap();
    assert_eq!(points.len(), UP_DOWN.len());
    let bits = |x: &Value| x.as_f64().unwrap().to_bits();
    for (k, row) in points.iter().enumerate() {
        let p = &want.sweep.points[k];
        assert_eq!(bits(&row["alpha"]), UP_DOWN[k].to_bits());
        assert_eq!(bits(&row["CL"]), want.cl(k).to_bits());
        let lattice = want.lift(&want.lattice[k]);
        assert_eq!(bits(&row["CL_lattice"]), lattice.to_bits());
        let (cd, sum) = (row["CDvis"].as_f64().unwrap(), want.drag(k));
        assert!((cd - sum).abs() <= 1e-12 * sum, "{cd} {sum}");
        assert_eq!(row["stalled"], json!(want.stalled(k)));
        assert_eq!(row["on_branch"], json!(p.on_branch));
        assert_eq!(row["warning"], json!(p.warning));
        assert_eq!(row["message"], Value::Null);
    }
    let (cl, at) = want.clmax();
    assert_eq!(v["CLmax"], json!({"CL": cl, "alpha": at}));
    let onset = want.onset.as_ref().unwrap();
    assert_eq!(
        v["onset"],
        json!({
            "alpha": onset.alpha.to_degrees(),
            "below": onset.below.unwrap().to_degrees(),
            "at": {
                "strip": onset.strip + 1,
                "surface": "Wing",
                "y": want.mesh.strips[onset.strip].le.y,
            },
            "message": null,
        })
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// T2999: `CL_lattice` is the solve's lift in the Trefftz plane, `CLff`, on
/// the file's `Sref`: with a tail, a fin and dihedral, in sideslip, at a Mach
/// number, and with half the airplane and its mirror image (`iYsym` 1).
#[test]
fn the_lattices_lift_is_the_solves() {
    let dir = scratch("clff");
    let text = std::fs::read_to_string(dir.join("test.avl")).unwrap();
    let text = text.replace("\r\n", "\n");
    let half = text.replace("\n 0       0       0.0\n", "\n 1       0       0.0\n");
    assert_ne!(half, text);
    let half = half.replace("\nYDUPLICATE\n0.0\n", "\n");
    assert!(!half.contains("YDUPLICATE"), "{half}");
    std::fs::write(dir.join("half.avl"), half).unwrap();
    std::fs::copy(dir.join("test.run"), dir.join("half.run")).unwrap();
    std::fs::copy(dir.join("test.polars"), dir.join("half.polars")).unwrap();
    let mut whole = None;
    for (file, more) in [
        ("test.avl", &["--mach=0.4"][..]),
        ("test.avl", &["--beta=6"]),
        ("test.avl", &[]),
        ("half.avl", &[]),
    ] {
        let at = format!("{file} {more:?}");
        let args = [&[file, "--control=elevator=0", "--json"][..], more].concat();
        let (code, text, err) = run(&dir, &[&args[..], &["--alpha=0,5"]].concat());
        assert_eq!(code, Some(0), "{at}: {err}");
        let v: Value = serde_json::from_str(&text).unwrap();
        for (k, deg) in ["0", "5"].iter().enumerate() {
            let out = Command::cargo_bin("volar")
                .unwrap()
                .current_dir(&dir)
                .arg("solve")
                .args(&args)
                .args(["--alpha", deg])
                .output()
                .unwrap();
            let solved: Value = serde_json::from_slice(&out.stdout).unwrap();
            let clff = solved["cases"][0]["totals"]["CLff"].as_f64().unwrap();
            let cl = v["points"][k]["CL_lattice"].as_f64().unwrap();
            assert!((cl - clff).abs() <= 1e-12 * clff.abs(), "{at}: {cl} {clff}");
        }
        let largest = v["CLmax"]["CL"].as_f64().unwrap();
        let drag = v["points"][1]["CDvis"].as_f64().unwrap();
        if file == "half.avl" {
            let (cl, cd): (f64, f64) = whole.unwrap();
            assert!((largest - cl).abs() <= 1e-9 * cl, "{largest} {cl}");
            assert!((drag - cd).abs() <= 1e-9 * cd, "{drag} {cd}");
        }
        whole = Some((largest, drag));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// T2736: past the lift peak `CDvis` keeps rising where the lift falls, as
/// the polar's own cd does with the angle, and a fin with a `CDCL` line adds
/// that line's drag at the fin's lift (none without sideslip).
#[test]
fn the_profile_drag_past_stall() {
    let dir = scratch("drag");
    let numbers = |name: &str| -> Vec<(f64, f64)> {
        let args = [name, "--polars", "stall.polars", "--alpha", "0:20:11"];
        let (code, csv, err) = run(&dir, &args);
        assert_eq!(code, Some(0), "{err}");
        let cell = |l: &str, k: usize| l.split(',').nth(k).unwrap().parse().unwrap();
        csv.lines()
            .skip(1)
            .map(|l| (cell(l, 1), cell(l, 3)))
            .collect()
    };
    let plain = numbers("test.avl");
    assert!(plain.windows(2).all(|w| w[1].1 > w[0].1), "{plain:?}");
    let ((peak, _), (cl, cd)) = (plain[5], plain[10]);
    assert!(cl < 0.8 * peak && cd > 2.0 * plain[5].1, "{plain:?}");

    let text = std::fs::read_to_string(dir.join("test.avl")).unwrap();
    let text = text.replace("\r\n", "\n");
    let fin = text.find("V-stab").unwrap();
    let (before, after) = text.split_at(fin);
    assert_eq!(after.matches("\nSECTION\n").count(), 2);
    // A CDCL line after each of the fin's sections' own lines of numbers.
    let mut out = before.to_string();
    let mut numbers_of = None;
    for line in after.lines() {
        out += line;
        out += "\n";
        if line == "SECTION" {
            numbers_of = Some(());
        } else if numbers_of.is_some() && !line.starts_with('#') && !line.trim().is_empty() {
            out += "CDCL\n-1.0 0.05 0.0 0.02 1.0 0.05\n";
            numbers_of = None;
        }
    }
    std::fs::write(dir.join("fin.avl"), out).unwrap();
    std::fs::copy(dir.join("test.run"), dir.join("fin.run")).unwrap();
    let Want { mesh, sref, .. } = library(&dir, &[0.0], 0.0, 0.0, 0.0);
    let mut of_fin = 0.0;
    for s in &mesh.strips {
        if mesh.surfaces[s.surface].name.trim() == "V-stab" {
            of_fin += s.chord * s.width;
        }
    }
    let more = 0.02 * of_fin / sref;
    assert!(more > 1e-4);
    for ((cl, cd), (with_cl, with_cd)) in plain.iter().zip(numbers("fin.avl")) {
        assert_eq!(cl.to_bits(), with_cl.to_bits());
        assert!((with_cd - cd - more).abs() < 1e-14, "{with_cd} {cd} {more}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `--mach`, `--beta` and `--control` change the state for every angle, and
/// `--case`/`--run` pick it.
#[test]
fn the_options_set_the_state() {
    let dir = scratch("state");
    let alphas = [0.0, 6.0, 12.0];
    let cl = |args: &[&str]| -> Vec<u64> {
        let (code, csv, err) = run(
            &dir,
            &[&["test.avl", "--alpha", "0,6:12:2"][..], args].concat(),
        );
        assert_eq!(code, Some(0), "{args:?}: {err}");
        csv.lines()
            .skip(1)
            .map(|l| {
                let cell = l.split(',').nth(1).unwrap();
                cell.parse::<f64>().unwrap().to_bits()
            })
            .collect()
    };
    let want = |mach: f64, beta: f64, flap: f64| -> Vec<u64> {
        let w = library(&dir, &alphas, mach, beta, flap);
        (0..alphas.len()).map(|k| w.cl(k).to_bits()).collect()
    };
    let plain = want(0.0, 0.0, 0.0);
    assert_eq!(cl(&[]), plain);
    for (args, state) in [
        (&["--mach", "0.4"][..], want(0.4, 0.0, 0.0)),
        (&["--beta=-5"], want(0.0, -5.0, 0.0)),
        (&["--control", "flap=3"], want(0.0, 0.0, 3.0)),
        (
            &["--mach=0.3", "--beta=4", "--control=flap=-2"],
            want(0.3, 4.0, -2.0),
        ),
    ] {
        assert_ne!(state, plain, "{args:?}");
        assert_eq!(cl(args), state, "{args:?}");
    }
    // A second run case at 5 deg of sideslip.
    let text = std::fs::read_to_string(dir.join("test.run")).unwrap();
    let text = text.replace("\r\n", "\n");
    let second = text.replace("Run case  1:", "Run case  2:").replace(
        " beta         ->  beta        =   0.00000",
        " beta         ->  beta        =   5.00000",
    );
    assert_ne!(second, text);
    std::fs::write(dir.join("two.run"), format!("{text}{second}")).unwrap();
    let two = want(0.0, 5.0, 0.0);
    assert_eq!(cl(&["--run", "two.run"]), plain);
    assert_eq!(cl(&["--run", "two.run", "--case", "2"]), two);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A state without a solution keeps its row, with the message; the others
/// are as without it, and the exit code is 1.
#[test]
fn a_state_without_a_solution_keeps_its_row() {
    let dir = scratch("unsolved");
    let (code, csv, err) = run(&dir, &["test.avl", "--alpha", "0,10,24,0"]);
    assert_eq!(code, Some(1));
    let want = library(&dir, &[0.0, 10.0, 24.0, 0.0], 0.0, 0.0, 0.0);
    let e = want.sweep.points[2].solution.as_ref().unwrap_err();
    let rows: Vec<&str> = csv.lines().skip(1).collect();
    assert_eq!(rows.len(), 4);
    let lattice = want.lift(&want.lattice[2]);
    assert_eq!(rows[2], format!("24,,{lattice},,,,\"{e}\""));
    assert!(rows[3].ends_with(",0,yes,"), "{}", rows[3]);
    assert!(
        err.ends_with("volar stall: 1 of 4 states did not solve\n"),
        "{err}"
    );
    let (code, text, _) = run(&dir, &["test.avl", "--alpha", "0,10,24,0", "--json"]);
    assert_eq!(code, Some(1));
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        v["points"][2],
        json!({
            "alpha": 24.0,
            "CL": null,
            "CL_lattice": lattice,
            "CDvis": null,
            "stalled": null,
            "on_branch": null,
            "warning": null,
            "message": e.to_string(),
        })
    );

    // No state solved at all: no summary, null in the JSON.
    let none = ["test.avl", "--polars", "short.polars", "--alpha", "20,30"];
    let (code, _, err) = run(&dir, &none);
    assert_eq!(code, Some(1));
    let last: Vec<&str> = err.lines().filter(|l| !l.contains("warning")).collect();
    assert_eq!(
        last,
        [
            "volar stall: no state solved",
            "volar stall: 2 of 2 states did not solve"
        ]
    );
    let (_, text, _) = run(&dir, &[&none[..], &["--json"]].concat());
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!((&v["CLmax"], &v["onset"]), (&Value::Null, &Value::Null));

    // Below stall, and stalled from the first state on.
    let (code, _, err) = run(&dir, &["test.avl", "--alpha", "0,4"]);
    assert_eq!(code, Some(0));
    assert!(
        err.ends_with("volar stall: no strip stalls at the angles given\n"),
        "{err}"
    );
    let (code, _, err) = run(&dir, &["test.avl", "--alpha", "14"]);
    assert_eq!(code, Some(0));
    assert!(
        err.contains(
            "volar stall: stalled from the first state on, alpha 14.0000 deg, most on strip "
        ),
        "{err}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// docs/decambering.md's table and stderr lines are the command's on
/// test.avl, and the page names every column.
#[test]
fn the_page_shows_the_commands_output() {
    let dir = scratch("page");
    let page = volar_testdata::doc_text("docs/decambering.md");
    let page = page.replace("\r\n", "\n");
    assert!(page.contains("`volar stall test.avl --alpha 0:20:5`"));
    let (code, csv, err) = run(&dir, &["test.avl", "--alpha", "0:20:5"]);
    assert_eq!(code, Some(0), "{err}");
    let head = csv.lines().next().unwrap();
    for column in head.split(',').skip(1) {
        assert!(page.contains(&format!("`{column}`")), "{column}");
    }
    let start = page.find(&format!("```\n{head}\n")).expect("the table") + 4;
    let block = &page[start..start + page[start..].find("```").unwrap()];
    if GLIBC_MATH {
        assert_eq!(block, csv);
    } else {
        // Newton's iterations end 1e-10 or less from the polars.
        assert_eq!(block.lines().count(), csv.lines().count());
        let drag = |l: &str| l.split(',').nth(3).unwrap().parse::<f64>().unwrap();
        let peak = csv.lines().skip(1).map(drag).fold(0.0, f64::max);
        for (a, b) in block.lines().zip(csv.lines()).skip(1) {
            let (x, y) = (drag(a), drag(b));
            assert!((x - y).abs() <= 1e-12 * peak, "CDvis {x} {y}");
            let (a, b): (Vec<&str>, Vec<&str>) = (a.split(',').collect(), b.split(',').collect());
            assert_eq!((a[0], &a[4..]), (b[0], &b[4..]));
            for i in [1, 2] {
                let (x, y): (f64, f64) = (a[i].parse().unwrap(), b[i].parse().unwrap());
                assert!((x - y).abs() <= 1e-9, "{x} {y}");
            }
        }
    }
    let said: String = err
        .lines()
        .filter(|l| !l.contains("warning"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(page.contains(&format!("```\n{said}```\n")), "{said}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn refusals() {
    let dir = scratch("refused");
    std::fs::copy(dir.join("test.avl"), dir.join("bare.avl")).unwrap();
    std::fs::copy(dir.join("test.run"), dir.join("bare.run")).unwrap();
    for (args, want) in [
        (
            &["bare.avl", "--alpha", "1"][..],
            "volar stall: bare.avl has no side file bare.polars beside it\n",
        ),
        (
            &["test.avl", "--alpha", "1", "--control", "slat=1"],
            "volar stall: --control slat=1: test.avl has no control named \"slat\" \
             (its controls: flap, aileron, elevator, rudder)\n",
        ),
        (
            &["test.avl", "--alpha", "1", "--control", "Flap=1"],
            "volar stall: --control Flap=1: test.avl has no control named \"Flap\" \
             (its controls: flap, aileron, elevator, rudder); did you mean `flap`?\n",
        ),
    ] {
        let (code, out, err) = run(&dir, args);
        assert_eq!((code, out.as_str(), err.as_str()), (Some(1), "", want));
    }
    for args in [
        &["test.avl", "--alpha", "1", "--polars", "none.polars"][..],
        &["test.avl", "--alpha", "1", "--case", "3"],
        &["none.avl", "--alpha", "1"],
        &["test.avl", "--alpha", "1", "-o", "no-folder/t.csv"],
    ] {
        let (code, out, err) = run(&dir, args);
        assert_eq!((code, out.as_str()), (Some(1), ""), "{args:?}");
        assert!(err.contains("volar"), "{args:?}: {err}");
    }
    // Usage errors.
    for (args, want) in [
        (&["test.avl"][..], "--alpha <LIST>"),
        (
            &["test.avl", "--alpha", "1,x"],
            "\"x\" is neither a finite number nor a range FROM:TO:COUNT",
        ),
        (&["test.avl", "--alpha", ""], "is neither a finite number"),
        (
            &["test.avl", "--alpha", "inf"],
            "\"inf\" is neither a finite number",
        ),
        (
            &["test.avl", "--alpha", "0:20"],
            "must be FROM:TO:COUNT, such as 10:30:21",
        ),
        (
            &["test.avl", "--alpha", "0:20:1"],
            "must be a whole number from 2 up",
        ),
        (&["test.avl", "--alpha", "1", "--case", "0"], "--case <N>"),
        (&["test.avl", "--alpha", "1", "--force"], "--output <FILE>"),
        (&["test.avl", "--alpha", "1", "--mach", "nan"], "--mach <M>"),
    ] {
        let (code, out, err) = run(&dir, args);
        assert_eq!((code, out.as_str()), (Some(2), ""), "{args:?}");
        assert!(err.contains(want), "{args:?}: {err}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
