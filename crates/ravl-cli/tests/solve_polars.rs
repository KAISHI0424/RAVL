//! T1032: `ravl solve --polars FILE` takes each strip's profile drag from
//! section polar tables (`Prepared::solve_with_polars`, plan P6/P7).
//!
//! - AVL's sample testcdcl-section (CDCL per section) with a run case at
//!   30 m/s and sea-level density, polars at two Reynolds numbers for the
//!   root and one for the tip: the FT and FS listings equal
//!   `SolvedState::text` built in this process from the library's own
//!   chain (`read_side_file`, `strip_weights`, `strip_reynolds_for_case`,
//!   `polar_drag`, `solve_with_polars`), byte for byte, and they differ
//!   from the CDCL solve.
//! - Without the flag the output is the plain solve's, byte for byte.
//! - A side file naming no section gives no profile drag (`CDvis = 0`).
//! - Refusals, exact: a missing side file, a bad side-file line, a run
//!   case without velocity, a density the ISA lacks, a run case that
//!   needs trim (EXEC has no polar drag).

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use ravl_aero::polar::{polar_drag, read_side_file, strip_reynolds_for_case, strip_weights};
use ravl_aero::{AxisOptions, Listing, Prepared, SolvedState, operating_point, solve};
use ravl_geom::mesh::Mesh;
use ravl_io::case::RunFile;
use ravl_testdata::runs_dir;

const ROOT: &str = "re,mach,alpha,cl,cd,cm\n5e5,0,-4,-0.3,0.011,-0.01\n5e5,0,8,0.9,0.016,-0.03\n\
                    2e6,0,-4,-0.3,0.008,-0.01\n2e6,0,8,0.9,0.011,-0.03\n";
const TIP: &str = "re,mach,alpha,cl,cd,cm\n5e5,0,-4,-0.28,0.012,-0.01\n5e5,0,8,0.85,0.018,-0.03\n";
const SIDE: &str =
    "# testcdcl-section's two sections\nWING, 1, polars/root.csv\nWING, 2, polars/tip.csv\n";

fn ravl(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("ravl")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// `ravl` with `args`: exit code 0, nothing on stderr, stdout.
fn stdout(dir: &Path, args: &[&str]) -> String {
    let out = ravl(dir, args);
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
    let d = std::env::temp_dir().join(format!("ravl-polars-{tag}-{}", std::process::id()));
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
    let path = dir.join("hb.avl");
    let case = ravl_io::case::load(&path).unwrap();
    let file = &case.avl;
    let latin1 = ravl_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(file, dir, latin1).unwrap();
    let axes = AxisOptions::default();
    let point = operating_point(&case.run, &file.header, 0, 0, axes).unwrap();
    let deldes = vec![0.0; mesh.n_designs];
    let solution = match side {
        Some(side) => {
            let RunFile::Read { tables, .. } = &case.run else {
                panic!("hb.run not read")
            };
            let polars = read_side_file(side, file, dir).unwrap();
            let weights = strip_weights(file).unwrap();
            // No .mass file: UNITL is 1.
            let reynolds = strip_reynolds_for_case(&mesh, &tables.parval[0], 1.0).unwrap();
            assert!(
                reynolds.iter().all(|&r| (1.4e6..1.5e6).contains(&r)),
                "{reynolds:?}"
            );
            let drag = polar_drag(&polars, &weights, &reynolds, point.mach);
            let prep =
                Prepared::new(file, &mesh, point.mach, point.xyz_ref, point.xyz_ref).unwrap();
            prep.solve_with_polars(file, &mesh, &point, &deldes, &drag)
                .unwrap()
        }
        None => solve(file, &mesh, &point, &deldes).unwrap(),
    };
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &point,
        solution: &solution,
        run_case: 0,
        axes,
    };
    state.text(Listing::Ft) + &state.text(Listing::Fs)
}

#[test]
fn listings_equal_the_librarys_polar_solve() {
    let d = scratch("equal");
    let got = stdout(
        &d,
        &["solve", "hb.avl", "--polars", "hb.polars", "--strips"],
    );
    assert_eq!(got, in_process(&d, Some(SIDE)));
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
fn without_polars_for_any_section_there_is_no_profile_drag() {
    let d = scratch("none");
    std::fs::write(d.join("empty.polars"), "# nothing\n\n").unwrap();
    let got = stdout(&d, &["solve", "hb.avl", "--polars", "empty.polars"]);
    let cdvis: Vec<&str> = got.lines().filter(|l| l.contains("CDvis")).collect();
    assert_eq!(cdvis.len(), 1, "{got}");
    assert!(cdvis[0].starts_with("  CDvis =   0.00000 "), "{}", cdvis[0]);
    // The plain solve has AVL's CDCL drag there.
    let plain = stdout(&d, &["solve", "hb.avl"]);
    assert!(!plain.contains("CDvis =   0.00000 "), "{plain}");
}

/// `ravl` with `args` in `dir`: exit code 1, nothing on stdout, and
/// this one stderr line.
fn refused(dir: &Path, args: &[&str], want: &str) {
    let out = ravl(dir, args);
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
        &format!("ravl solve: can't read nosuch.polars: {missing}"),
    );
    std::fs::write(
        d.join("bad.polars"),
        "WING, 1, polars/root.csv\nTAIL, 1, polars/tip.csv\n",
    )
    .unwrap();
    refused(
        &d,
        &["solve", "hb.avl", "--polars", "bad.polars"],
        "ravl solve: bad.polars: line 2: no surface is named TAIL",
    );
    // AVL's default case (no .run file): velocity 0.
    std::fs::copy(d.join("hb.avl"), d.join("nv.avl")).unwrap();
    refused(
        &d,
        &["solve", "nv.avl", "--polars", "hb.polars"],
        "ravl solve: run case 1 of nv.avl: --polars needs a positive velocity for the \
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
        "ravl solve: run case 1 of hb.avl: --polars needs an ISA density: density 9 kg/m^3 \
         is outside the ISA's 0.08803 to 1.47808 (20 km to -2 km)",
    );
    // vanilla's case 1 needs trim.
    let runs = runs_dir();
    let empty = d.join("empty.polars");
    std::fs::write(&empty, "").unwrap();
    refused(
        &runs,
        &["solve", "vanilla.avl", "--polars", empty.to_str().unwrap()],
        "ravl solve: run case 1 of vanilla.avl needs trim; --polars solves only run cases \
         that set alpha, beta, the rates and the controls directly",
    );
}
