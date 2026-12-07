//! T098: the neutral point and the spiral-stability parameter at the end
//! of AVL's ST output (`DERMATS` in aoutput.f).
//!
//! Every reference ST output is checked. The 43 untrimmed cases run from
//! their files alone (`ravl_aero::exec`); for the trimmed ones the state
//! AVL trimmed to is read from the output's own header lines, and the
//! solve runs there.
//!
//! The reference outputs come from one AVL session per sample that runs
//! the run cases in order. AVL keeps the bodies' setup of the first case
//! (`ravl_aero::body_setup_reference`), so a later case with another
//! centre of gravity has rate derivatives that no fresh run gives: the
//! checks here follow the session, and one test shows that the outputs
//! tell the two apart.

use ravl_aero::{
    AxisOptions, OperatingPoint, Solution, StabilitySummary, Totals, body_setup_reference,
    operating_point, references, session_body_reference, solve, solve_with_body_setup,
    stability_rates, stability_summary, vinfab,
};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::case::{Case, RunFile, load};
use ravl_io::run::tables::Parameter;
use ravl_testdata::{MrfFile, reference_case, runs_dir, sample_cases, workspace_root};

const XNP: &str = "Neutral point Xnp";
const SPIRAL: &str = "Clb Cnr / Clr Cnb ( > 1 if spirally stable )";
const DTR: f64 = std::f64::consts::PI / 180.0;

fn load_case(name: &str) -> (Case, Mesh) {
    let dir = runs_dir();
    let path = dir.join(format!("{name}.avl"));
    let case = load(&path).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let latin1 = ravl_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(&case.avl, &dir, latin1).unwrap_or_else(|e| panic!("{name}: {e}"));
    (case, mesh)
}

fn summary(case: &Case, p: &OperatingPoint, t: &Totals) -> StabilitySummary {
    let dir = AxisOptions::default().dir();
    stability_summary(
        t,
        &vinfab(p.alpha, p.beta),
        &stability_rates(p.wrot, p.alpha, dir),
        p.alpha,
        p.xyz_ref[0],
        references(&case.avl.header),
    )
}

/// The solve of run case `ir` (from 0) as the reference session made it.
fn solved(case: &Case, mesh: &Mesh, p: &OperatingPoint, ir: usize) -> Solution {
    let body_ref = session_body_reference(&case.run, &case.avl.header, ir).unwrap();
    solve_with_body_setup(&case.avl, mesh, p, &vec![0.0; mesh.n_designs], body_ref).unwrap()
}

/// The state an ST (or FT) output was written at, from its header lines;
/// `CDo` is not printed, so it comes from the run case.
fn printed_point(case: &Case, st: &MrfFile, ir: usize, what: &str) -> OperatingPoint {
    let s = |k: &str| st.scalar(k).unwrap_or_else(|| panic!("{what}: no {k}"));
    let refs = references(&case.avl.header);
    let dir = AxisOptions::default().dir();
    assert!(
        st.text.iter().any(|l| l.contains("Standard axis")),
        "{what}: AVL's default axes"
    );
    OperatingPoint {
        alpha: s("Alpha") * DTR,
        beta: s("Beta") * DTR,
        wrot: Vec3::new(
            dir * s("pb/2V") * 2.0 / refs.bref,
            s("qc/2V") * 2.0 / refs.cref,
            dir * s("rb/2V") * 2.0 / refs.bref,
        ),
        delcon: st.controls.iter().map(|c| c.1).collect(),
        mach: s("Mach"),
        xyz_ref: [s("Xref"), s("Yref"), s("Zref")],
        cdref: match &case.run {
            RunFile::Read { tables, .. } => tables.parval[ir][Parameter::Cd0 as usize],
            _ => case.avl.header.cdp_used(),
        },
    }
}

/// Compares with the two lines of the ST output; returns the errors
/// (relative; 0 where AVL wrote its "no value" number and RAVL has none).
fn compare(
    what: &str,
    got: &StabilitySummary,
    st: &MrfFile,
    cref: f64,
) -> Result<[f64; 2], String> {
    let want = [
        st.scalar(XNP).unwrap_or_else(|| panic!("{what}: no Xnp")),
        st.scalar(SPIRAL)
            .unwrap_or_else(|| panic!("{what}: no spiral parameter")),
    ];
    let (xnp, bb) = got.file_values();
    let ours = [xnp, bb];
    let mut errors = [0.0; 2];
    for (k, name) in ["Xnp", "spiral parameter"].iter().enumerate() {
        if want[k] == StabilitySummary::MISSING || ours[k] == StabilitySummary::MISSING {
            // "No value" must be said by both, exactly.
            if ours[k].to_bits() != want[k].to_bits() {
                return Err(format!("{what}: {name} {:e} vs {:e}", ours[k], want[k]));
            }
            continue;
        }
        // The neutral point is a place: its error is measured in chords.
        let scale = if k == 0 { cref } else { want[k].abs() };
        let err = (ours[k] - want[k]).abs() / scale;
        if err.is_nan() || err > TOL[k] {
            return Err(format!(
                "{what}: {name} {:e} vs {:e} (error {err:e})",
                ours[k], want[k]
            ));
        }
        errors[k] = err;
    }
    Ok(errors)
}

/// One output's errors and which of the two numbers it has, or what differs.
type Checked = Result<([f64; 2], [bool; 2]), String>;

/// Limits: the neutral point in chords, the spiral parameter relative.
const TOL: [f64; 2] = [1e-11, 1e-9];

fn untrimmed_cases() -> Vec<(String, usize)> {
    let list =
        std::fs::read_to_string(workspace_root().join("tests/data/untrimmed-cases.txt")).unwrap();
    list.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (head, _) = l.split_once(':').unwrap();
            let (name, ir) = head.split_once(' ').unwrap();
            (name.to_string(), ir.parse().unwrap())
        })
        .collect()
}

/// The task's check: every untrimmed case, from its files alone.
#[test]
fn untrimmed_cases_from_their_files_give_avls_two_numbers() {
    use rayon::prelude::*;
    let cases = untrimmed_cases();
    assert_eq!(cases.len(), 43);
    let results: Vec<Checked> = cases
        .par_iter()
        .map(|(name, ir)| {
            let what = format!("{name} st-{ir}");
            let (case, mesh) = load_case(name);
            let p = operating_point(
                &case.run,
                &case.avl.header,
                mesh.n_controls,
                ir - 1,
                AxisOptions::default(),
            )
            .map_err(|e| format!("{what}: {e}"))?;
            let sol = solved(&case, &mesh, &p, ir - 1);
            let got = summary(&case, &p, &sol.totals);
            let st = &reference_case(name).unwrap().stability[ir - 1];
            let cref = references(&case.avl.header).cref;
            let e = compare(&what, &got, st, cref)?;
            Ok((e, [got.neutral_point.is_some(), got.spiral.is_some()]))
        })
        .collect();
    let bad: Vec<&str> = results
        .iter()
        .filter_map(|r| r.as_ref().err().map(|s| s.as_str()))
        .collect();
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    let ok: Vec<_> = results.iter().map(|r| r.as_ref().unwrap()).collect();
    let worst = |k: usize| ok.iter().map(|r| r.0[k]).fold(0.0f64, f64::max);
    let with = |k: usize| ok.iter().filter(|r| r.1[k]).count();
    eprintln!(
        "neutral point: {} cases, worst {:e} chords; spiral parameter: {} cases, worst {:e}",
        with(0),
        worst(0),
        with(1),
        worst(1)
    );
    // Every case has a lift slope; the spiral parameter needs a yawing
    // moment from sideslip and a rolling moment from yaw rate, which the
    // cases with a y symmetry plane and the plain wings do not have.
    assert_eq!((with(0), with(1)), (43, 18));
}

/// One reference ST output: the solve at the state AVL printed, with the
/// body setup of the session (`session` true) or of a fresh run.
fn check_output(name: &str, ir: usize, session: bool) -> Checked {
    let what = format!("{name} st-{}", ir + 1);
    let (case, mesh) = load_case(name);
    let outputs = &reference_case(name).unwrap().stability;
    let st = &outputs[ir];
    let p = printed_point(&case, st, ir, &what);
    if p.delcon.len() != mesh.n_controls {
        return Err(format!("{what}: {} deflections", p.delcon.len()));
    }
    // The session's history, read from the outputs themselves; the run
    // file must tell the same story.
    let history = outputs[..=ir].iter().enumerate().map(|(k, o)| {
        let q = printed_point(&case, o, k, &what);
        (q.mach, q.xyz_ref)
    });
    let held = body_setup_reference(history).unwrap();
    if Some(held) != session_body_reference(&case.run, &case.avl.header, ir) {
        return Err(format!("{what}: the run file gives another body setup"));
    }
    let body_ref = if session { held } else { p.xyz_ref };
    let sol = solve_with_body_setup(&case.avl, &mesh, &p, &vec![0.0; mesh.n_designs], body_ref)
        .map_err(|e| format!("{what}: {e}"))?;
    let got = summary(&case, &p, &sol.totals);
    let cref = references(&case.avl.header).cref;
    let e = compare(&what, &got, st, cref)?;
    Ok((e, [got.neutral_point.is_some(), got.spiral.is_some()]))
}

fn every_output() -> Vec<(String, usize)> {
    let mut jobs = Vec::new();
    for name in sample_cases() {
        let n = reference_case(&name).unwrap().stability.len();
        jobs.extend((0..n).map(|ir| (name.clone(), ir)));
    }
    assert_eq!(jobs.len(), 89);
    jobs
}

/// Every reference ST output, the trimmed cases at the state AVL printed.
#[test]
fn every_reference_st_output_has_these_two_numbers() {
    use rayon::prelude::*;
    let results: Vec<Checked> = every_output()
        .par_iter()
        .map(|(name, ir)| check_output(name, *ir, true))
        .collect();
    let bad: Vec<&str> = results
        .iter()
        .filter_map(|r| r.as_ref().err().map(|s| s.as_str()))
        .collect();
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    let ok: Vec<_> = results.iter().map(|r| r.as_ref().unwrap()).collect();
    let worst = |k: usize| ok.iter().map(|r| r.0[k]).fold(0.0f64, f64::max);
    let with = |k: usize| ok.iter().filter(|r| r.1[k]).count();
    eprintln!(
        "neutral point: {} outputs, worst {:e} chords; spiral parameter: {} outputs, worst {:e}",
        with(0),
        worst(0),
        with(1),
        worst(1)
    );
    assert_eq!((with(0), with(1)), COUNTS);
}

/// Outputs with a neutral point and with a spiral parameter.
const COUNTS: (usize, usize) = (89, 63);

/// AVL's stale body setup is in the reference outputs: a fresh solve of
/// each run case (the bodies set up about the case's own reference point)
/// misses exactly the later cases of the two samples with bodies whose run
/// cases move the centre of gravity, and by far more than the tolerance.
#[test]
fn only_the_sessions_body_setup_gives_the_later_cases_with_bodies() {
    use rayon::prelude::*;
    let jobs = every_output();
    let bad: Vec<String> = jobs
        .par_iter()
        .filter(|(name, ir)| check_output(name, *ir, false).is_err())
        .map(|(name, ir)| format!("{name} st-{}", ir + 1))
        .collect();
    let want: Vec<String> = ["bd2", "bdc"]
        .iter()
        .flat_map(|n| (2..=7).map(move |k| format!("{n} st-{k}")))
        .collect();
    assert_eq!(bad, want);
    // The first case of each is the one that set the bodies up.
    for name in ["bd2", "bdc"] {
        let (case, _) = load_case(name);
        let first = session_body_reference(&case.run, &case.avl.header, 0).unwrap();
        for ir in 1..7 {
            let held = session_body_reference(&case.run, &case.avl.header, ir).unwrap();
            assert_eq!(held, first, "{name} case {}", ir + 1);
        }
        assert_eq!(session_body_reference(&case.run, &case.avl.header, 7), None);
    }
}

/// Without a run file AVL has its one default case at the `.avl` file's
/// reference point, and a fresh solve is the session's solve.
#[test]
fn without_a_run_file_the_body_setup_is_at_the_files_reference_point() {
    let (case, mesh) = load_case("bd2");
    let header = &case.avl.header;
    assert_eq!(
        session_body_reference(&RunFile::Missing, header, 0),
        Some(header.xyz_ref)
    );
    assert_eq!(session_body_reference(&RunFile::Missing, header, 1), None);
    // The first run case set the bodies up at its own point: both solves
    // are the same there, bit for bit, and differ in the next case.
    let designs = vec![0.0; mesh.n_designs];
    let outputs = &reference_case("bd2").unwrap().stability;
    let run = |ir: usize, body_ref: Option<[f64; 3]>| {
        let p = printed_point(&case, &outputs[ir], ir, "bd2");
        let sol = match body_ref {
            Some(r) => solve_with_body_setup(&case.avl, &mesh, &p, &designs, r),
            None => solve(&case.avl, &mesh, &p, &designs),
        }
        .unwrap();
        (summary(&case, &p, &sol.totals), sol.totals)
    };
    let held = session_body_reference(&case.run, header, 0);
    assert_eq!(run(0, held), run(0, None));
    let (session, session_totals) = run(1, held);
    let (fresh, fresh_totals) = run(1, None);
    // No rotation in this case: its forces are the same either way, only
    // the rate derivatives move.
    assert_eq!(session_totals.loads, fresh_totals.loads);
    assert_eq!(session.neutral_point, fresh.neutral_point);
    let (a, b) = (session.spiral.unwrap(), fresh.spiral.unwrap());
    assert!((a - b).abs() > 1e-6 * a.abs(), "{a:e} vs {b:e}");
}
