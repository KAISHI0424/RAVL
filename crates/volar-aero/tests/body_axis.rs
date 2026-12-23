//! T097: the body-axis derivative matrix (`DERMATB`, the `SB` command)
//! against AVL's own SB listing in full precision
//! (`reference/outputs/<case>/mrf/sb-1.txt`, T360) for the first run case
//! of the six solver samples.
//!
//! Four of the six first run cases are trimmed, so each solve runs at the
//! state AVL printed in its ST output of the same case; T360's tests show
//! that the SB listing is at that state bit for bit.

mod common;

use common::{load_case, printed_point};

use volar_aero::{
    AxisOptions, BodyAxisDeriv, BodyAxisDerivatives, body_axis_derivatives, references, solve,
};
use volar_testdata::{
    CommandFormat, MrfFile, SIDESLIP_CASES, SOLVER_CASES, command_output, parse_mrf,
    reference_case, sideslip_output,
};

/// The limit, as a part of the largest of a variable's six values.
const TOL: f64 = 1e-12;

/// VOLAR's matrix and AVL's listing: at the first run case's state, or
/// (`sideslip`) at the sideslipped state of T390, whose listing's head
/// gives the state.
fn matrix(name: &str, sideslip: bool) -> (BodyAxisDerivatives, MrfFile) {
    let (case, mesh) = load_case(name);
    let sb = if sideslip {
        sideslip_output(name, CommandFormat::Mrf, "sb")
    } else {
        command_output(name, CommandFormat::Mrf, "sb")
    };
    let sb = parse_mrf(&sb.unwrap()).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let p = if sideslip {
        printed_point(&case, &sb, 0, name)
    } else {
        printed_point(&case, &reference_case(name).unwrap().stability[0], 0, name)
    };
    let sol = solve(&case.avl, &mesh, &p, &vec![0.0; mesh.n_designs])
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    let got = body_axis_derivatives(
        &sol.totals,
        AxisOptions::default().dir(),
        references(&case.avl.header),
    );
    assert_eq!(sb.kind, "DERMATB", "{name}");
    assert!(
        sb.text.iter().any(|l| l == "Geometry-axis derivatives..."),
        "{name}"
    );
    (got, sb)
}

const ROWS: [&str; 6] = ["CX", "CY", "CZ", "Cl", "Cm", "Cn"];

/// AVL's six values for one variable: `suffix` is `u` ... `r`, or the
/// index of a control (`d`) or design (`g`) column.
fn avl_column(sb: &MrfFile, suffix: &str, column: Option<usize>, what: &str) -> [f64; 6] {
    ROWS.map(|row| match column {
        None => {
            let name = format!("{row}{suffix}");
            sb.scalar(&name)
                .unwrap_or_else(|| panic!("{what}: no {name}"))
        }
        Some(k) => {
            let name = format!("{row}{suffix}*");
            sb.vector(&name)
                .unwrap_or_else(|| panic!("{what}: no {name}"))[k]
        }
    })
}

/// Compares one variable's six values; returns the worst error as a part
/// of the column's largest value, or the first difference. Where AVL's
/// column is all zero (a flat wing at zero angle of attack feels no change
/// of the axial velocity), VOLAR's must be zero to rounding: `listing_peak`
/// is the largest value of the whole listing.
fn compare(
    what: &str,
    got: &BodyAxisDeriv,
    want: [f64; 6],
    listing_peak: f64,
) -> Result<f64, String> {
    let peak = want.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let (scale, limit) = if peak > 0.0 {
        (peak, TOL)
    } else {
        (listing_peak, 1e-14)
    };
    let mut worst = 0.0f64;
    for ((g, w), row) in got.rows().iter().zip(want).zip(ROWS) {
        let err = (g - w).abs() / scale;
        if err.is_nan() || err > limit {
            return Err(format!("{what} {row}: {g:e} vs {w:e} (error {err:e})"));
        }
        worst = worst.max(err);
    }
    Ok(if peak > 0.0 { worst } else { 0.0 })
}

/// The largest value of a listing.
fn listing_peak(columns: &[(String, BodyAxisDeriv, [f64; 6])]) -> f64 {
    columns
        .iter()
        .flat_map(|c| c.2)
        .fold(0.0f64, |m, v| m.max(v.abs()))
}

/// Every column of one sample: (name, VOLAR's values, AVL's values).
fn columns(name: &str, sideslip: bool) -> Vec<(String, BodyAxisDeriv, [f64; 6])> {
    let (got, sb) = matrix(name, sideslip);
    assert_eq!(got.controls.len(), sb.control_names.len(), "{name}");
    assert_eq!(got.designs.len(), sb.design_names.len(), "{name}");
    let mut out = Vec::new();
    for (k, s) in ["u", "v", "w"].iter().enumerate() {
        out.push((
            format!("{name} {s}"),
            got.velocity[k],
            avl_column(&sb, s, None, name),
        ));
    }
    for (k, s) in ["p", "q", "r"].iter().enumerate() {
        out.push((
            format!("{name} {s}"),
            got.rate[k],
            avl_column(&sb, s, None, name),
        ));
    }
    for (k, d) in got.controls.iter().enumerate() {
        let what = format!("{name} control {}", sb.control_names[k].trim());
        out.push((what, *d, avl_column(&sb, "d", Some(k), name)));
    }
    for (k, g) in got.designs.iter().enumerate() {
        let what = format!("{name} design {}", sb.design_names[k].trim());
        out.push((what, *g, avl_column(&sb, "g", Some(k), name)));
    }
    out
}

#[test]
fn the_six_solver_samples_give_avls_sb_listing() {
    use rayon::prelude::*;
    let all: Vec<Vec<(String, BodyAxisDeriv, [f64; 6])>> = SOLVER_CASES
        .par_iter()
        .map(|name| columns(name, false))
        .collect();
    assert_eq!(check_listings(&all), COVERED);
}

/// T390: the sideslipped, rolling and yawing state of vanilla and bd, with
/// the rudder deflected. Here no column is zero: the entries that vanish
/// in symmetric flight are checked too.
#[test]
fn the_sideslipped_state_gives_avls_sb_listing() {
    let all: Vec<Vec<(String, BodyAxisDeriv, [f64; 6])>> = SIDESLIP_CASES
        .iter()
        .map(|name| columns(name, true))
        .collect();
    assert_eq!(check_listings(&all), SIDESLIP_COVERED);
    // In symmetric flight these entries are zero to rounding; here they
    // are not.
    for name in SIDESLIP_CASES {
        let (_, sb) = matrix(name, true);
        let (_, sym) = matrix(name, false);
        for key in [
            "CXv", "CZv", "Cmv", "CYu", "CYw", "Clu", "Clw", "Cnu", "Cnw",
        ] {
            let (s, y) = (sb.scalar(key).unwrap(), sym.scalar(key).unwrap());
            assert!(
                s.abs() > 1e6 * y.abs().max(1e-300),
                "{name} {key}: {s:e} vs {y:e}"
            );
        }
    }
}

/// Compares every column of the listings and returns (values, control
/// columns, design columns, columns all zero in AVL).
fn check_listings(all: &[Vec<(String, BodyAxisDeriv, [f64; 6])>]) -> (usize, usize, usize, usize) {
    let mut bad = Vec::new();
    let mut worst = (0.0f64, String::new());
    let (mut values, mut controls, mut designs, mut zero_columns) = (0, 0, 0, 0);
    for sample in all {
        let top = listing_peak(sample);
        assert!(top > 1.0, "a listing has its pitch damping");
        for (what, got, want) in sample {
            match compare(what, got, *want, top) {
                Ok(e) => {
                    if e > worst.0 {
                        worst = (e, what.clone());
                    }
                }
                Err(e) => bad.push(e),
            }
            values += 6;
            controls += usize::from(what.contains(" control "));
            designs += usize::from(what.contains(" design "));
            // A shift of ten times the limit in any one entry is caught.
            let peak = want.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            zero_columns += usize::from(peak == 0.0);
            let shift = if peak > 0.0 {
                10.0 * TOL * peak
            } else {
                1e-13 * top
            };
            for row in 0..6 {
                let mut rows = got.rows();
                rows[row] += shift;
                let shifted = BodyAxisDeriv {
                    cx: rows[0],
                    cy: rows[1],
                    cz: rows[2],
                    cl: rows[3],
                    cm: rows[4],
                    cn: rows[5],
                };
                assert!(
                    compare(what, &shifted, *want, top).is_err(),
                    "{what} row {row}"
                );
            }
        }
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    eprintln!(
        "{values} values, {controls} control and {designs} design columns, {zero_columns} all zero; worst {:e} ({})",
        worst.0, worst.1
    );
    (values, controls, designs, zero_columns)
}

/// Values compared, control columns, design columns and columns that are
/// all zero in AVL, over the six.
const COVERED: (usize, usize, usize, usize) = (360, 18, 6, 3);

/// The same over the sideslipped state of vanilla and bd.
const SIDESLIP_COVERED: (usize, usize, usize, usize) = (108, 6, 0, 0);

/// The listing's signs matter in these samples: with the geometry axes'
/// signs (`DIR` = +1) every sample differs from AVL's standard-axis
/// listing, in the entries that pair an x or z row with a y variable or
/// the other way round.
#[test]
fn the_wrong_axis_sign_is_caught() {
    for name in SOLVER_CASES {
        let (case, mesh) = load_case(name);
        let st = &reference_case(name).unwrap().stability[0];
        let p = printed_point(&case, st, 0, name);
        let sol = solve(&case.avl, &mesh, &p, &vec![0.0; mesh.n_designs]).unwrap();
        let geo = body_axis_derivatives(&sol.totals, 1.0, references(&case.avl.header));
        let sb = parse_mrf(&command_output(name, CommandFormat::Mrf, "sb").unwrap()).unwrap();
        // Roll due to sideslip velocity and normal force due to pitch rate
        // carry DIR; side force due to sideslip and the pitch damping do not.
        let v = avl_column(&sb, "v", None, name);
        let top = v.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        assert!(compare(name, &geo.velocity[1], v, top).is_err(), "{name} v");
        assert_eq!(geo.velocity[1].cy.signum(), v[1].signum(), "{name} CYv");
        assert_eq!(geo.velocity[1].cl.signum(), -v[3].signum(), "{name} Clv");
        let q = avl_column(&sb, "q", None, name);
        assert_eq!(geo.rate[1].cm.signum(), q[4].signum(), "{name} Cmq");
        assert_eq!(geo.rate[1].cz.signum(), -q[2].signum(), "{name} CZq");
    }
}
