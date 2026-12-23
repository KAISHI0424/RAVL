//! T335: EXEC's Newton loop. Every reference session (55 samples, 89 run
//! cases, `tools/run_avl_ref.sh`) is replayed: the cases run in order, each
//! starting from the state the previous one left (as AVL's globals do),
//! with the session's body setup. Each case must converge to the state its
//! FT output prints, in as many iterations as AVL's log shows, with the
//! steps AVL printed; and the iterations of run case 1 of the six probe
//! samples must pass through the states AVL's EXEC built its systems at
//! (`tests/data/probes/exec/`, T334).

mod common;

use common::{DTR, compare_mrf, load_case, printed_point, untrimmed_cases};
use volar_aero::{
    AxisOptions, Listing, OperatingPoint, Prepared, Session, SolvedState, TRIM_EPS,
    TRIM_ITERATIONS, TrimError, TrimLimit, Trimmed, case_constraints, constraint_residuals, exec,
    newton_system, references, session_body_reference, trim_listing,
};
use volar_geom::Vec3;
use volar_io::case::RunFile;
use volar_io::run::tables::Parameter;
use volar_testdata::{GLIBC_MATH, outputs_dir, reference_case, sample_cases, workspace_root};

/// Each run case's iteration block in a session log: the header line and
/// the step lines under it, in order (MODE's own EXEC comes after the run
/// cases' and is not read).
fn logged_blocks(log: &str) -> Vec<(String, Vec<String>)> {
    let lines: Vec<&str> = log.lines().collect();
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if !l.starts_with(" iter d(alpha)") {
            continue;
        }
        let steps = lines[i + 1..]
            .iter()
            .take_while(|s| {
                s.len() > 4 && s.as_bytes()[0] == b' ' && s[1..4].trim().parse::<usize>().is_ok()
            })
            .map(|s| s.to_string())
            .collect();
        out.push((l.to_string(), steps));
    }
    out
}

/// One replayed case: what, the trim, the FT state and the log's block.
struct Replayed {
    what: String,
    /// The run case, from 0.
    ir: usize,
    trimmed: Trimmed,
    printed: OperatingPoint,
    listing: String,
    logged: (String, Vec<String>),
}

/// One sample's session: its files, lattice and replayed cases.
struct Replay {
    name: String,
    case: volar_io::case::Case,
    mesh: volar_geom::mesh::Mesh,
    cases: Vec<Replayed>,
}

/// Every reference session, replayed once for all tests.
fn all_sessions() -> &'static [Replay] {
    use rayon::prelude::*;
    static ALL: std::sync::OnceLock<Vec<Replay>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| sample_cases().par_iter().map(|n| replay(n)).collect())
}

fn replay(name: &str) -> Replay {
    let (case, mesh) = load_case(name);
    let reference = reference_case(name).unwrap();
    let log = std::fs::read_to_string(outputs_dir().join(name).join("avl.log")).unwrap();
    let blocks = logged_blocks(&log);
    let names: Vec<Vec<u8>> = case
        .avl
        .control_names()
        .iter()
        .map(|n| n.as_bytes().to_vec())
        .collect();
    let name_refs: Vec<&[u8]> = names.iter().map(|n| n.as_slice()).collect();
    let mut session = Session::new();
    let mut out = Vec::new();
    for (ir, logged) in blocks.iter().enumerate().take(reference.forces.len()) {
        let what = format!("{name} case {}", ir + 1);
        let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, ir).unwrap();
        // Each case starts from the state the previous one left.
        let trimmed = session
            .exec(
                &case.avl,
                &mesh,
                &run,
                &vec![0.0; mesh.n_designs],
                TRIM_ITERATIONS,
                AxisOptions::default(),
            )
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        let printed = printed_point(&case, &reference.forces[ir], ir, &what);
        let listing = String::from_utf8(trim_listing(&name_refs, &trimmed.steps)).unwrap();
        out.push(Replayed {
            what,
            ir,
            trimmed,
            printed,
            listing,
            logged: logged.clone(),
        });
    }
    Replay {
        name: name.to_string(),
        case,
        mesh,
        cases: out,
    }
}

/// A printed step that is round-off: AVL's value and VOLAR's are both below
/// this, and need not agree.
const NOISE: f64 = 1e-9;

/// Whether two of AVL's `E11.3` numbers (`0.ddd E±ee`) are at most one
/// unit of the last printed digit apart, carries included.
fn last_digit_apart(a: &str, b: &str) -> bool {
    let unit = |t: &str| {
        let e: i32 = t.trim().rsplit('E').next().unwrap().parse().unwrap();
        10f64.powi(e - 3)
    };
    let (x, y): (f64, f64) = (a.trim().parse().unwrap(), b.trim().parse().unwrap());
    (x - y).abs() <= 1.000_001 * unit(a).max(unit(b))
}

#[test]
fn last_digit_apart_accepts_one_unit_only() {
    assert!(last_digit_apart("  0.858E-08", "  0.857E-08"));
    assert!(last_digit_apart(" -0.621E-10", " -0.620E-10"));
    assert!(last_digit_apart("  0.100E-07", "  0.999E-08"));
    assert!(!last_digit_apart("  0.859E-08", "  0.857E-08"));
    assert!(!last_digit_apart("  0.858E-08", " -0.858E-08"));
    assert!(!last_digit_apart("  0.858E-08", "  0.858E-07"));
}

#[test]
fn every_reference_session_replays() {
    let all: Vec<&Replayed> = all_sessions().iter().flat_map(|r| &r.cases).collect();
    let (mut cases, mut iterations, mut numbers, mut noise) = (0, 0, 0, 0);
    let mut off_by_one = 0usize;
    let mut worst = (0.0f64, String::new());
    for r in all {
        let (p, w) = (&r.trimmed.point, &r.printed);
        // The state, to 1e-8: angles in degrees, body rates per unit
        // length, deflections.
        let mut ours = vec![p.alpha / DTR, p.beta / DTR, p.wrot.x, p.wrot.y, p.wrot.z];
        let mut want = vec![w.alpha / DTR, w.beta / DTR, w.wrot.x, w.wrot.y, w.wrot.z];
        ours.extend(&p.delcon);
        want.extend(&w.delcon);
        for (k, (o, t)) in ours.iter().zip(&want).enumerate() {
            let err = (o - t).abs() / t.abs().max(1.0);
            if err > worst.0 {
                worst = (err, format!("{} variable {}", r.what, k + 1));
            }
            assert!(err < 1e-8, "{} variable {}: {o:e} vs {t:e}", r.what, k + 1);
        }
        // The iterations and the listing.
        let (head, logged) = &r.logged;
        let mut lines = r.listing.lines();
        assert_eq!(lines.next().unwrap(), head.as_str(), "{}", r.what);
        let ours: Vec<&str> = lines.collect();
        assert_eq!(ours.len(), logged.len(), "{}: iterations", r.what);
        for (o, l) in ours.iter().zip(logged) {
            assert_eq!(o.len(), l.len(), "{}: {o} vs {l}", r.what);
            assert_eq!(&o[..4], &l[..4]);
            for (a, b) in o.as_bytes()[4..]
                .chunks(11)
                .zip(l.as_bytes()[4..].chunks(11))
            {
                let (a, b) = (
                    std::str::from_utf8(a).unwrap(),
                    std::str::from_utf8(b).unwrap(),
                );
                let (x, y): (f64, f64) = (a.trim().parse().unwrap(), b.trim().parse().unwrap());
                numbers += 1;
                if x.abs() < NOISE && y.abs() < NOISE {
                    noise += 1;
                } else if GLIBC_MATH {
                    assert_eq!(a, b, "{}: step {o} vs {l}", r.what);
                } else if a != b {
                    // Off glibc a printed step may round to the next
                    // value of its last digit (Kaishi, 2026-12-11).
                    assert!(last_digit_apart(a, b), "{}: step {o} vs {l}", r.what);
                    off_by_one += 1;
                }
            }
        }
        cases += 1;
        iterations += ours.len();
    }
    eprintln!(
        "{cases} cases, {iterations} iterations, {numbers} printed steps ({noise} round-off, {off_by_one} one digit apart off glibc); \
         worst state error {:e} at {}",
        worst.0, worst.1
    );
    assert_eq!((cases, iterations, numbers, noise), COUNTS);
}

/// (run cases, Newton iterations, printed step values, those that are
/// round-off on both sides) over the 55 reference sessions.
const COUNTS: (usize, usize, usize, usize) = (89, 187, 1421, 1077);

/// The probe's systems (T334) were built at these states: VOLAR's loop
/// builds its systems at the same ones, iteration by iteration, for run
/// case 1 of the six probe samples (a fresh session each).
#[test]
fn iterations_pass_through_avls_states() {
    let mut checked = 0;
    for name in ["vanilla", "plane", "bd", "b737", "testdes", "supra"] {
        let path = workspace_root().join(format!("tests/data/probes/exec/{name}-1.txt"));
        let text = std::fs::read_to_string(path).unwrap();
        let nums =
            |l: &str| -> Vec<f64> { l.split_whitespace().map(|t| t.parse().unwrap()).collect() };
        let states: Vec<Vec<f64>> = text
            .lines()
            .filter_map(|l| l.strip_prefix(" XSTATE"))
            .map(|l| nums(l)[1..].to_vec())
            .collect();
        let deflections: Vec<Vec<f64>> = text
            .lines()
            .filter_map(|l| l.strip_prefix(" XDELCON"))
            .map(nums)
            .collect();
        let replayed = all_sessions().iter().find(|r| r.name == name).unwrap();
        let steps = &replayed.cases[0].trimmed.steps;
        assert_eq!(steps.len(), states.len(), "{name}");
        for (k, (s, (st, dc))) in steps
            .iter()
            .zip(states.iter().zip(&deflections))
            .enumerate()
        {
            let ours = [s.alpha, s.beta, s.wrot.x, s.wrot.y, s.wrot.z];
            let peak = st.iter().chain(dc).fold(1e-3f64, |a, x| a.max(x.abs()));
            for (o, t) in ours.iter().chain(&s.delcon).zip(st.iter().chain(dc)) {
                assert!(
                    (o - t).abs() < 1e-10 * peak,
                    "{name} iteration {}: {o:e} vs {t:e}",
                    k + 1
                );
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 17);
}

/// Plane's run case 1 as `replay` sets it up for a fresh session.
fn plane_case_one() -> (
    volar_io::case::Case,
    volar_geom::mesh::Mesh,
    Vec<usize>,
    Vec<f64>,
    OperatingPoint,
) {
    let (case, mesh) = load_case("plane");
    let RunFile::Read { tables: t, .. } = &case.run else {
        panic!("plane has a .run file");
    };
    let par = |k: Parameter| t.parval[0][k as usize];
    let start = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::new(0.0, 0.0, 0.0),
        delcon: vec![0.0; mesh.n_controls],
        mach: par(Parameter::Mach),
        xyz_ref: [
            par(Parameter::XCg),
            par(Parameter::YCg),
            par(Parameter::ZCg),
        ],
        cdref: par(Parameter::Cd0),
    };
    let (icon, conval) = (t.icon[0].clone(), t.conval[0].clone());
    (case, mesh, icon, conval, start)
}

fn run(
    case: &volar_io::case::Case,
    mesh: &volar_geom::mesh::Mesh,
    icon: &[usize],
    conval: &[f64],
    start: &OperatingPoint,
    niter: usize,
) -> Result<Trimmed, TrimError> {
    exec(
        &case.avl,
        mesh,
        icon,
        conval,
        start,
        &vec![0.0; mesh.n_designs],
        niter,
        AxisOptions::default(),
        start.xyz_ref,
    )
}

#[test]
fn failures_stop_as_avl_does() {
    let (case, mesh, icon, conval, start) = plane_case_one();
    // Plane trims in 3 iterations; 2 are not enough.
    assert_eq!(
        run(&case, &mesh, &icon, &conval, &start, 3)
            .unwrap()
            .steps
            .len(),
        3
    );
    let e = run(&case, &mesh, &icon, &conval, &start, 2).unwrap_err();
    assert!(matches!(&e, TrimError::NotConverged { steps, .. } if steps.len() == 2));
    assert_eq!(e.message(), " Trim convergence failed");
    // No iterations: the start state as it is (alpha 0, not trimmed, and
    // no direct setting), solved.
    let t = run(&case, &mesh, &icon, &conval, &start, 0).unwrap();
    assert!(t.steps.is_empty());
    assert_eq!(
        (t.point.alpha, t.point.delcon.clone()),
        (0.0, start.delcon.clone())
    );

    // A CL plane cannot reach: the first step takes alpha past 90 degrees.
    let mut high = conval.clone();
    high[5] = 60.0;
    let e = run(&case, &mesh, &icon, &high, &start, 20).unwrap_err();
    let TrimError::TooLarge {
        steps,
        limit,
        value,
        ..
    } = &e
    else {
        panic!("{e:?}");
    };
    assert_eq!((steps.len(), *limit), (1, TrimLimit::Alpha));
    assert!(*value > 90.0, "{value}");
    assert!(
        e.message()
            .starts_with(" Cannot trim.  Alpha too large.  a =")
    );

    // Alpha and beta both driven by CL (T333's session): X still runs
    // EXEC, which fails; AVL's own failure message is matched by text.
    let mut shared = icon.clone();
    shared[1] = 6;
    let mut cl = conval.clone();
    cl[5] = 0.5;
    let e = run(&case, &mesh, &shared, &cl, &start, 20).unwrap_err();
    assert!(
        matches!(e, TrimError::Singular { .. } | TrimError::TooLarge { .. }),
        "{e:?}"
    );
    let log = std::fs::read_to_string(workspace_root().join("tests/data/conset/plane-shared.log"))
        .unwrap();
    let line = log
        .lines()
        .find(|l| l.starts_with(" Cannot trim."))
        .unwrap();
    let avl = TrimError::TooLarge {
        steps: Vec::new(),
        limit: TrimLimit::Beta,
        value: line.split('=').nth(1).unwrap().trim().parse().unwrap(),
        point: Box::new(start.clone()),
    };
    assert_eq!(avl.message(), line);
    assert_eq!(avl.to_string(), line.trim_start());
    for (limit, text) in [
        (
            TrimLimit::RollRate,
            " Cannot trim.  Roll rate too large.  pb/2V =",
        ),
        (
            TrimLimit::PitchRate,
            " Cannot trim.  Pitch rate too large.  qc/2V =",
        ),
        (
            TrimLimit::YawRate,
            " Cannot trim.  Yaw rate too large.  rb/2V =",
        ),
    ] {
        let m = TrimError::TooLarge {
            steps: Vec::new(),
            limit,
            value: 0.5,
            point: Box::new(start.clone()),
        }
        .message();
        assert_eq!(m, format!("{text}  0.50000000000000000     "));
    }
}

/// The FT or ST file of every run case from VOLAR's own trim (not the
/// printed state) against AVL's, to 1e-10 of each line's largest value (at
/// least 1; the tasks ask for 1e-6). Returns the files compared and the
/// worst error with where it is.
fn own_trim_listing(which: Listing, file: &str) -> (usize, (f64, String)) {
    let mut files = 0;
    let mut worst = (0.0f64, String::new());
    for s in all_sessions() {
        for r in &s.cases {
            let state = SolvedState {
                case: &s.case,
                mesh: &s.mesh,
                point: &r.trimmed.point,
                solution: &r.trimmed.solution,
                run_case: r.ir,
                axes: AxisOptions::default(),
            };
            let path = outputs_dir()
                .join(&s.name)
                .join(format!("{file}-{}.txt", r.ir + 1));
            let avl = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
            let what = format!("{} {file}-{}", s.name, r.ir + 1);
            let w = compare_mrf(&what, &state.mrf(which).unwrap(), &avl, 1e-10);
            if w > worst.0 {
                worst = (w, what);
            }
            files += 1;
        }
    }
    (files, worst)
}

/// T732: the FT totals of every run case from VOLAR's own trim, the 46
/// trimmed ones among them, with each trimmed case's iteration count.
#[test]
fn trimmed_cases_give_avls_ft() {
    let (files, worst) = own_trim_listing(Listing::Ft, "ft");
    eprintln!("FT worst {:e} ({})", worst.0, worst.1);
    let untrimmed = untrimmed_cases();
    let mut histogram = std::collections::BTreeMap::new();
    for s in all_sessions() {
        for r in &s.cases {
            if !untrimmed.contains(&(s.name.clone(), r.ir + 1)) {
                eprintln!("{}: {} iterations", r.what, r.trimmed.steps.len());
                *histogram.entry(r.trimmed.steps.len()).or_insert(0) += 1;
            }
        }
    }
    assert_eq!(files, 89);
    // How many iterations the 46 trimmed cases took (as AVL's log shows).
    assert_eq!(
        histogram.into_iter().collect::<Vec<_>>(),
        [(2, 1), (3, 38), (4, 7)]
    );
}

/// T733: the stability derivatives (ST) of every run case from VOLAR's own
/// trim, with the session's body setup (T098).
#[test]
fn trimmed_cases_give_avls_st() {
    let (files, worst) = own_trim_listing(Listing::St, "st");
    eprintln!("ST worst {:e} ({})", worst.0, worst.1);
    assert_eq!(files, 89);
}

/// T756: a session carries AVL's operating state from one `X` to the
/// next, also past a failure.
#[test]
fn a_session_carries_the_state() {
    let (case, mesh) = load_case("plane");
    let n = mesh.n_controls;
    let run = case_constraints(&case.run, &case.avl.header, n, 0).unwrap();
    let mut session = Session::new();
    let fresh = session.start(&run, n);
    assert_eq!(
        (fresh.alpha, fresh.beta, fresh.wrot, fresh.delcon.clone()),
        (0.0, 0.0, Vec3::new(0.0, 0.0, 0.0), vec![0.0; n])
    );
    assert_eq!(
        (fresh.mach, fresh.xyz_ref, fresh.cdref),
        (run.mach, run.xyz_ref, run.cdref)
    );
    let axes = AxisOptions::default();
    let first = session
        .exec(&case.avl, &mesh, &run, &[], TRIM_ITERATIONS, axes)
        .unwrap();
    assert_eq!(first.steps.len(), 3);
    let after = session.start(&run, n);
    assert_eq!(after, first.point);
    // Executing again starts at the converged state: one step, below EPS.
    let again = session
        .exec(&case.avl, &mesh, &run, &[], TRIM_ITERATIONS, axes)
        .unwrap();
    assert_eq!(again.steps.len(), 1);
    assert_eq!(
        (again.steps[0].alpha, again.steps[0].delcon.clone()),
        (after.alpha, after.delcon.clone())
    );
    // A failing case leaves the state EXEC stopped at (the failing step
    // not taken): here the converged state after the direct settings
    // (plane's three rates are set to zero, which clears their round-off),
    // since the first step fails.
    let mut high = run.clone();
    high.conval[5] = 60.0;
    let mut at = session.start(&high, n);
    assert!(
        at.wrot != Vec3::new(0.0, 0.0, 0.0),
        "round-off left by the trim"
    );
    at.wrot = Vec3::new(0.0, 0.0, 0.0);
    let e = session
        .exec(&case.avl, &mesh, &high, &[], TRIM_ITERATIONS, axes)
        .unwrap_err();
    assert!(
        matches!(
            e,
            TrimError::TooLarge {
                limit: TrimLimit::Alpha,
                ..
            }
        ),
        "{e:?}"
    );
    assert_eq!(e.point(), Some(&at));
    assert_eq!(session.start(&high, n), at);
    // A case that sets alpha directly starts from it.
    let mut direct = run.clone();
    direct.icon[0] = 1;
    direct.conval[0] = 3.0;
    let t = session
        .exec(&case.avl, &mesh, &direct, &[], TRIM_ITERATIONS, axes)
        .unwrap();
    assert_eq!(t.steps[0].alpha, 3.0 * DTR);
}

/// T762: each step carries the residuals it started from. They must equal
/// `constraint_residuals` at the step's state (solved afresh with the
/// session's body setup), bit for bit, and `largest_residual` must be
/// their largest magnitude. The last step of a converged trim is the one
/// whose Newton update fell below `TRIM_EPS`, so its residuals are what
/// that update removes: below `TRIM_EPS` on every case (3.87e-7 at worst,
/// bd2 case 2), and never above the first step's.
#[test]
fn every_step_holds_the_residuals_it_started_from() {
    use rayon::prelude::*;
    let jobs: Vec<(&Replay, &Replayed)> = all_sessions()
        .iter()
        .flat_map(|s| s.cases.iter().map(move |r| (s, r)))
        .collect();
    let results: Vec<(usize, usize, f64, f64, String)> = jobs
        .par_iter()
        .map(|(s, r)| {
            let run =
                case_constraints(&s.case.run, &s.case.avl.header, s.mesh.n_controls, r.ir).unwrap();
            let body_ref = session_body_reference(&s.case.run, &s.case.avl.header, r.ir).unwrap();
            let refs = references(&s.case.avl.header);
            let prepared = Prepared::new(
                &s.case.avl,
                &s.mesh,
                r.trimmed.point.mach,
                r.trimmed.point.xyz_ref,
                body_ref,
            )
            .unwrap();
            let deldes = vec![0.0; s.mesh.n_designs];
            let (mut steps, mut numbers) = (0, 0);
            for (k, st) in r.trimmed.steps.iter().enumerate() {
                let mut p = r.trimmed.point.clone();
                p.alpha = st.alpha;
                p.beta = st.beta;
                p.wrot = st.wrot;
                p.delcon.clone_from(&st.delcon);
                let sol = prepared.solve(&s.case.avl, &s.mesh, &p, &deldes).unwrap();
                let want = constraint_residuals(
                    &run.icon,
                    &run.conval,
                    &p,
                    &sol.totals.loads,
                    &refs,
                    AxisOptions::default(),
                )
                .unwrap();
                assert_eq!(
                    st.residuals.len(),
                    st.step.len(),
                    "{} step {}",
                    r.what,
                    k + 1
                );
                for (i, (o, w)) in st.residuals.iter().zip(&want).enumerate() {
                    assert_eq!(
                        o.to_bits(),
                        w.to_bits(),
                        "{} step {} residual {}: {o:e} vs {w:e}",
                        r.what,
                        k + 1,
                        i + 1
                    );
                }
                let largest = want.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
                assert_eq!(
                    st.largest_residual.to_bits(),
                    largest.to_bits(),
                    "{}",
                    r.what
                );
                steps += 1;
                numbers += want.len();
            }
            let last = r.trimmed.steps.last().unwrap();
            let first = r.trimmed.steps[0].largest_residual;
            (steps, numbers, last.largest_residual, first, r.what.clone())
        })
        .collect();
    let steps: usize = results.iter().map(|r| r.0).sum();
    let numbers: usize = results.iter().map(|r| r.1).sum();
    let worst_last =
        results
            .iter()
            .map(|r| (r.2, r.4.clone()))
            .fold(
                (0.0f64, String::new()),
                |a, b| if b.0 > a.0 { b } else { a },
            );
    println!("steps {steps}, residuals {numbers}, worst last step {worst_last:?}");
    // Every step of every case, and every number in them.
    assert_eq!((steps, numbers), (187, 1421));
    for r in &results {
        // The last step starts below the trim's own limit, and no trim
        // ends further from its constraints than it started.
        assert!(r.2 < TRIM_EPS, "{}: last step's residual {:e}", r.4, r.2);
        assert!(r.2 <= r.3, "{}: {:e} after {:e}", r.4, r.2, r.3);
    }
    assert_eq!(worst_last.1, "bd2 case 2");
    assert!(
        (3.8e-7..3.9e-7).contains(&worst_last.0),
        "worst last step {worst_last:?}"
    );
}

/// The largest-residual ratio `r_{k+1} / r_k^2` T769 allows (residuals in
/// AVL's mixed units: radians, rates per unit length, CL, moments,
/// degrees; vanilla reaches 1.17). A residual below `QUAD_FLOOR` is round-off and ends the
/// check.
const QUAD_C: f64 = 2.0;
const QUAD_FLOOR: f64 = 1e-12;

/// The pairs (k, k+1) from the second step on whose ratio is checked, and
/// the worst ratio.
fn quadratic_ratios(res: &[f64]) -> Vec<f64> {
    (1..res.len().saturating_sub(1))
        .filter(|&k| res[k + 1] > QUAD_FLOOR)
        .map(|k| res[k + 1] / (res[k] * res[k]))
        .collect()
}

/// Solves `a x = b` by Gaussian elimination with partial pivoting (the
/// damped loop below needs a solver of its own).
fn gauss(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n)
            .max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))
            .unwrap();
        a.swap(c, p);
        b.swap(c, p);
        let (top, below) = a.split_at_mut(c + 1);
        let pivot = &top[c];
        for (r, row) in below.iter_mut().enumerate() {
            let f = row[c] / pivot[c];
            for (x, p) in row[c..].iter_mut().zip(&pivot[c..]) {
                *x -= f * p;
            }
            b[c + 1 + r] -= f * b[c];
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let s: f64 = (r + 1..n).map(|k| a[r][k] * x[k]).sum();
        x[r] = (b[r] - s) / a[r][r];
    }
    x
}

/// T769: where AVL's Jacobian misses no term (no bodies, `CDo` 0: the
/// missing terms are the bodies' drag in the CL row and `CDREF` in the CY
/// row), the Newton loop converges quadratically: from the second step on,
/// each step's largest residual is at most `QUAD_C` times the square of
/// the one before (until round-off). A damped loop (half of each update)
/// on vanilla case 1 breaks the bound, so the check can fail.
#[test]
fn the_residual_falls_quadratically() {
    let (mut cases, mut pairs) = (0, 0);
    let mut worst = (0.0f64, String::new());
    for s in all_sessions() {
        for r in &s.cases {
            if !s.mesh.bodies.is_empty() || r.trimmed.point.cdref != 0.0 {
                continue;
            }
            cases += 1;
            let res: Vec<f64> = r.trimmed.steps.iter().map(|x| x.largest_residual).collect();
            for q in quadratic_ratios(&res) {
                pairs += 1;
                assert!(q <= QUAD_C, "{}: ratio {q:e} in {res:?}", r.what);
                if q > worst.0 {
                    worst = (q, r.what.clone());
                }
            }
        }
    }
    eprintln!("{cases} cases, {pairs} ratios, worst {worst:?}");
    // 45 such cases; most converge in one or two steps, so 10 ratios. The
    // largest are vanilla's (about 1.2, its CL row's scale); the others
    // stay below 0.1.
    assert_eq!((cases, pairs), (45, 10));
    assert_eq!(worst.1, "vanilla case 3");
    assert!((1.17..1.18).contains(&worst.0), "{worst:?}");

    // The damped loop from the state vanilla case 1 started at.
    let s = all_sessions().iter().find(|s| s.name == "vanilla").unwrap();
    let r = &s.cases[0];
    let run = case_constraints(&s.case.run, &s.case.avl.header, s.mesh.n_controls, 0).unwrap();
    let refs = references(&s.case.avl.header);
    let prepared = Prepared::new(
        &s.case.avl,
        &s.mesh,
        r.trimmed.point.mach,
        r.trimmed.point.xyz_ref,
        session_body_reference(&s.case.run, &s.case.avl.header, 0).unwrap(),
    )
    .unwrap();
    let first = &r.trimmed.steps[0];
    let mut p = r.trimmed.point.clone();
    (p.alpha, p.beta, p.wrot) = (first.alpha, first.beta, first.wrot);
    p.delcon.clone_from(&first.delcon);
    let mut damped = Vec::new();
    for _ in 0..6 {
        let sol = prepared
            .solve(&s.case.avl, &s.mesh, &p, &vec![0.0; s.mesh.n_designs])
            .unwrap();
        let (vres, vsys) = newton_system(
            &run.icon,
            &run.conval,
            &p,
            &sol.totals,
            &refs,
            AxisOptions::default(),
        )
        .unwrap();
        damped.push(vres.iter().map(|v| v.abs()).fold(0.0f64, f64::max));
        let d = gauss(vsys, vres);
        p.alpha -= 0.5 * d[0];
        p.beta -= 0.5 * d[1];
        p.wrot = Vec3::new(
            p.wrot.x - 0.5 * d[2],
            p.wrot.y - 0.5 * d[3],
            p.wrot.z - 0.5 * d[4],
        );
        for (c, dd) in p.delcon.iter_mut().zip(&d[5..]) {
            *c -= 0.5 * dd;
        }
    }
    // Its first residual is the Newton loop's, and it does fall, but only
    // linearly.
    assert_eq!(damped[0].to_bits(), first.largest_residual.to_bits());
    assert!(damped.windows(2).all(|w| w[1] < w[0]), "{damped:?}");
    let q = quadratic_ratios(&damped);
    assert!(q.iter().any(|&q| q > QUAD_C), "damped {damped:?}: {q:?}");
}

/// T772: the listings of a trimmed state need no new solve. The solution a
/// trim returns is the one at its final state: FT, ST, FN and FS built
/// from it equal, byte for byte, those built from a fresh solve at that
/// state (with the session's body setup), on every trimmed reference case,
/// and so do the MRF files and the solutions themselves.
#[test]
fn a_trim_carries_its_final_solution() {
    use rayon::prelude::*;
    let untrimmed = untrimmed_cases();
    let jobs: Vec<(&Replay, &Replayed)> = all_sessions()
        .iter()
        .flat_map(|s| s.cases.iter().map(move |r| (s, r)))
        .filter(|(s, r)| !untrimmed.contains(&(s.name.clone(), r.ir + 1)))
        .collect();
    let compared: usize = jobs
        .par_iter()
        .map(|(s, r)| {
            let body_ref = session_body_reference(&s.case.run, &s.case.avl.header, r.ir).unwrap();
            let fresh = volar_aero::solve_with_body_setup(
                &s.case.avl,
                &s.mesh,
                &r.trimmed.point,
                &vec![0.0; s.mesh.n_designs],
                body_ref,
            )
            .unwrap();
            let state = |solution| SolvedState {
                case: &s.case,
                mesh: &s.mesh,
                point: &r.trimmed.point,
                solution,
                run_case: r.ir,
                axes: AxisOptions::default(),
            };
            // The text prints too few digits to tell a state one step
            // earlier: compare the solutions themselves too.
            assert!(r.trimmed.solution == fresh, "{}", r.what);
            let (kept, again) = (state(&r.trimmed.solution), state(&fresh));
            for which in [Listing::Ft, Listing::St, Listing::Fn, Listing::Fs] {
                assert_eq!(kept.text(which), again.text(which), "{} {which:?}", r.what);
                assert_eq!(kept.mrf(which), again.mrf(which), "{} {which:?}", r.what);
            }
            4
        })
        .sum();
    assert_eq!((jobs.len(), compared), (46, 184));
}

/// T774: the axis option `A` (geometric axes, `LNASA_SA` off: AVL's `DIR`
/// +1) only flips the sign of the roll and yaw rate and moment constraints.
/// Every reference case trimmed with geometric axes and those four targets
/// negated lands on the state of its standard trim, from the same start
/// (the state the previous case of the session left) and with the same
/// body setup.
#[test]
fn geometric_axes_flip_the_lateral_targets() {
    use rayon::prelude::*;
    let jobs: Vec<(&Replay, usize)> = all_sessions()
        .iter()
        .flat_map(|s| (0..s.cases.len()).map(move |k| (s, k)))
        .collect();
    let results: Vec<(f64, usize, String)> = jobs
        .par_iter()
        .map(|&(s, k)| {
            let r = &s.cases[k];
            let run =
                case_constraints(&s.case.run, &s.case.avl.header, s.mesh.n_controls, r.ir).unwrap();
            let mut start = Session::new().start(&run, s.mesh.n_controls);
            if k > 0 {
                let left = &s.cases[k - 1].trimmed.point;
                (start.alpha, start.beta, start.wrot) = (left.alpha, left.beta, left.wrot);
                start.delcon.clone_from(&left.delcon);
            }
            let body_ref = session_body_reference(&s.case.run, &s.case.avl.header, r.ir).unwrap();
            let d = vec![0.0; s.mesh.n_designs];
            let trim = |conval: &[f64], axes| {
                exec(
                    &s.case.avl,
                    &s.mesh,
                    &run.icon,
                    conval,
                    &start,
                    &d,
                    TRIM_ITERATIONS,
                    axes,
                    body_ref,
                )
                .unwrap_or_else(|e| panic!("{}: {e}", r.what))
            };
            let standard = trim(&run.conval, AxisOptions::default());
            let mut flipped = run.conval.clone();
            for ic in [3, 5, 8, 10] {
                flipped[ic - 1] = -flipped[ic - 1];
            }
            let geometric = AxisOptions {
                standard_axes: false,
                ..AxisOptions::default()
            };
            let other = trim(&flipped, geometric);
            let state = |p: &OperatingPoint| {
                let mut v = vec![p.alpha, p.beta, p.wrot.x, p.wrot.y, p.wrot.z];
                v.extend(&p.delcon);
                v
            };
            let (a, b) = (state(&standard.point), state(&other.point));
            let peak = a.iter().fold(1e-3f64, |m, x| m.max(x.abs()));
            let err = a
                .iter()
                .zip(&b)
                .fold(0.0f64, |m, (x, y)| m.max((x - y).abs()))
                / peak;
            let lateral = run
                .icon
                .iter()
                .filter(|&&c| [3, 5, 8, 10].contains(&c))
                .count();
            (err, lateral, r.what.clone())
        })
        .collect();
    let worst = results.iter().fold((0.0f64, String::new()), |w, r| {
        if r.0 > w.0 { (r.0, r.2.clone()) } else { w }
    });
    let with_lateral = results.iter().filter(|r| r.1 > 0).count();
    let bitwise = results.iter().filter(|r| r.0 == 0.0).count();
    eprintln!(
        "{} cases, {with_lateral} with lateral constraints, {bitwise} identical, worst {worst:?}",
        results.len()
    );
    for r in &results {
        assert!(r.0 <= 1e-12, "{}: {:e}", r.2, r.0);
    }
    assert_eq!((results.len(), with_lateral), (89, 89));
    // Negating a residual's row is exact, so most trims take the very same
    // steps; the other six (bd cases 2 to 7, a nonzero yaw rate set
    // directly, which EXEC does not turn by DIR) start elsewhere and meet
    // within 8.2e-13.
    if GLIBC_MATH {
        assert_eq!(bitwise, 83);
    }
}
