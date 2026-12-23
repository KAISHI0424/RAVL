//! T702: AVL's stability derivatives against true derivatives.
//!
//! Central differences of the harness's own totals (CL, CY, CD and the
//! stability-axis moments, as the FT output prints them) in alpha, beta,
//! the three stability-axis rates and each deflection are compared with
//! what AVL wrote in its ST output, at the state AVL printed. They agree
//! but for three things AVL's DERMATS does, each of which is shown to be
//! exactly that:
//!
//! 1. the bodies' lift and drag do not turn into each other with alpha:
//!    AVL's `CLa` is larger by the bodies' drag and its `CDa` smaller by
//!    the bodies' lift;
//! 2. the side force of the baseline drag `CDREF`, `-CDREF sin(beta)`, is
//!    not in `CYb`: AVL's is larger by `CDREF cos(beta)`;
//! 3. `WROT_A`, the change of the body-axis rotation with alpha at fixed
//!    stability-axis rates, misses the axis sign `DIR`, so in AVL's
//!    standard axes every alpha derivative has the rate terms with the
//!    wrong sign. It shows at a roll or yaw rate: bd's run cases 2 to 7.

mod common;

use common::{load_case, printed_point};
use volar_aero::{
    AxisOptions, OperatingPoint, References, Solution, references, solve, stability_rates,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::case::Case;
use volar_testdata::{MrfFile, SOLVER_CASES, reference_case};

/// The limit for an entry without a deviation: this part of its row's
/// largest value, a row counting at least a thousandth of its block
/// (rows of rounding noise have no size of their own, as in T394).
const TOL: f64 = 1e-7;
/// The limit for a deviation against its closed form, absolute.
const TOL_DEVIATION: f64 = 1e-9;

const ROWS: [&str; 6] = ["CL", "CY", "CD", "Cl", "Cm", "Cn"];
const COLUMNS: [&str; 5] = ["a", "b", "p", "q", "r"];

fn run(case: &Case, mesh: &Mesh, p: &OperatingPoint) -> Solution {
    solve(&case.avl, mesh, p, &vec![0.0; mesh.n_designs]).unwrap()
}

/// CL, CY, CD and the stability-axis moments Cl', Cm, Cn' as printed.
fn outputs(p: &OperatingPoint, s: &Solution, dir: f64) -> [f64; 6] {
    let (ca, sa) = (p.alpha.cos(), p.alpha.sin());
    let l = &s.totals.loads;
    [
        l.cl,
        l.cy,
        l.cd,
        dir * (l.cm.x * ca + l.cm.z * sa),
        l.cm.y,
        dir * (l.cm.z * ca - l.cm.x * sa),
    ]
}

/// The body-axis rotation for stability-axis rates `r` at `alpha`
/// (DERMATS's `WROT(1) = RX*CA - RZ*SA`, `WROT(3) = RZ*CA + RX*SA`, with
/// `DIR`).
fn body_rates(r: [f64; 3], alpha: f64, dir: f64) -> Vec3 {
    let (ca, sa) = (alpha.cos(), alpha.sin());
    Vec3::new(
        dir * (r[0] * ca - r[2] * sa),
        r[1],
        dir * (r[2] * ca + r[0] * sa),
    )
}

fn sub(a: [f64; 6], b: [f64; 6], over: f64) -> [f64; 6] {
    std::array::from_fn(|k| (a[k] - b[k]) / over)
}

/// The true derivatives at `p`: `by_state[row][column]` and, for each
/// control, the six rows.
struct True {
    by_state: [[f64; 5]; 6],
    controls: Vec<[f64; 6]>,
}

fn true_derivatives(case: &Case, mesh: &Mesh, p: &OperatingPoint, dir: f64) -> True {
    let refs = references(&case.avl.header);
    let rs = stability_rates(p.wrot, p.alpha, dir);
    let fixed = [rs.rx, rs.ry, rs.rz];
    // The state with one value moved; the stability-axis rates stay, so
    // the body-axis rotation turns with alpha.
    let at = |d_alpha: f64, d_beta: f64, d_rate: [f64; 3], control: Option<(usize, f64)>| {
        let mut q = p.clone();
        q.alpha += d_alpha;
        q.beta += d_beta;
        let r: [f64; 3] = std::array::from_fn(|k| fixed[k] + d_rate[k]);
        q.wrot = body_rates(r, q.alpha, dir);
        if let Some((n, d)) = control {
            q.delcon[n] += d;
        }
        outputs(&q, &run(case, mesh, &q), dir)
    };
    // The totals are trigonometric in the angles: two step sizes and
    // Richardson's rule leave an error of the fourth order.
    let angle = |f: &dyn Fn(f64) -> [f64; 6]| {
        let h = 4e-3;
        let wide = sub(f(h), f(-h), 2.0 * h);
        let narrow = sub(f(h / 2.0), f(-h / 2.0), h);
        std::array::from_fn::<f64, 6, _>(|k| (4.0 * narrow[k] - wide[k]) / 3.0)
    };
    let by_alpha = angle(&|h| at(h, 0.0, [0.0; 3], None));
    let by_beta = angle(&|h| at(0.0, h, [0.0; 3], None));
    // They are quadratic in the rates and the deflections: one central
    // difference is exact but for rounding. Per `p'b/2V`, `qc/2V`,
    // `r'b/2V`.
    let length = [refs.bref, refs.cref, refs.bref];
    let by_rate: [[f64; 6]; 3] = std::array::from_fn(|k| {
        let step = 0.02 * 2.0 / length[k];
        let mut d = [0.0; 3];
        d[k] = step;
        let up = at(0.0, 0.0, d, None);
        d[k] = -step;
        sub(up, at(0.0, 0.0, d, None), 2.0 * 0.02)
    });
    let controls = (0..mesh.n_controls)
        .map(|n| {
            sub(
                at(0.0, 0.0, [0.0; 3], Some((n, 0.25))),
                at(0.0, 0.0, [0.0; 3], Some((n, -0.25))),
                0.5,
            )
        })
        .collect();
    True {
        by_state: std::array::from_fn(|row| {
            [
                by_alpha[row],
                by_beta[row],
                by_rate[0][row],
                by_rate[1][row],
                by_rate[2][row],
            ]
        }),
        controls,
    }
}

/// AVL's deviations from the true derivatives at `p`, in closed form:
/// `[row][column]` (only the alpha and beta columns have any).
struct Deviations {
    /// 1 and 2: the bodies and the baseline drag.
    fixed: [[f64; 5]; 6],
    /// 3: `WROT_A`'s sign, in the alpha column.
    rates: [f64; 6],
}

fn deviations(case: &Case, p: &OperatingPoint, s: &Solution, dir: f64) -> Deviations {
    let k = if case.avl.header.iysym == 1 { 2.0 } else { 1.0 };
    let cl_bodies = k * s.bodies.iter().map(|b| b.cl).sum::<f64>();
    let cd_bodies = k * s.bodies.iter().map(|b| b.cd).sum::<f64>();
    let mut fixed = [[0.0; 5]; 6];
    fixed[0][0] = cd_bodies;
    fixed[2][0] = -cl_bodies;
    fixed[1][1] = p.cdref * p.beta.cos();
    // AVL adds X_U(4..6) * WROT_A where the truth is DIR * WROT_A.
    let rs = stability_rates(p.wrot, p.alpha, dir);
    let wa = [rs.wrot_a.x, rs.wrot_a.y, rs.wrot_a.z];
    let (ca, sa) = (p.alpha.cos(), p.alpha.sin());
    let u = &s.totals.derivs.u;
    let rates = std::array::from_fn(|row| {
        (0..3)
            .map(|k| {
                let d = &u[3 + k];
                let x = match row {
                    0 => d.cl,
                    1 => d.cy,
                    2 => d.cd,
                    3 => dir * (d.cm.x * ca + d.cm.z * sa),
                    4 => d.cm.y,
                    _ => dir * (d.cm.z * ca - d.cm.x * sa),
                };
                (1.0 - dir) * x * wa[k]
            })
            .sum()
    });
    Deviations { fixed, rates }
}

/// Entries checked: 6 rows by 5 state columns for each of the 12 states,
/// plus 6 rows for each control of each state.
const ENTRIES: usize = 540;

fn peak<'a>(v: impl IntoIterator<Item = &'a f64>) -> f64 {
    v.into_iter().fold(0.0f64, |a, x| a.max(x.abs()))
}

/// What one ST output gave: the worst error of an entry (as a part of
/// its row), the worst error of a deviation, the largest deviation of
/// each kind (bodies' drag, bodies' lift, baseline drag, rate sign), and
/// the number of entries.
struct Checked {
    worst: f64,
    worst_deviation: f64,
    largest: [f64; 4],
    entries: usize,
}

/// Checks one ST output; `drop` leaves one deviation kind out of the
/// closed form (0 bodies' drag, 1 bodies' lift, 2 baseline drag, 3 rate
/// sign), so a test can show that each one is needed.
fn check(name: &str, ir: usize, drop: Option<usize>) -> Result<Checked, String> {
    let what = format!("{name} st-{}", ir + 1);
    let (case, mesh) = load_case(name);
    let st: &MrfFile = &reference_case(name).unwrap().stability[ir];
    let p = printed_point(&case, st, ir, &what);
    let dir = AxisOptions::default().dir();
    let refs: References = references(&case.avl.header);
    assert!(refs.bref > 0.0);
    let sol = run(&case, &mesh, &p);
    let truth = true_derivatives(&case, &mesh, &p, dir);
    let mut dev = deviations(&case, &p, &sol, dir);
    match drop {
        Some(0) => dev.fixed[0][0] = 0.0,
        Some(1) => dev.fixed[2][0] = 0.0,
        Some(2) => dev.fixed[1][1] = 0.0,
        Some(3) => dev.rates = [0.0; 6],
        _ => {}
    }
    let avl: [[f64; 5]; 6] = ROWS.map(|row| {
        COLUMNS.map(|c| {
            let key = format!("{row}{c}");
            st.scalar(&key)
                .unwrap_or_else(|| panic!("{what}: no {key}"))
        })
    });
    let mut out = Checked {
        worst: 0.0,
        worst_deviation: 0.0,
        largest: [0.0; 4],
        entries: 0,
    };
    // The alpha and beta block, then the rates.
    for (from, to) in [(0, 2), (2, 5)] {
        let block = peak(avl.iter().flat_map(|r| &r[from..to]));
        for row in 0..6 {
            let scale = peak(&avl[row][from..to]).max(1e-3 * block);
            for c in from..to {
                let rate_sign = if c == 0 { dev.rates[row] } else { 0.0 };
                let deviation = dev.fixed[row][c] + rate_sign;
                let seen = avl[row][c] - truth.by_state[row][c];
                let entry = format!("{what}: {}{}", ROWS[row], COLUMNS[c]);
                out.entries += 1;
                if deviation == 0.0 {
                    let err = seen.abs() / scale;
                    if err.is_nan() || err > TOL {
                        return Err(format!(
                            "{entry} {:e} vs {:e} (error {err:e})",
                            avl[row][c], truth.by_state[row][c]
                        ));
                    }
                    out.worst = out.worst.max(err);
                } else {
                    let err = (seen - deviation).abs();
                    if err.is_nan() || err > TOL_DEVIATION {
                        return Err(format!(
                            "{entry} is off the truth by {seen:e}, not {deviation:e}"
                        ));
                    }
                    out.worst_deviation = out.worst_deviation.max(err);
                }
            }
        }
    }
    out.largest = [
        dev.fixed[0][0].abs(),
        dev.fixed[2][0].abs(),
        dev.fixed[1][1].abs(),
        peak(&dev.rates),
    ];
    // The controls have no deviation.
    let n = mesh.n_controls;
    if n > 0 {
        let rows: Vec<Vec<f64>> = ROWS
            .iter()
            .map(|row| {
                let key = format!("{row}d*");
                match st.vector(&key) {
                    Some(v) => v.to_vec(),
                    None => vec![st.scalar(&key).unwrap_or_else(|| panic!("{what}: {key}"))],
                }
            })
            .collect();
        let block = peak(rows.iter().flatten());
        for (row, values) in rows.iter().enumerate() {
            assert_eq!(values.len(), n, "{what}");
            let scale = peak(values).max(1e-3 * block);
            for (k, want) in values.iter().enumerate() {
                let got = truth.controls[k][row];
                let err = (got - want).abs() / scale;
                out.entries += 1;
                if err.is_nan() || err > TOL {
                    return Err(format!(
                        "{what}: {}d of control {}: {want:e} vs {got:e} (error {err:e})",
                        ROWS[row],
                        k + 1
                    ));
                }
                out.worst = out.worst.max(err);
            }
        }
    }
    Ok(out)
}

/// The states checked: the first run case of the six solver samples (no
/// rotation), and bd's run cases 2 to 7 (turns, with roll and yaw rates).
fn states() -> Vec<(&'static str, usize)> {
    let mut v: Vec<(&'static str, usize)> = SOLVER_CASES.iter().map(|n| (*n, 0)).collect();
    v.extend((1..7).map(|ir| ("bd", ir)));
    v
}

#[test]
fn avls_derivatives_are_the_true_ones_but_for_three_things() {
    use rayon::prelude::*;
    let jobs = states();
    let results: Vec<Result<Checked, String>> = jobs
        .par_iter()
        .map(|(name, ir)| check(name, *ir, None))
        .collect();
    let bad: Vec<&String> = results.iter().filter_map(|r| r.as_ref().err()).collect();
    assert!(bad.is_empty(), "{bad:#?}");
    let ok: Vec<&Checked> = results.iter().flatten().collect();
    let fold = |f: fn(&Checked) -> f64| ok.iter().map(|c| f(c)).fold(0.0f64, f64::max);
    eprintln!(
        "{} entries; worst entry {:e} of its row, worst deviation {:e} off its closed form",
        ok.iter().map(|c| c.entries).sum::<usize>(),
        fold(|c| c.worst),
        fold(|c| c.worst_deviation),
    );
    for ((name, ir), c) in jobs.iter().zip(&ok) {
        eprintln!("{name} st-{}: deviations {:?}", ir + 1, c.largest);
    }
    assert_eq!(ok.iter().map(|c| c.entries).sum::<usize>(), ENTRIES);
    // Each deviation shows up exactly where its cause is: bodies on bd and
    // supra, baseline drag on the samples whose run case has a CDo, the
    // rate sign only on bd's rotating cases (and then large).
    for ((name, ir), c) in jobs.iter().zip(&ok) {
        let bodies = matches!(*name, "bd" | "supra");
        let cdref = matches!(*name, "plane" | "bd" | "supra");
        let rotating = *name == "bd" && *ir > 0;
        let want = [bodies, bodies, cdref, rotating];
        for (kind, (&size, &on)) in c.largest.iter().zip(&want).enumerate() {
            // Off means nothing, or (rate sign) only the round-off of the
            // printed rates (1e-34 on the non-turning cases).
            let floor = [1e-7, 1e-6, 1e-3, 0.05][kind];
            assert!(
                if on { size > floor } else { size < 1e-20 },
                "{name} st-{}: deviation {kind} is {size:e}",
                ir + 1
            );
        }
    }
}

/// Every deviation is needed: leaving one out of the closed form fails the
/// first state where it appears.
#[test]
fn leaving_a_deviation_out_fails() {
    for (kind, name, ir) in [(0, "bd", 0), (1, "supra", 0), (2, "plane", 0), (3, "bd", 1)] {
        let err = check(name, ir, Some(kind))
            .err()
            .unwrap_or_else(|| panic!("dropping deviation {kind} passed on {name}"));
        assert!(err.starts_with(&format!("{name} st-{}: ", ir + 1)), "{err}");
    }
    // And the truth itself is checked: the same state passes with all of them.
    assert!(check("bd", 1, None).is_ok());
}
