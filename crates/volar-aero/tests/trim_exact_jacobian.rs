//! T812 (Kaishi, T763): VOLAR's exact-Jacobian trim option. AVL's Newton
//! system misses two terms (the CY row's `CDREF*VINF_B(2)` and the
//! bodies' `-CD` in the CL row, T334); `newton_system_with(.., Some(cd))`
//! adds them and `TrimOptions::exact_jacobian` trims with it.
//!
//! - With the option the Newton system equals central differences of the
//!   residuals for every constraint AVL offers, with no missing-term
//!   exception, on plane (at its trim) and bd (bodies, off symmetry).
//! - Every trimmed reference case (46), trimmed from a fresh start, reaches
//!   AVL's trimmed state to 1e-10 with the option, in no more iterations.
//! - Without the option, `exec_with_options` is `exec_with_setup` bit for
//!   bit (the other trim tests pin that path against AVL).

mod common;

use common::{DTR, load_case};
use volar_aero::{
    AxisOptions, OperatingPoint, Prepared, Session, TRIM_ITERATIONS, TrimOptions, case_constraints,
    constraint_residuals, exec_with_options, exec_with_setup, newton_system_with, operating_point,
    references, solve,
};
use volar_geom::Vec3;
use volar_testdata::sample_cases;

/// Central differences with these steps; the error is a fraction of the
/// row's largest entry (at least 1e-3). Every entry is held to the bound
/// of AVL's own finite-difference check (T334); the worst entry of each
/// sample to 3e-11 with glibc's libm, where the differences were measured
/// (2.6e-11 on plane, 5.4e-12 on bd). AVL's Jacobian misses each term by
/// more than 1e-7 of its row, so both bounds see the terms.
const FD_TOL: f64 = 1e-8;
const FD_WORST_GLIBC: f64 = 3e-11;

fn finite_differences(name: &str, x0: &[f64]) -> f64 {
    let (case, mesh) = load_case(name);
    let n = mesh.n_controls;
    assert_eq!(x0.len(), 5 + n, "{name}");
    let run = case_constraints(&case.run, &case.avl.header, n, 0).unwrap();
    let refs = references(&case.avl.header);
    let axes = AxisOptions::default();
    let designs = vec![0.0; mesh.n_designs];
    let at = |x: &[f64]| OperatingPoint {
        alpha: x[0],
        beta: x[1],
        wrot: Vec3::new(x[2], x[3], x[4]),
        delcon: x[5..].to_vec(),
        mach: run.mach,
        xyz_ref: run.xyz_ref,
        cdref: run.cdref,
    };
    assert!(run.cdref != 0.0, "{name}: a CDREF to test the CY term with");
    let controls: Vec<usize> = (11..=10 + n).collect();
    let direct: Vec<usize> = (1..=5).chain(controls.iter().copied()).collect();
    let forces: Vec<usize> = (6..=10).chain(controls.iter().copied()).collect();
    let conval = vec![0.1; 10 + n];
    let p0 = at(x0);
    let sol = solve(&case.avl, &mesh, &p0, &designs).unwrap();
    let cd = sol.bodies.iter().map(|b| b.cd).sum::<f64>();
    let mut worst = 0.0f64;
    for icon in [&direct, &forces] {
        let (_, vsys) =
            newton_system_with(icon, &conval, &p0, &sol.totals, &refs, axes, Some(cd)).unwrap();
        for j in 0..x0.len() {
            let h = if j < 5 { 1e-5 } else { 1e-3 };
            let res = |s: f64| {
                let mut x = x0.to_vec();
                x[j] += s * h;
                let p = at(&x);
                let sol = solve(&case.avl, &mesh, &p, &designs).unwrap();
                constraint_residuals(icon, &conval, &p, &sol.totals.loads, &refs, axes).unwrap()
            };
            let (up, down) = (res(1.0), res(-1.0));
            for (k, &ic) in icon.iter().enumerate() {
                let fd = (up[k] - down[k]) / (2.0 * h);
                let peak = vsys[k].iter().fold(1e-3f64, |a, x| a.max(x.abs()));
                let err = (fd - vsys[k][j]).abs() / peak;
                assert!(
                    err < FD_TOL,
                    "{name}: constraint {ic}, column {}: fd {fd:e} vs {:e}",
                    j + 1,
                    vsys[k][j]
                );
                worst = worst.max(err);
            }
        }
    }
    worst
}

#[test]
fn the_exact_system_equals_finite_differences_on_plane() {
    // Plane's run case 1 at its trimmed state.
    let (case, mesh) = load_case("plane");
    let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let t = volar_aero::exec(
        &case.avl,
        &mesh,
        &run.icon,
        &run.conval,
        &Session::new().start(&run, mesh.n_controls),
        &vec![0.0; mesh.n_designs],
        TRIM_ITERATIONS,
        AxisOptions::default(),
        run.xyz_ref,
    )
    .unwrap();
    let p = &t.point;
    let x0: Vec<f64> = [p.alpha, p.beta, p.wrot.x, p.wrot.y, p.wrot.z]
        .into_iter()
        .chain(p.delcon.iter().copied())
        .collect();
    let worst = finite_differences("plane", &x0);
    eprintln!("plane: worst {worst:e} of the row's peak");
    if volar_testdata::GLIBC_MATH {
        assert!(worst < FD_WORST_GLIBC, "plane: {worst:e}");
    }
}

#[test]
fn the_exact_system_equals_finite_differences_with_bodies() {
    let mut x0 = vec![4.0 * DTR, 4.0 * DTR, 0.012, -0.004, 0.007];
    let (_, mesh) = load_case("bd");
    assert!(!mesh.bodies.is_empty());
    x0.extend((0..mesh.n_controls).map(|k| 2.0 + k as f64));
    let worst = finite_differences("bd", &x0);
    eprintln!("bd: worst {worst:e} of the row's peak");
    if volar_testdata::GLIBC_MATH {
        assert!(worst < FD_WORST_GLIBC, "bd: {worst:e}");
    }
}

fn apart(a: &OperatingPoint, b: &OperatingPoint, bref: f64, cref: f64) -> f64 {
    let mut d = [
        (a.alpha - b.alpha).abs() / DTR,
        (a.beta - b.beta).abs() / DTR,
        (a.wrot.x - b.wrot.x).abs() * bref / 2.0,
        (a.wrot.y - b.wrot.y).abs() * cref / 2.0,
        (a.wrot.z - b.wrot.z).abs() * bref / 2.0,
    ]
    .into_iter()
    .fold(0.0f64, f64::max);
    for (x, y) in a.delcon.iter().zip(&b.delcon) {
        d = d.max((x - y).abs());
    }
    if d.is_nan() { f64::INFINITY } else { d }
}

#[test]
fn exact_trims_reach_avls_states_in_no_more_iterations() {
    use rayon::prelude::*;
    let rows: Vec<(usize, usize, usize, usize, f64)> = sample_cases()
        .par_iter()
        .map(|name| {
            let (case, mesh) = load_case(name);
            let h = &case.avl.header;
            let (bref, cref) = (h.bref_used(), h.cref_used());
            let d = vec![0.0; mesh.n_designs];
            let axes = AxisOptions::default();
            let (mut trimmed, mut steps_avl, mut steps_exact, mut fewer, mut worst) =
                (0, 0, 0, 0, 0.0f64);
            for ir in 0.. {
                let Ok(run) = case_constraints(&case.run, h, mesh.n_controls, ir) else {
                    break;
                };
                if operating_point(&case.run, h, mesh.n_controls, ir, axes).is_ok() {
                    continue; // untrimmed
                }
                let start = Session::new().start(&run, mesh.n_controls);
                let prep =
                    Prepared::new(&case.avl, &mesh, run.mach, run.xyz_ref, run.xyz_ref).unwrap();
                let go = |opts: Option<TrimOptions>| match opts {
                    None => exec_with_setup(
                        &prep,
                        &case.avl,
                        &mesh,
                        &run.icon,
                        &run.conval,
                        &start,
                        &d,
                        TRIM_ITERATIONS,
                        axes,
                    ),
                    Some(o) => exec_with_options(
                        &prep,
                        &case.avl,
                        &mesh,
                        &run.icon,
                        &run.conval,
                        &start,
                        &d,
                        TRIM_ITERATIONS,
                        axes,
                        o,
                    ),
                };
                let what = format!("{name} case {}", ir + 1);
                let avl = go(None).unwrap_or_else(|e| panic!("{what}: {e:?}"));
                let same = go(Some(TrimOptions::default())).unwrap();
                assert!(
                    same == avl,
                    "{what}: default options differ from exec_with_setup"
                );
                let exact = go(Some(TrimOptions {
                    exact_jacobian: true,
                    ..TrimOptions::default()
                }))
                .unwrap_or_else(|e| panic!("{what}: exact: {e:?}"));
                let a = apart(&avl.point, &exact.point, bref, cref);
                assert!(a <= 1e-10, "{what}: states {a:e} apart");
                assert!(
                    exact.steps.len() <= avl.steps.len(),
                    "{what}: {} iterations, AVL's {}",
                    exact.steps.len(),
                    avl.steps.len()
                );
                worst = worst.max(a);
                trimmed += 1;
                steps_avl += avl.steps.len();
                steps_exact += exact.steps.len();
                fewer += usize::from(exact.steps.len() < avl.steps.len());
            }
            (trimmed, steps_avl, steps_exact, fewer, worst)
        })
        .collect();
    let sum =
        |f: fn(&(usize, usize, usize, usize, f64)) -> usize| rows.iter().map(f).sum::<usize>();
    let (trimmed, avl, exact, fewer) = (sum(|r| r.0), sum(|r| r.1), sum(|r| r.2), sum(|r| r.3));
    let worst = rows.iter().map(|r| r.4).fold(0.0f64, f64::max);
    eprintln!(
        "{trimmed} trimmed cases: {avl} iterations with AVL's Jacobian, {exact} exact ({fewer} cases fewer), worst {worst:e}"
    );
    assert_eq!(
        (trimmed, avl, exact, fewer),
        (46, 155, 155, 0),
        "pin the counts"
    );
}
