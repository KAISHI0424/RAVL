//! T334: EXEC's Newton system (residuals and Jacobian). Two checks:
//! - against AVL itself: a copy of AVL whose EXEC prints its system at
//!   every iteration (`tools/probes/exec/`, output in
//!   `tests/data/probes/exec/<case>-1.txt`) for run case 1 of six samples,
//!   each iteration rebuilt by VOLAR at the state AVL printed;
//!   With design changes set (T765): `testdes-1-g.txt`.
//! - against central finite differences of the residuals on plane, for
//!   every constraint AVL offers (AVL's own CY row misses a `CDREF` term,
//!   which the check pins).

mod common;

use common::load_case;
use volar_aero::{
    AxisOptions, OperatingPoint, constraint_residuals, newton_system, references, solve,
};
use volar_geom::Vec3;
use volar_io::case::{Case, RunFile};
use volar_io::run::tables::Parameter;
use volar_testdata::workspace_root;

/// One iteration AVL printed: the state, then each row's residual and
/// Jacobian row.
struct Iteration {
    iter: usize,
    state: [f64; 5],
    delcon: Vec<f64>,
    rows: Vec<(f64, Vec<f64>)>,
}

fn nums(s: &str) -> Vec<f64> {
    s.split_whitespace().map(|t| t.parse().unwrap()).collect()
}

fn probe(name: &str) -> Vec<Iteration> {
    probe_file(&format!("{name}-1"))
}

/// A probe file of `tests/data/probes/exec/` by its stem.
fn probe_file(stem: &str) -> Vec<Iteration> {
    let name = stem;
    let path = workspace_root().join(format!("tests/data/probes/exec/{stem}.txt"));
    let text = std::fs::read_to_string(path).unwrap();
    let mut out: Vec<Iteration> = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(" XSTATE") {
            let v = nums(rest);
            assert_eq!(v.len(), 6, "{name}: {line}");
            out.push(Iteration {
                iter: v[0] as usize,
                state: [v[1], v[2], v[3], v[4], v[5]],
                delcon: Vec::new(),
                rows: Vec::new(),
            });
        } else if let Some(rest) = line.strip_prefix(" XDELCON") {
            out.last_mut().unwrap().delcon = nums(rest);
        } else if let Some(rest) = line.strip_prefix(" XROW") {
            let v = nums(rest);
            let it = out.last_mut().unwrap();
            assert_eq!(v[0] as usize, it.rows.len() + 1, "{name}: {line}");
            it.rows.push((v[1], v[2..].to_vec()));
        } else {
            panic!("{name}: unexpected line {line}");
        }
    }
    out
}

/// Run case 1's tables and flight condition; without a run file,
/// RUNINI's one case (each variable on its own constraint, values zero,
/// the `.avl` file's Mach number, reference point and `CDp`).
fn case_one(case: &Case, n_controls: usize) -> (Vec<usize>, Vec<f64>, f64, [f64; 3], f64) {
    match &case.run {
        RunFile::Read { tables: t, .. } => {
            let par = |k: Parameter| t.parval[0][k as usize];
            (
                t.icon[0].clone(),
                t.conval[0].clone(),
                par(Parameter::Mach),
                [
                    par(Parameter::XCg),
                    par(Parameter::YCg),
                    par(Parameter::ZCg),
                ],
                par(Parameter::Cd0),
            )
        }
        _ => {
            let h = &case.avl.header;
            (
                (1..=5).chain(11..=10 + n_controls).collect(),
                vec![0.0; 10 + n_controls],
                h.mach,
                h.xyz_ref,
                h.cdp_used(),
            )
        }
    }
}

/// Rebuilds every iteration of the probe files `<name>-1<suffix>.txt` with
/// the axis options the session used; returns (iterations, rows, rows
/// driven by something other than their own value).
fn rebuild_probe(names: &[&str], suffix: &str, axes: AxisOptions) -> (usize, usize, usize) {
    rebuild_probe_with(names, suffix, axes, None, &[])
}

/// [`rebuild_probe`] with design changes (`None`: all zero) and changes to
/// run case 1's constraints (1-based variable, 1-based constraint, value).
fn rebuild_probe_with(
    names: &[&str],
    suffix: &str,
    axes: AxisOptions,
    deldes: Option<&[f64]>,
    change: &[(usize, usize, f64)],
) -> (usize, usize, usize) {
    let mut worst = (0.0f64, String::new());
    let (mut iterations, mut rows, mut trimmed_rows) = (0, 0, 0);
    for &name in names {
        let (case, mesh) = load_case(name);
        let (mut icon, mut conval, mach, xyz_ref, cdref) = case_one(&case, mesh.n_controls);
        for &(v, c, x) in change {
            icon[v - 1] = c;
            conval[c - 1] = x;
        }
        let designs = deldes.map_or_else(|| vec![0.0; mesh.n_designs], <[f64]>::to_vec);
        assert_eq!(designs.len(), mesh.n_designs, "{name}");
        let refs = references(&case.avl.header);
        let printed = probe_file(&format!("{name}-1{suffix}"));
        // VOLAR's own Newton loop from AVL's start-up state builds its
        // systems at the same states, in as many iterations.
        let start = OperatingPoint {
            alpha: 0.0,
            beta: 0.0,
            wrot: Vec3::new(0.0, 0.0, 0.0),
            delcon: vec![0.0; mesh.n_controls],
            mach,
            xyz_ref,
            cdref,
        };
        let trimmed = volar_aero::exec(
            &case.avl, &mesh, &icon, &conval, &start, &designs, 20, axes, xyz_ref,
        )
        .unwrap_or_else(|e| panic!("{name}{suffix}: {e}"));
        assert_eq!(trimmed.steps.len(), printed.len(), "{name}{suffix}");
        for (step, it) in trimmed.steps.iter().zip(&printed) {
            let ours = [step.alpha, step.beta, step.wrot.x, step.wrot.y, step.wrot.z];
            let want = it.state.iter().chain(&it.delcon);
            let peak = want.clone().fold(1e-3f64, |a, x| a.max(x.abs()));
            for (o, t) in ours.iter().chain(&step.delcon).zip(want) {
                assert!(
                    (o - t).abs() < 1e-12 * peak,
                    "{name}{suffix} iteration {}: {o:e} vs {t:e}",
                    it.iter
                );
            }
        }
        for it in printed {
            let p = OperatingPoint {
                alpha: it.state[0],
                beta: it.state[1],
                wrot: Vec3::new(it.state[2], it.state[3], it.state[4]),
                delcon: it.delcon.clone(),
                mach,
                xyz_ref,
                cdref,
            };
            let sol = solve(&case.avl, &mesh, &p, &designs).unwrap();
            let (vres, vsys) = newton_system(&icon, &conval, &p, &sol.totals, &refs, axes).unwrap();
            assert_eq!(vres.len(), it.rows.len());
            assert_eq!(it.delcon.len(), mesh.n_controls, "{name}");
            iterations += 1;
            rows += vres.len();
            trimmed_rows += icon
                .iter()
                .enumerate()
                .filter(|&(iv, &ic)| ic != if iv < 5 { iv + 1 } else { iv + 6 })
                .count();
            for (k, (want_r, want_row)) in it.rows.iter().enumerate() {
                let peak = want_row.iter().fold(want_r.abs(), |a, x| a.max(x.abs()));
                let err = want_row
                    .iter()
                    .zip(&vsys[k])
                    .fold((vres[k] - want_r).abs(), |a, (w, g)| a.max((w - g).abs()));
                let rel = err / peak.max(1e-300);
                assert!(
                    rel < TOL,
                    "{name} iter {} row {}: {err:e} of {peak:e}",
                    it.iter,
                    k + 1
                );
                if rel > worst.0 {
                    worst = (rel, format!("{name} iter {} row {}", it.iter, k + 1));
                }
            }
        }
    }
    eprintln!(
        "worst {:e} of the row's peak at {}{suffix}",
        worst.0, worst.1
    );
    (iterations, rows, trimmed_rows)
}

#[test]
fn every_iteration_avl_printed() {
    let names = ["vanilla", "plane", "bd", "b737", "testdes", "supra"];
    // (iterations, rows, rows driven by something other than their own
    // value) over the six sessions.
    assert_eq!(rebuild_probe(&names, "", AxisOptions::default()), COUNTS);
}

/// T754: OPER's option R (rates in body axes, `LSA_RATES` off): the rate
/// and moment rows are not turned by alpha.
#[test]
fn body_axis_rates_as_avl_builds_them() {
    let axes = AxisOptions {
        stability_axis_rates: false,
        ..AxisOptions::default()
    };
    assert_eq!(rebuild_probe(&["plane", "bd"], "-r", axes), (6, 45, 24));
}

/// T765: design changes set (OPER's DE: 0.5, -0.25, 0.75, -1, 0.125 on
/// testdes's five twist variables) and alpha driven by a CL of 0.6, so the
/// changes move the trim: AVL's probe (`--deldes`, `--set "a c 0.6"`)
/// against VOLAR's Newton loop and systems with the same `DELDES`.
#[test]
fn design_changes_as_avl_builds_them() {
    let deldes = [0.5, -0.25, 0.75, -1.0, 0.125];
    let cl = [(1, 6, 0.6)];
    let axes = AxisOptions::default();
    let counts = rebuild_probe_with(&["testdes"], "-g", axes, Some(&deldes), &cl);
    assert_eq!(counts, (3, 15, 3));
    // The design changes matter: without them the probe's states are not
    // reached.
    let without = std::panic::catch_unwind(|| {
        rebuild_probe_with(&["testdes"], "-g", axes, None, &cl);
    });
    assert!(without.is_err(), "the design changes had no effect");
}

/// Each Newton row is compared to this fraction of its largest entry
/// (residual included).
const TOL: f64 = 1e-12;
const COUNTS: (usize, usize, usize) = (17, 143, 55);

/// The Jacobian of `name`'s run case 1 at state `x0` (alpha, beta, the
/// body rates, the deflections) against central differences of the
/// residuals, for every constraint AVL offers: the five direct ones with
/// the controls' own, then CL, CY and the three moments (two run cases'
/// worth of rows). Returns the worst error as a fraction of the row's
/// largest entry (at least 1e-3).
fn finite_differences(name: &str, x0: &[f64]) -> f64 {
    let (case, mesh) = load_case(name);
    let n = mesh.n_controls;
    assert_eq!(x0.len(), 5 + n, "{name}");
    let (_, conval, mach, xyz_ref, cdref) = case_one(&case, n);
    let refs = references(&case.avl.header);
    let axes = AxisOptions::default();
    let designs = vec![0.0; mesh.n_designs];
    let at = |x: &[f64]| OperatingPoint {
        alpha: x[0],
        beta: x[1],
        wrot: Vec3::new(x[2], x[3], x[4]),
        delcon: x[5..].to_vec(),
        mach,
        xyz_ref,
        cdref,
    };
    let controls: Vec<usize> = (11..=10 + n).collect();
    let direct: Vec<usize> = (1..=5).chain(controls.iter().copied()).collect();
    let forces: Vec<usize> = (6..=10).chain(controls.iter().copied()).collect();
    let p0 = at(x0);
    let sol = solve(&case.avl, &mesh, &p0, &designs).unwrap();
    let mut worst = 0.0f64;
    for icon in [&direct, &forces] {
        let (_, vsys) = newton_system(icon, &conval, &p0, &sol.totals, &refs, axes).unwrap();
        for j in 0..x0.len() {
            // Steps: 1e-5 rad, 1e-5 per unit length, 1e-3 degree.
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
                let mut got = vsys[k][j];
                if ic == 7 && j == 1 {
                    // AVL's CY row misses d(CDREF*VINF(2)*VMAG)/d(beta).
                    let missing = cdref * volar_aero::vinfab(p0.alpha, p0.beta).v_beta.y;
                    assert!(
                        missing.abs() / peak > 10.0 * FD_TOL,
                        "{name}: the CY row's missing CDREF term is visible"
                    );
                    got += missing;
                }
                if ic == 6 && j == 0 && !sol.bodies.is_empty() {
                    // AVL's CLTOT_A has no body term (the bodies' lift turns
                    // with alpha too): it misses minus the bodies' drag.
                    let missing = -sol.bodies.iter().map(|b| b.cd).sum::<f64>();
                    assert!(
                        missing.abs() / peak > 10.0 * FD_TOL,
                        "{name}: the CL row's missing body term is visible"
                    );
                    got += missing;
                }
                let err = (fd - got).abs() / peak;
                assert!(
                    err < FD_TOL,
                    "{name}: constraint {ic}, column {}: fd {fd:e} vs {got:e}",
                    j + 1
                );
                worst = worst.max(err);
            }
        }
    }
    worst
}

/// Central differences with these steps are good to about 3e-11 here.
const FD_TOL: f64 = 1e-8;

/// Plane at AVL's converged trim of run case 1 (the last state the probe
/// printed): a symmetric state, `CDREF` 0.00835.
#[test]
fn jacobian_equals_finite_differences_on_plane() {
    let last = probe("plane").pop().unwrap();
    let x0: Vec<f64> = last.state.iter().chain(&last.delcon).copied().collect();
    let worst = finite_differences("plane", &x0);
    eprintln!("plane: worst {worst:e} of the row's peak");
}

/// bd (bodies) in a sideslipped, rolling, pitching and yawing state with
/// a deflection, so no column is zero by symmetry.
#[test]
fn jacobian_equals_finite_differences_off_symmetry() {
    let dtr = std::f64::consts::PI / 180.0;
    let mut x0 = vec![4.0 * dtr, 4.0 * dtr, 0.012, -0.004, 0.007];
    let (_, mesh) = load_case("bd");
    x0.extend((0..mesh.n_controls).map(|k| 2.0 + k as f64));
    let worst = finite_differences("bd", &x0);
    eprintln!("bd: worst {worst:e} of the row's peak");
}

/// T755: OPER's option A (geometric axes, `LNASA_SA` off, `DIR` = +1):
/// the rate and moment rows change sign.
#[test]
fn geometric_axes_as_avl_builds_them() {
    let axes = AxisOptions {
        standard_axes: false,
        ..AxisOptions::default()
    };
    assert_eq!(rebuild_probe(&["plane", "b737"], "-a", axes), (6, 54, 18));
}
