//! T707: the trim residuals at AVL's converged states. Every reference FT
//! output was written after AVL's Newton loop (`EXEC`) stopped. Solving at
//! the state the output prints (the session's body setup, T098) and
//! evaluating `EXEC`'s residual for every variable of the run case must
//! find each constraint met: the CL, zero moments and banked-turn rates of
//! the 46 trimmed cases as well as the directly set values.

mod common;

use common::{load_case, printed_point, solved};
use volar_aero::{AxisOptions, DirectError, constraint_residuals, operating_point, references};
use volar_io::case::RunFile;
use volar_testdata::{reference_case, sample_cases};

/// AVL's convergence limit on the Newton step (`EPS` in EXEC).
const EPS: f64 = 0.00002;

/// The strict limit: every residual is round-off (CL and moments are
/// about 1, rates per unit length about 1e-1).
const LIMIT: f64 = 1e-12;

/// One output's residuals: (what, trimmed, residuals with each variable's
/// constraint index), and the residuals of the same state when one driven
/// variable of a trimmed case is pointed at another force or moment
/// constraint: (variable, constraint, residual).
struct Found {
    what: String,
    trimmed: bool,
    res: Vec<(usize, f64)>,
    redirected: Vec<(usize, usize, f64)>,
}

/// The run case's `ICON` and `CONVAL`; without a run file, RUNINI's one
/// case (every variable on its own constraint, all values zero).
fn tables(case: &volar_io::case::Case, ir: usize, n_controls: usize) -> (Vec<usize>, Vec<f64>) {
    match &case.run {
        RunFile::Read { tables: t, .. } => (t.icon[ir].clone(), t.conval[ir].clone()),
        _ => {
            assert_eq!(ir, 0);
            (
                (1..=5).chain(11..=10 + n_controls).collect(),
                vec![0.0; 10 + n_controls],
            )
        }
    }
}

fn check(name: &str, ir: usize) -> Found {
    let what = format!("{name} ft-{}", ir + 1);
    let (case, mesh) = load_case(name);
    let ft = &reference_case(name).unwrap().forces[ir];
    let p = printed_point(&case, ft, ir, &what);
    let sol = solved(&case, &mesh, &p, ir, true).unwrap();
    let (icon, conval) = tables(&case, ir, p.delcon.len());
    let axes = AxisOptions::default();
    let refs = references(&case.avl.header);
    let res = constraint_residuals(&icon, &conval, &p, &sol.totals.loads, &refs, axes).unwrap();
    let trimmed = matches!(
        operating_point(&case.run, &case.avl.header, p.delcon.len(), ir, axes),
        Err(DirectError::Trimmed { .. })
    );
    // A run case read with a wrong constraint: each variable a trimmed
    // case drives by a force or moment, pointed at each other one.
    let mut redirected = Vec::new();
    if trimmed {
        for (iv, &ic) in icon.iter().enumerate() {
            if !(6..=10).contains(&ic) {
                continue;
            }
            for other in (6..=10).filter(|&o| o != ic) {
                let mut wrong = icon.clone();
                wrong[iv] = other;
                let r = constraint_residuals(&wrong, &conval, &p, &sol.totals.loads, &refs, axes)
                    .unwrap();
                redirected.push((iv, other, r[iv]));
            }
        }
    }
    Found {
        what,
        trimmed,
        res: icon.into_iter().zip(res).collect(),
        redirected,
    }
}

fn every_output() -> Vec<(String, usize)> {
    let mut jobs = Vec::new();
    for name in sample_cases() {
        let n = reference_case(&name).unwrap().forces.len();
        jobs.extend((0..n).map(|ir| (name.clone(), ir)));
    }
    jobs
}

fn found() -> &'static [Found] {
    use rayon::prelude::*;
    static FOUND: std::sync::OnceLock<Vec<Found>> = std::sync::OnceLock::new();
    FOUND.get_or_init(|| {
        every_output()
            .par_iter()
            .map(|(n, ir)| check(n, *ir))
            .collect()
    })
}

/// The variable's own constraint (from 1): the fixed variables' first
/// five, then the controls' after the ten fixed ones.
fn own(iv: usize) -> usize {
    if iv < 5 { iv + 1 } else { iv + 6 }
}

#[test]
fn every_constraint_is_met_at_avls_converged_state() {
    let found = found();
    // The worst residual per constraint (the ten fixed ones, then the
    // controls together).
    let mut worst = [0.0f64; 11];
    for f in found {
        for &(ic, r) in &f.res {
            let k = ic.min(11) - 1;
            worst[k] = worst[k].max(r.abs());
            assert!(r.abs() < EPS, "{}: constraint {ic} residual {r:e}", f.what);
            assert!(
                r.abs() < LIMIT,
                "{}: constraint {ic} residual {r:e}",
                f.what
            );
        }
    }
    eprintln!("worst residual per constraint: {worst:?}");
    // What the trimmed cases drive: (variable, constraint) from 1, the
    // controls counted together as variable 6 and constraint 11.
    let mut pairs = std::collections::BTreeMap::new();
    for f in found.iter().filter(|f| f.trimmed) {
        for (iv, &(ic, _)) in f.res.iter().enumerate() {
            if ic != own(iv) {
                *pairs.entry((iv.min(5) + 1, ic.min(11))).or_insert(0) += 1;
            }
        }
    }
    let trimmed = found.iter().filter(|f| f.trimmed).count();
    assert_eq!((found.len(), trimmed), (89, 46));
    // alpha by CL; beta by the rolling moment; controls by the rolling,
    // pitching and yawing moments.
    assert_eq!(
        pairs.into_iter().collect::<Vec<_>>(),
        [
            ((1, 6), 45),
            ((2, 8), 21),
            ((6, 8), 22),
            ((6, 9), 44),
            ((6, 10), 43)
        ]
    );
    // Directly set values come back exactly (alpha, beta, the controls),
    // the rates through 2/Bref and the axes to round-off.
    assert_eq!((worst[0], worst[1], worst[10]), (0.0, 0.0, 0.0));
    // The worst is a CL; with glibc's math it is pinned to its decade.
    let overall = worst.iter().fold(0.0f64, |a, &w| a.max(w));
    assert_eq!(overall, worst[5], "the worst residual is a CL");
    if volar_testdata::GLIBC_MATH {
        assert!(
            (1e-14..1e-13).contains(&overall),
            "worst residual {overall:e}"
        );
    }
}

/// A wrong constraint fails: every driven variable of a trimmed case,
/// pointed at another force or moment, is far off, except at a lateral
/// target (CY, rolling or yawing moment) that is zero at a symmetric
/// state anyway. A shifted target fails too.
#[test]
fn a_wrong_constraint_is_not_met() {
    let found = found();
    // (redirections, met because another variable already drives that
    // constraint: a shared constraint, which XX refuses (T333), met at a
    // lateral target that is zero anyway).
    let (mut tried, mut shared, mut lateral) = (0, 0, 0);
    for f in found {
        let driven: Vec<usize> = f.res.iter().map(|r| r.0).collect();
        for &(iv, other, r) in &f.redirected {
            tried += 1;
            if r.abs() >= LIMIT {
                continue;
            }
            if driven.contains(&other) {
                shared += 1;
            } else {
                // Only the side force and the lateral moments are zero at
                // a symmetric state.
                assert!(
                    [7, 8, 10].contains(&other),
                    "{}: variable {} met constraint {other} too (residual {r:e})",
                    f.what,
                    iv + 1
                );
                lateral += 1;
            }
        }
    }
    eprintln!("{tried} redirected, {shared} met as shared, {lateral} met at a zero lateral target");
    assert_eq!((tried, shared, lateral), (700, 512, 143));
}

#[test]
fn a_shifted_target_is_not_met() {
    let (case, mesh) = load_case("plane");
    let ft = &reference_case("plane").unwrap().forces[0];
    let p = printed_point(&case, ft, 0, "plane ft-1");
    let sol = solved(&case, &mesh, &p, 0, true).unwrap();
    let (icon, conval) = tables(&case, 0, p.delcon.len());
    let refs = references(&case.avl.header);
    let axes = AxisOptions::default();
    let at = |conval: &[f64]| {
        constraint_residuals(&icon, conval, &p, &sol.totals.loads, &refs, axes).unwrap()
    };
    let base = at(&conval);
    assert!(base.iter().all(|r| r.abs() < LIMIT), "{base:?}");
    for (iv, &ic) in icon.iter().enumerate() {
        let mut shifted = conval.clone();
        shifted[ic - 1] += 1e-6;
        let r = at(&shifted);
        assert!(
            r[iv].abs() > 100.0 * LIMIT,
            "variable {}: {:e}",
            iv + 1,
            r[iv]
        );
    }
    // ICON 0 and past the controls are refused.
    let mut bad = icon.clone();
    bad[1] = 0;
    assert_eq!(
        constraint_residuals(&bad, &conval, &p, &sol.totals.loads, &refs, axes),
        Err(DirectError::Unset { variable: 1 })
    );
    bad[1] = 11 + p.delcon.len();
    assert_eq!(
        constraint_residuals(&bad, &conval, &p, &sol.totals.loads, &refs, axes),
        Err(DirectError::Unset { variable: 1 })
    );
    assert!(matches!(
        constraint_residuals(&icon[1..], &conval, &p, &sol.totals.loads, &refs, axes),
        Err(DirectError::Controls { .. })
    ));
}
