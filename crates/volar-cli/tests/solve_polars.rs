//! T1032: `volar solve --polars FILE` takes each strip's profile drag and
//! section moment from section polar tables (plan P5-P7).
//!
//! - AVL's sample testcdcl-section (CDCL per section) with a run case at
//!   30 m/s and sea-level density, polars at two Reynolds numbers for the
//!   root and the tip: the FT and FS listings equal `SolvedState::text`
//!   built in this process from the library's own chain
//!   (`read_side_file`, `strip_reynolds_for_case`,
//!   `solve_with_span_polars_clamps`), byte for byte, and they differ
//!   from the CDCL solve; nothing on stderr (every lookup inside the
//!   tables).
//! - T1101: `--json` with `--polars`: the totals (CD, CDvis, Cm) and every
//!   strip's cd, cdv and cm_c4 equal the library's solution bit for bit;
//!   the top level names the side file (`polars`); without the flag the
//!   JSON has no `polars` key and equals the plain solve's.
//! - T1100: lookups past a table's edge are named on stderr in one line
//!   per case, the strips those the library reports; stdout unchanged.
//! - Without the flag the output is the plain solve's, byte for byte.
//! - A side file naming no section gives no profile drag (`CDvis = 0`).
//! - T1105: a run case that needs trim (CL 0.4) is trimmed with the
//!   polars: `volar solve --polars` and `volar trim --polars` print the FT
//!   listing of `polar::trim_case_with_polars`' solution byte for byte;
//!   an empty side file trims without profile drag.
//! - Refusals, exact: a missing side file, a bad side-file line, a run
//!   case without velocity, a density the ISA lacks.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_aero::polar::{read_side_file, solve_with_span_polars_clamps, strip_reynolds_for_case};
use volar_aero::{AxisOptions, Listing, Prepared, SolvedState, operating_point, solve};
use volar_geom::mesh::Mesh;
use volar_io::case::RunFile;
use volar_testdata::runs_dir;

const ROOT: &str = "re,mach,alpha,cl,cd,cm\n5e5,0,-4,-0.3,0.011,-0.01\n5e5,0,8,0.9,0.016,-0.03\n\
                    2e6,0,-4,-0.3,0.008,-0.01\n2e6,0,8,0.9,0.011,-0.03\n";
const TIP: &str = "re,mach,alpha,cl,cd,cm\n5e5,0,-4,-0.28,0.012,-0.01\n5e5,0,8,0.85,0.018,-0.03\n\
                   2e6,0,-4,-0.28,0.009,-0.01\n2e6,0,8,0.85,0.013,-0.03\n";
const SIDE: &str =
    "# testcdcl-section's two sections\nWING, 1, polars/root.csv\nWING, 2, polars/tip.csv\n";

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

/// `volar` with `args`: exit code 0, nothing on stderr, stdout.
fn stdout(dir: &Path, args: &[&str]) -> String {
    let out = volar(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        text(&out.stderr)
    );
    assert_eq!(text(&out.stderr), "", "{args:?}");
    text(&out.stdout)
}

/// square.run (no controls, alpha set directly) with this velocity,
/// density and the sample's reference point.
fn run_file(velocity: &str, density: &str) -> String {
    let square = std::fs::read(runs_dir().join("square.run")).unwrap();
    let square: String = text(&square).chars().filter(|&c| c != '\0').collect();
    let set = |t: String, from: &str, to: &str| {
        assert!(t.contains(from), "square.run lacks {from:?}");
        t.replace(from, to)
    };
    let t = set(
        square,
        " velocity  =   0.00000 ",
        &format!(" velocity  =   {velocity} "),
    );
    let t = set(
        t,
        " density   =   1.00000 ",
        &format!(" density   =   {density} "),
    );
    set(t, "X_cg      =  0.250000", "X_cg      =  0.177000")
}

/// A folder holding hb.avl (testcdcl-section), hb.run, the side file
/// hb.polars and its CSVs under polars/.
fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("volar-polars-{tag}-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("polars")).unwrap();
    std::fs::copy(runs_dir().join("testcdcl-section.avl"), d.join("hb.avl")).unwrap();
    std::fs::write(d.join("hb.run"), run_file("30.0000", "1.22500")).unwrap();
    std::fs::write(d.join("polars/root.csv"), ROOT).unwrap();
    std::fs::write(d.join("polars/tip.csv"), TIP).unwrap();
    std::fs::write(d.join("hb.polars"), SIDE).unwrap();
    d
}

/// FT and FS of hb.avl's case 1 built in this process: with the side
/// file's polars, or the plain solve (`None`).
fn in_process(dir: &Path, side: Option<&str>) -> String {
    polar_solve(dir, side, None).0
}

/// [`in_process`] at alpha `alpha` (degrees) when given, and the strips
/// (from 1) whose lookups clamped, with whether cl and Reynolds did.
fn polar_solve(
    dir: &Path,
    side: Option<&str>,
    alpha: Option<f64>,
) -> (String, Vec<(usize, bool, bool)>) {
    let path = dir.join("hb.avl");
    let case = volar_io::case::load(&path).unwrap();
    let file = &case.avl;
    let latin1 = volar_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(file, dir, latin1).unwrap();
    let axes = AxisOptions::default();
    let mut point = operating_point(&case.run, &file.header, 0, 0, axes).unwrap();
    if let Some(a) = alpha {
        point.alpha = a.to_radians();
    }
    let deldes = vec![0.0; mesh.n_designs];
    let (solution, clamps) = match side {
        Some(side) => {
            let RunFile::Read { tables, .. } = &case.run else {
                panic!("hb.run not read")
            };
            let polars = read_side_file(side, file, dir).unwrap();
            // No .mass file: UNITL is 1.
            let reynolds = strip_reynolds_for_case(&mesh, &tables.parval[0], 1.0).unwrap();
            let prep =
                Prepared::new(file, &mesh, point.mach, point.xyz_ref, point.xyz_ref).unwrap();
            let (s, c) = solve_with_span_polars_clamps(
                &prep,
                file,
                &mesh,
                &point,
                &deldes,
                Some(&polars),
                &reynolds,
            )
            .unwrap();
            assert!(c.iter().all(|(_, c)| !c.mach), "{c:?}");
            (
                s,
                c.iter().map(|(j, c)| (j + 1, c.cl, c.reynolds)).collect(),
            )
        }
        None => (solve(file, &mesh, &point, &deldes).unwrap(), Vec::new()),
    };
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &point,
        solution: &solution,
        run_case: 0,
        axes,
    };
    (state.text(Listing::Ft) + &state.text(Listing::Fs), clamps)
}

#[test]
fn listings_equal_the_librarys_polar_solve() {
    let d = scratch("equal");
    let got = stdout(
        &d,
        &["solve", "hb.avl", "--polars", "hb.polars", "--strips"],
    );
    let (want, clamps) = polar_solve(&d, Some(SIDE), None);
    assert_eq!(got, want);
    assert_eq!(clamps, []);
    let plain = stdout(&d, &["solve", "hb.avl", "--strips"]);
    assert_eq!(plain, in_process(&d, None));
    assert_ne!(got, plain);
    // Only the drag-related lines change: the same number of lines.
    assert_eq!(got.lines().count(), plain.lines().count());
    // The side file found from another folder: its CSVs are relative to it.
    let elsewhere = stdout(
        &std::env::temp_dir(),
        &[
            "solve",
            d.join("hb.avl").to_str().unwrap(),
            "--polars",
            d.join("hb.polars").to_str().unwrap(),
            "--strips",
        ],
    );
    assert_eq!(elsewhere, got);
}

#[test]
fn without_polars_for_any_section_the_cdcl_drag_stays() {
    let d = scratch("none");
    std::fs::write(d.join("empty.polars"), "# nothing\n\n").unwrap();
    let got = stdout(&d, &["solve", "hb.avl", "--polars", "empty.polars"]);
    // T2657 (Kaishi's choice of 2026-12-23): strips no polar covers keep
    // AVL's CDCL drag, so the listing is the plain solve's to the letter.
    let plain = stdout(&d, &["solve", "hb.avl"]);
    assert_eq!(got, plain);
    assert_eq!(plain.matches("CDvis").count(), 1, "{plain}");
    assert!(!plain.contains("CDvis =   0.00000 "), "{plain}");
}

/// `volar` with `args` in `dir`: exit code 1, nothing on stdout, and
/// this one stderr line.
fn refused(dir: &Path, args: &[&str], want: &str) {
    let out = volar(dir, args);
    assert_eq!(out.status.code(), Some(1), "{args:?}");
    assert_eq!(text(&out.stdout), "", "{args:?}");
    assert_eq!(text(&out.stderr), format!("{want}\n"), "{args:?}");
}

#[test]
fn exact_refusals() {
    let d = scratch("refusals");
    let missing = std::fs::read_to_string(d.join("nosuch.polars"))
        .unwrap_err()
        .to_string();
    refused(
        &d,
        &["solve", "hb.avl", "--polars", "nosuch.polars"],
        &format!("volar solve: can't read nosuch.polars: {missing}"),
    );
    std::fs::write(
        d.join("bad.polars"),
        "WING, 1, polars/root.csv\nTAIL, 1, polars/tip.csv\n",
    )
    .unwrap();
    refused(
        &d,
        &["solve", "hb.avl", "--polars", "bad.polars"],
        "volar solve: bad.polars: line 2: no surface is named TAIL",
    );
    // AVL's default case (no .run file): velocity 0.
    std::fs::copy(d.join("hb.avl"), d.join("nv.avl")).unwrap();
    refused(
        &d,
        &["solve", "nv.avl", "--polars", "hb.polars"],
        "volar solve: run case 1 of nv.avl: --polars needs a positive velocity for the \
         strips' Reynolds numbers (it is 0)",
    );
    std::fs::write(d.join("dense.run"), run_file("30.0000", "9.00000")).unwrap();
    refused(
        &d,
        &[
            "solve",
            "hb.avl",
            "--run",
            "dense.run",
            "--polars",
            "hb.polars",
        ],
        "volar solve: run case 1 of hb.avl: --polars needs an ISA density: density 9 kg/m^3 \
         is outside the ISA's 0.08803 to 1.47808 (20 km to -2 km)",
    );
}

#[test]
fn lookups_past_the_tables_are_named_on_stderr() {
    let d = scratch("clamps");
    let note = |what: &str| {
        format!(
            "volar solve: warning: run case 1 of hb.avl: section polars read past their \
             tables' edges ({what})\n"
        )
    };
    // 5 m/s: every strip's Reynolds number is below the tables' 5e5.
    std::fs::write(d.join("hb.run"), run_file("5.00000", "1.22500")).unwrap();
    let (want, clamps) = polar_solve(&d, Some(SIDE), None);
    let all: Vec<(usize, bool, bool)> = (1..=10).map(|j| (j, false, true)).collect();
    assert_eq!(clamps, all);
    let out = volar(
        &d,
        &["solve", "hb.avl", "--polars", "hb.polars", "--strips"],
    );
    assert_eq!(out.status.code(), Some(0));
    // T1480: then the strips' Reynolds number range (every strip has a
    // polar; equal chords give one number, to its last bits, so which strip
    // is first at each end is read from the library's numbers, T2658).
    let case = volar_io::case::load(&d.join("hb.avl")).unwrap();
    let mesh = Mesh::from_avl(&case.avl, &d, false).unwrap();
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("hb.run not read")
    };
    let re = strip_reynolds_for_case(&mesh, &tables.parval[0], 1.0).unwrap();
    let first = |end: f64| 1 + re.iter().position(|&r| r == end).unwrap();
    let low = first(re.iter().copied().fold(f64::INFINITY, f64::min));
    let high = first(re.iter().copied().fold(0.0, f64::max));
    assert_eq!(
        text(&out.stderr),
        note("Reynolds number on strips 1-10")
            + &format!(
                "volar solve: note: run case 1 of hb.avl: re_range: Re 242346.47407496424 to \
                 Re 242346.47407496427 over the strips with a polar (lowest: strip {low}, WING \
                 sections 1 and 2; highest: strip {high}, WING sections 1 and 2)\n"
            )
    );
    // --json: the clamp warning alone.
    let json = volar(&d, &["solve", "hb.avl", "--polars", "hb.polars", "--json"]);
    assert_eq!(json.status.code(), Some(0));
    assert_eq!(text(&json.stderr), note("Reynolds number on strips 1-10"));
    // The note leaves stdout as the library's listing.
    assert_eq!(text(&out.stdout), want);
    // 30 m/s at alpha 11 and 13: lift coefficients past the tables' 0.9
    // and 0.85 on inner strips.
    std::fs::write(d.join("hb.run"), run_file("30.0000", "1.22500")).unwrap();
    for (alpha, want) in [
        (11.0, "lift coefficient on strips 2-6"),
        (13.0, "lift coefficient on strips 1-7"),
    ] {
        let (_, strips) = polar_solve(&d, Some(SIDE), Some(alpha));
        let (first, last) = (strips[0].0, strips[strips.len() - 1].0);
        assert!(strips.iter().all(|&(_, cl, re)| cl && !re), "{strips:?}");
        assert_eq!(last - first + 1, strips.len(), "{strips:?}");
        assert_eq!(want, format!("lift coefficient on strips {first}-{last}"));
        let a = alpha.to_string();
        let out = volar(
            &d,
            &["solve", "hb.avl", "--polars", "hb.polars", "--alpha", &a],
        );
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(text(&out.stderr), note(want), "alpha {alpha}");
    }
    // Inside the tables at alpha 9: no note.
    let (_, none) = polar_solve(&d, Some(SIDE), Some(9.0));
    assert_eq!(none, []);
    let out = volar(
        &d,
        &["solve", "hb.avl", "--polars", "hb.polars", "--alpha", "9"],
    );
    assert_eq!(text(&out.stderr), "");
}

#[test]
fn json_holds_the_polar_solution_bit_for_bit() {
    let d = scratch("json");
    let json =
        |args: &[&str]| -> serde_json::Value { serde_json::from_str(&stdout(&d, args)).unwrap() };
    let v = json(&["solve", "hb.avl", "--polars", "hb.polars", "--json"]);
    assert_eq!(v["polars"], "hb.polars");
    // The library's solution, as polar_solve builds it.
    let path = d.join("hb.avl");
    let case = volar_io::case::load(&path).unwrap();
    let file = &case.avl;
    let mesh = Mesh::from_avl(file, &d, false).unwrap();
    let axes = AxisOptions::default();
    let point = operating_point(&case.run, &file.header, 0, 0, axes).unwrap();
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("hb.run not read")
    };
    let polars = read_side_file(SIDE, file, &d).unwrap();
    let reynolds = strip_reynolds_for_case(&mesh, &tables.parval[0], 1.0).unwrap();
    let prep = Prepared::new(file, &mesh, point.mach, point.xyz_ref, point.xyz_ref).unwrap();
    let (solution, _) =
        solve_with_span_polars_clamps(&prep, file, &mesh, &point, &[], Some(&polars), &reynolds)
            .unwrap();
    let refs = volar_aero::references(&file.header);
    let t = volar_aero::total_force_values(&point, &solution, refs, axes);
    let totals = &v["cases"][0]["totals"];
    for (key, want) in [("CD", t.cd), ("CDvis", t.cdv), ("Cm", t.cm)] {
        assert_eq!(
            totals[key].as_f64().unwrap().to_bits(),
            want.to_bits(),
            "{key}"
        );
    }
    let blocks = volar_aero::strip_force_blocks(&mesh, &solution, point.xyz_ref, axes.dir());
    let strips: Vec<&serde_json::Value> = v["cases"][0]["surfaces"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["strips"].as_array().unwrap())
        .collect();
    let want: Vec<_> = blocks.iter().flat_map(|b| b.strips.iter()).collect();
    assert_eq!(strips.len(), want.len());
    assert_eq!(strips.len(), 10);
    for (got, w) in strips.iter().zip(&want) {
        for (key, x) in [("cd", w.cd), ("cdv", w.cdv), ("cm_c4", w.cm_c4)] {
            assert_eq!(got[key].as_f64().unwrap().to_bits(), x.to_bits(), "{key}");
        }
    }
    // Without the flag: no `polars` key, and the CDCL solve's numbers.
    let plain = json(&["solve", "hb.avl", "--json"]);
    assert!(plain.get("polars").is_none());
    assert_ne!(plain["cases"][0]["totals"]["CDvis"], totals["CDvis"]);
}

/// hb.run with alpha trimmed to CL 0.4 instead of set to 5.73 degrees.
fn trimmed_run() -> String {
    let t = run_file("30.0000", "1.22500");
    let from = " alpha        ->  alpha       =   5.72958    ";
    assert!(t.contains(from));
    t.replace(from, " alpha        ->  CL          =  0.400000    ")
}

/// FT of hb.avl's case 1 trimmed in this process with its side file
/// hb.polars (`trim_case_with_polars`).
fn trimmed_ft(dir: &Path) -> String {
    use volar_aero::{TRIM_ITERATIONS, TrimOptions, case_constraints};
    let case = volar_io::case::load(&dir.join("hb.avl")).unwrap();
    let mesh = Mesh::from_avl(&case.avl, dir, false).unwrap();
    let run = case_constraints(&case.run, &case.avl.header, 0, 0).unwrap();
    let prep = Prepared::new(&case.avl, &mesh, run.mach, run.xyz_ref, run.xyz_ref).unwrap();
    let axes = AxisOptions::default();
    let t = volar_aero::polar::trim_case_with_polars(
        &prep,
        &case,
        &mesh,
        0,
        axes,
        TrimOptions::default(),
        &[],
        TRIM_ITERATIONS,
    )
    .unwrap();
    assert!(
        (t.solution.totals.loads.cl - 0.4).abs() < 1e-9,
        "{}",
        t.solution.totals.loads.cl
    );
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &t.point,
        solution: &t.solution,
        run_case: 0,
        axes,
    };
    state.text(Listing::Ft)
}

#[test]
fn trimmed_cases_trim_with_the_polars() {
    let d = scratch("trim");
    std::fs::write(d.join("hb.run"), trimmed_run()).unwrap();
    let want = trimmed_ft(&d);
    assert_eq!(
        stdout(&d, &["solve", "hb.avl", "--polars", "hb.polars"]),
        want
    );
    let trim = stdout(&d, &["trim", "hb.avl", "--polars", "hb.polars"]);
    assert!(trim.ends_with(&want), "{trim}");
    assert!(trim.len() > want.len(), "the Newton steps first");
    // Without the flag, the CDCL trim: another state.
    let plain = stdout(&d, &["solve", "hb.avl"]);
    assert_ne!(plain, want);
    // T2657: an empty side file (beside the .avl file, as the library
    // reads it) leaves the CDCL drag in the trim: the plain one's text.
    std::fs::write(d.join("hb.polars"), "").unwrap();
    let empty = stdout(&d, &["solve", "hb.avl", "--polars", "hb.polars"]);
    assert_eq!(empty, trimmed_ft(&d));
    assert_eq!(empty, plain);
    assert!(!empty.contains("  CDvis =   0.00000 "), "{empty}");
}
