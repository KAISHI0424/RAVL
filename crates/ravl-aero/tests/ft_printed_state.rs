//! T387: every reference FT output, the trimmed run cases too.
//!
//! T331 checks the 43 untrimmed cases from their files alone. The other
//! 46 need AVL's trim loop to find their state. Here every case is solved
//! at the state AVL printed in the output's own header (no trim), with
//! the body setup of the reference session (T098), and every number of
//! the output is compared.

mod common;

use common::{DTR, load_case, printed_point, solved};
use ravl_aero::{
    AxisOptions, OperatingPoint, Solution, references, session_body_reference,
    solve_with_body_setup,
};
use ravl_io::case::Case;
use ravl_testdata::{MrfFile, reference_case, sample_cases, workspace_root};

/// Results are compared to this fraction of the output's largest total.
const TOL: f64 = 1e-12;

/// The numbers of an FT output by the name they have in the file: the
/// first [`N_STATE`] describe the state, the rest are results.
const FT_NAMES: [&str; 30] = [
    "Sref", "Cref", "Bref", "Xref", "Yref", "Zref", "Alpha", "pb/2V", "p'b/2V", "Beta", "qc/2V",
    "Mach", "rb/2V", "r'b/2V", "CXtot", "Cltot", "Cl'tot", "CYtot", "Cmtot", "CZtot", "Cntot",
    "Cn'tot", "CLtot", "CDtot", "CDvis", "CDind", "CLff", "CDff", "CYff", "e",
];
const N_STATE: usize = 14;

/// What the `FT` output prints for a solution, in [`FT_NAMES`] order.
fn ft_values(case: &Case, p: &OperatingPoint, s: &Solution) -> [f64; 30] {
    let refs = references(&case.avl.header);
    let dir = AxisOptions::default().dir();
    let (ca, sa) = (p.alpha.cos(), p.alpha.sin());
    let w = p.wrot;
    let (cf, cm) = (s.totals.loads.cf, s.totals.loads.cm);
    let ff = s.far_field.value;
    [
        refs.sref,
        refs.cref,
        refs.bref,
        p.xyz_ref[0],
        p.xyz_ref[1],
        p.xyz_ref[2],
        p.alpha / DTR,
        dir * w.x * refs.bref / 2.0,
        dir * (w.x * ca + w.z * sa) * refs.bref / 2.0,
        p.beta / DTR,
        w.y * refs.cref / 2.0,
        p.mach,
        dir * w.z * refs.bref / 2.0,
        dir * (w.z * ca - w.x * sa) * refs.bref / 2.0,
        dir * cf.x,
        dir * cm.x,
        dir * (cm.x * ca + cm.z * sa),
        cf.y,
        cm.y,
        dir * cf.z,
        dir * cm.z,
        dir * (cm.z * ca - cm.x * sa),
        s.totals.loads.cl,
        s.totals.loads.cd,
        s.totals.cdv,
        s.totals.loads.cd - s.totals.cdv,
        ff.cl,
        ff.cd,
        ff.cy,
        ff.spanef,
    ]
}

fn printed(ft: &MrfFile, what: &str) -> [f64; 30] {
    FT_NAMES.map(|k| ft.scalar(k).unwrap_or_else(|| panic!("{what}: no {k}")))
}

/// The size results are measured against: the largest total AVL printed,
/// at least 1e-3.
fn size_of(want: &[f64; 30]) -> f64 {
    want[N_STATE..].iter().fold(1e-3f64, |a, x| a.max(x.abs()))
}

/// Compares our numbers with AVL's; returns the worst result error as a
/// fraction of the largest total.
fn compare(what: &str, ours: &[f64; 30], want: &[f64; 30]) -> Result<f64, String> {
    let size = size_of(want);
    let mut worst = 0.0f64;
    for (i, k) in FT_NAMES.iter().enumerate() {
        let (got, want) = (ours[i], want[i]);
        // The state went from the file to radians and unit rates and
        // back: rounding only (the rates are measured against the
        // largest of the three, since p' and r' mix two of them).
        let (err, tol) = if i < N_STATE {
            let scale = match *k {
                "pb/2V" | "p'b/2V" | "rb/2V" | "r'b/2V" => {
                    ours[7].abs().max(ours[12].abs()).max(f64::MIN_POSITIVE)
                }
                _ => want.abs().max(f64::MIN_POSITIVE),
            };
            ((got - want).abs() / scale, 1e-14)
        } else {
            worst = worst.max((got - want).abs() / size);
            ((got - want).abs() / size, TOL)
        };
        // A NaN is an error too.
        if err.is_nan() || err > tol {
            return Err(format!("{what}: {k} {got:e} vs {want:e} (error {err:e})"));
        }
    }
    Ok(worst)
}

/// What one output gave.
struct Checked {
    what: String,
    worst: f64,
    /// The state has a rotation rate.
    rotating: bool,
    /// The sample has bodies.
    bodies: bool,
}

/// One reference FT output: the solve at the state AVL printed, with the
/// body setup of the session (`session` true) or of a fresh run.
fn check_output(name: &str, ir: usize, session: bool) -> Result<Checked, String> {
    let what = format!("{name} ft-{}", ir + 1);
    let (case, mesh) = load_case(name);
    let ft = &reference_case(name).unwrap().forces[ir];
    let p = printed_point(&case, ft, ir, &what);
    let names: Vec<String> = case
        .avl
        .control_names()
        .iter()
        .map(|n| n.to_string())
        .collect();
    let avl_names: Vec<String> = ft.controls.iter().map(|c| c.0.clone()).collect();
    if names != avl_names {
        return Err(format!("{what}: controls {names:?} vs {avl_names:?}"));
    }
    // No run case sets a design variable.
    if ft.designs.len() != mesh.n_designs || !ft.designs.iter().all(|d| d.1 == 0.0) {
        return Err(format!("{what}: design values {:?}", ft.designs));
    }
    let sol = solved(&case, &mesh, &p, ir, session).map_err(|e| format!("{what}: {e}"))?;
    let ours = ft_values(&case, &p, &sol);
    let want = printed(ft, &what);
    let worst = compare(&what, &ours, &want)?;

    // The comparison sees an error of 100 times the limit in any single
    // result, so an empty list of differences means something.
    let size = size_of(&want);
    for i in N_STATE..ours.len() {
        let mut off = ours;
        off[i] += 100.0 * TOL * size;
        match compare(&what, &off, &want) {
            Err(e) if e.starts_with(&format!("{what}: {} ", FT_NAMES[i])) => {}
            other => return Err(format!("{what}: a shifted {} gave {other:?}", FT_NAMES[i])),
        }
    }
    // Rates of 1e-34, the trim loop's rounding, are not a rotation.
    let rotating = [want[7], want[10], want[12]].iter().any(|r| r.abs() > 1e-9);
    Ok(Checked {
        what,
        worst,
        rotating,
        bodies: !mesh.bodies.is_empty(),
    })
}

fn every_output() -> Vec<(String, usize)> {
    let mut jobs = Vec::new();
    for name in sample_cases() {
        let reference = reference_case(&name).unwrap();
        // One FT and one ST output per run case.
        assert_eq!(reference.forces.len(), reference.stability.len(), "{name}");
        jobs.extend((0..reference.forces.len()).map(|ir| (name.clone(), ir)));
    }
    jobs
}

fn untrimmed_cases() -> Vec<(String, usize)> {
    let list =
        std::fs::read_to_string(workspace_root().join("tests/data/untrimmed-cases.txt")).unwrap();
    list.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (head, _) = l.split_once(':').unwrap();
            let (name, ir) = head.split_once(' ').unwrap();
            (name.to_string(), ir.parse::<usize>().unwrap() - 1)
        })
        .collect()
}

fn run_all(session: bool) -> Vec<Result<Checked, String>> {
    use rayon::prelude::*;
    every_output()
        .par_iter()
        .map(|(name, ir)| check_output(name, *ir, session))
        .collect()
}

/// The task's check: the list of differences over all 89 outputs is empty.
#[test]
fn every_reference_ft_output_at_the_printed_state() {
    let jobs = every_output();
    let results = run_all(true);
    let bad: Vec<&str> = results
        .iter()
        .filter_map(|r| r.as_ref().err().map(|s| s.as_str()))
        .collect();
    assert!(
        bad.is_empty(),
        "{} of {} outputs differ:\n{}",
        bad.len(),
        jobs.len(),
        bad.join("\n")
    );
    let ok: Vec<&Checked> = results.iter().map(|r| r.as_ref().unwrap()).collect();
    let worst = ok
        .iter()
        .max_by(|a, b| a.worst.total_cmp(&b.worst))
        .unwrap();
    let untrimmed = untrimmed_cases();
    let trimmed = jobs.iter().filter(|j| !untrimmed.contains(j)).count();
    let rotating = ok.iter().filter(|c| c.rotating).count();
    let bodies = ok.iter().filter(|c| c.bodies).count();
    eprintln!(
        "{} outputs ({trimmed} trimmed, {rotating} with a rotation rate, {bodies} with bodies); \
         worst error {:e} of the largest total ({})",
        ok.len(),
        worst.worst,
        worst.what
    );
    assert_eq!((ok.len(), trimmed, rotating, bodies), COVERED);
}

/// Outputs, the trimmed ones among them, those whose state has a rotation
/// rate, and those of samples with bodies.
const COVERED: (usize, usize, usize, usize) = (89, 46, 6, 39);

/// The FT outputs cannot tell the session's body setup (T098) from a
/// fresh one: the bodies' setup point only enters with a rotation rate,
/// and the six outputs written at one (bd's run cases 2 to 7) are of a
/// session that never moves the reference point. A setup held elsewhere
/// would show: by far more than the limit.
#[test]
fn only_bds_turning_cases_rotate_and_their_body_setup_is_not_stale() {
    let results = run_all(false);
    let bad: Vec<&String> = results.iter().filter_map(|r| r.as_ref().err()).collect();
    assert!(bad.is_empty(), "{bad:?}");
    let rotating: Vec<&str> = results
        .iter()
        .flatten()
        .filter(|c| c.rotating)
        .map(|c| c.what.as_str())
        .collect();
    assert_eq!(
        rotating,
        [
            "bd ft-2", "bd ft-3", "bd ft-4", "bd ft-5", "bd ft-6", "bd ft-7"
        ]
    );
    let (case, mesh) = load_case("bd");
    assert!(!mesh.bodies.is_empty());
    let outputs = &reference_case("bd").unwrap().forces;
    assert_eq!(outputs.len(), 7);
    for (ir, ft) in outputs.iter().enumerate().skip(1) {
        let what = format!("bd ft-{}", ir + 1);
        let p = printed_point(&case, ft, ir, &what);
        let held = session_body_reference(&case.run, &case.avl.header, ir).unwrap();
        assert_eq!(held, p.xyz_ref, "{what}");
        // Bodies set up one chord further aft.
        let cref = references(&case.avl.header).cref;
        let stale = [held[0] + cref, held[1], held[2]];
        let designs = vec![0.0; mesh.n_designs];
        let sol = solve_with_body_setup(&case.avl, &mesh, &p, &designs, stale).unwrap();
        let err = compare(&what, &ft_values(&case, &p, &sol), &printed(ft, &what)).unwrap_err();
        assert!(err.starts_with(&format!("{what}: C")), "{err}");
        let size: f64 = err
            .rsplit_once("(error ")
            .and_then(|(_, e)| e.trim_end_matches(')').parse().ok())
            .unwrap();
        assert!(size > 1e4 * TOL, "{err}");
    }
}
