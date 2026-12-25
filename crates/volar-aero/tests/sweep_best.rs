//! T2601: `best_rows` picks the row with an output's least (or greatest)
//! value, in all or for each value of a parameter.

use proptest::prelude::*;
use volar_aero::sweep::{BestRows, SweepFileRow, SweepFileTable, best_rows, read_sweep_file_csv};

fn table(text: &str) -> SweepFileTable {
    read_sweep_file_csv(text).unwrap()
}

fn found(per: Option<&str>, rows: &[usize]) -> Result<BestRows, String> {
    Ok(BestRows {
        per: per.map(str::to_string),
        rows: rows.to_vec(),
    })
}

/// Two flaps by three CL: a tie, a failed row, a NaN and a flap that never
/// solves.
const CSV: &str = "flap,target(CL),CL,CD,error\n\
                   0,0.2,0.2,0.5,\n\
                   0,0.4,0.4,0.3,\n\
                   0,0.6,0.6,0.3,\n\
                   5,0.2,0.2,NaN,\n\
                   5,0.4,0.4,0.9,\n\
                   5,0.6,,,no trim\n\
                   -9,0.6,,,no trim\n\
                   3,0.2,0.2,NaN,\n";

#[test]
fn the_least_and_the_greatest() {
    let t = table(CSV);
    assert_eq!(best_rows(&t, "CD", false, None), found(None, &[1]));
    assert_eq!(best_rows(&t, "CD", true, None), found(None, &[4]));
    // The first of equal rows, also at the greatest.
    assert_eq!(best_rows(&t, "CL", true, None), found(None, &[2]));
    assert_eq!(best_rows(&t, "CL", false, None), found(None, &[0]));
}

#[test]
fn one_row_for_each_parameter_value() {
    let t = table(CSV);
    // Flap -9 has only a failed row and flap 3 only a NaN: no row.
    let flap = Some("flap");
    assert_eq!(best_rows(&t, "CD", false, flap), found(flap, &[1, 4]));
    assert_eq!(best_rows(&t, "CD", true, flap), found(flap, &[0, 4]));
    // The target's column by its name or the sweep file's path.
    let target = Some("target(CL)");
    for per in [target, Some("CL")] {
        assert_eq!(best_rows(&t, "CD", false, per), found(target, &[0, 1, 2]));
        assert_eq!(best_rows(&t, "CD", true, per), found(target, &[0, 4, 2]));
    }
    // A parameter of that very name comes first.
    let both = table("CL,target(CL),CD,error\n1,5,0.1,\n1,6,0.2,\n");
    assert_eq!(
        best_rows(&both, "CD", false, Some("CL")),
        found(Some("CL"), &[0])
    );
    // Negative zero is zero.
    let zero = table("a,CD,error\n0,2,\n-0,1,\n");
    assert_eq!(
        best_rows(&zero, "CD", false, Some("a")),
        found(Some("a"), &[1])
    );
}

#[test]
fn names_that_are_no_column() {
    let t = table(CSV);
    for (column, per, want) in [
        (
            "cd",
            None,
            "`cd` is not an output column (CL, CD); did you mean `CD`?",
        ),
        // T2931: AVL's own label; one of a column the table lacks says nothing.
        (
            "CLtot",
            None,
            "`CLtot` is not an output column (CL, CD); did you mean `CL`?",
        ),
        ("CYtot", None, "`CYtot` is not an output column (CL, CD)"),
        (
            "CD",
            Some("flpa"),
            "`flpa` is not a parameter column (flap, target(CL)); did you mean `flap`?",
        ),
        ("flap", None, "`flap` is not an output column (CL, CD)"),
        ("error", None, "`error` is not an output column (CL, CD)"),
        (
            "CD",
            Some("CD"),
            "`CD` is not a parameter column (flap, target(CL))",
        ),
        (
            "CD",
            Some("target(target(CL))"),
            "`target(target(CL))` is not a parameter column (flap, target(CL))",
        ),
    ] {
        assert_eq!(best_rows(&t, column, false, per), Err(want.to_string()));
    }
    let none = SweepFileTable {
        parameters: vec![],
        outputs: vec!["CL".to_string()],
        rows: vec![],
    };
    assert_eq!(best_rows(&none, "CL", false, None), found(None, &[]));
    assert_eq!(
        best_rows(&none, "CL", false, Some("a")),
        Err("`a` is not a parameter column (none)".to_string())
    );
}

proptest! {
    /// Any table: each parameter value with a number has exactly one row,
    /// in order of first appearance; no row of its value is better, and
    /// none before it is as good. The greatest is the least of the
    /// negated column.
    #[test]
    fn no_row_is_better(
        cells in prop::collection::vec((0i32..4, prop::option::of(-3i32..=3), any::<bool>()), 0..30),
    ) {
        let make = |sign: f64| SweepFileTable {
            parameters: vec!["p".to_string()],
            outputs: vec!["x".to_string()],
            rows: cells
                .iter()
                .map(|&(p, x, solved)| SweepFileRow {
                    values: vec![f64::from(p)],
                    result: if solved {
                        Ok(vec![x.map_or(f64::NAN, |x| sign * f64::from(x))])
                    } else {
                        Err("failed".to_string())
                    },
                })
                .collect(),
        };
        let t = make(1.0);
        let value = |k: usize| {
            t.rows[k].result.as_ref().ok().map(|v| v[0]).filter(|v| !v.is_nan())
        };
        let got = best_rows(&t, "x", false, Some("p")).unwrap().rows;
        let mut groups: Vec<f64> = Vec::new();
        for r in &t.rows {
            if !groups.contains(&r.values[0]) {
                groups.push(r.values[0]);
            }
        }
        let with: Vec<f64> = groups
            .into_iter()
            .filter(|g| (0..t.rows.len()).any(|k| t.rows[k].values[0] == *g && value(k).is_some()))
            .collect();
        prop_assert_eq!(got.iter().map(|&k| t.rows[k].values[0]).collect::<Vec<_>>(), with);
        for &k in &got {
            let best = value(k).unwrap();
            for other in (0..t.rows.len()).filter(|&o| t.rows[o].values == t.rows[k].values) {
                if let Some(v) = value(other) {
                    prop_assert!(best < v || (best == v && k <= other));
                }
            }
        }
        prop_assert_eq!(best_rows(&make(-1.0), "x", true, Some("p")).unwrap().rows, got);
    }
}
