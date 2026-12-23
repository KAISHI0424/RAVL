//! T2689: `first_rows` finds the first row where an output reaches a value,
//! in all or for each value of a parameter, and names the groups of rows
//! that never do.

use proptest::prelude::*;
use volar_aero::sweep::{
    FirstRows, SweepFileRow, SweepFileTable, Unreached, first_rows, read_sweep_file_csv,
};

/// Lift by tip sweep: a falling count, a failed row, a NaN, a lift
/// that never solves and one with only a NaN.
const CSV: &str = "target(CL),xle,past_mcr,CD,error\n\
                   0.7,0,4,0.1,\n\
                   0.7,1,NaN,0.3,\n\
                   0.7,2,0,0.5,\n\
                   0.7,3,0,0.7,\n\
                   0.8,0,8,0.1,\n\
                   0.8,1,,,no trim\n\
                   0.8,2,3,0.45,\n\
                   0.9,0,,,singular\n\
                   1.1,0,NaN,0.2,\n";

fn table() -> SweepFileTable {
    read_sweep_file_csv(CSV).unwrap()
}

fn never(at: Option<f64>, range: Option<(f64, f64)>) -> Unreached {
    Unreached { at, range }
}

#[test]
fn one_row_of_the_table() {
    let t = table();
    for (column, value, row) in [
        ("past_mcr", 0.0, 2),
        ("past_mcr", -0.0, 2),
        // The first row itself.
        ("past_mcr", 4.0, 0),
        // Crossed downwards, upwards, and on the first row's far side.
        ("past_mcr", 1.0, 2),
        ("past_mcr", 6.0, 4),
        ("CD", 0.5, 2),
        ("CD", 0.31, 2),
        ("CD", 0.6, 3),
    ] {
        let want = FirstRows {
            per: None,
            rows: vec![row],
            unreached: vec![],
        };
        assert_eq!(
            first_rows(&t, column, value, None),
            Ok(want),
            "{column} {value}"
        );
    }
    let want = FirstRows {
        per: None,
        rows: vec![],
        unreached: vec![never(None, Some((0.1, 0.7)))],
    };
    assert_eq!(first_rows(&t, "CD", 0.71, None), Ok(want));
}

#[test]
fn one_row_for_each_parameter_value() {
    let t = table();
    for per in ["CL", "target(CL)"] {
        let want = FirstRows {
            per: Some("target(CL)".to_string()),
            rows: vec![2],
            unreached: vec![
                never(Some(0.8), Some((3.0, 8.0))),
                never(Some(0.9), None),
                never(Some(1.1), None),
            ],
        };
        assert_eq!(first_rows(&t, "past_mcr", 0.0, Some(per)), Ok(want));
    }
    // Each group has its own first row: 0.4 is crossed at 0.7 and at 0.8.
    let got = first_rows(&t, "CD", 0.4, Some("CL")).unwrap();
    assert_eq!(got.rows, [2, 6]);
}

#[test]
fn refused_names_and_an_empty_table() {
    let t = table();
    assert_eq!(
        first_rows(&t, "xle", 0.0, None),
        Err("`xle` is not an output column (past_mcr, CD)".to_string())
    );
    assert_eq!(
        first_rows(&t, "CD", 0.0, Some("past_mcr")),
        Err("`past_mcr` is not a parameter column (target(CL), xle)".to_string())
    );
    let none = read_sweep_file_csv("a,CD,error\n").unwrap();
    let got = first_rows(&none, "CD", 0.0, None).unwrap();
    assert_eq!((got.rows, got.unreached), (vec![], vec![never(None, None)]));
    let got = first_rows(&none, "CD", 0.0, Some("a")).unwrap();
    assert_eq!((got.rows, got.unreached), (vec![], vec![]));
}

proptest! {
    /// Any table: every parameter value is either found or unreached; the
    /// row found reaches the value and none of its group before it does; an
    /// unreached group's range holds the value strictly outside; and
    /// negating the column and the value changes nothing.
    #[test]
    fn nothing_before_the_row_reaches_the_value(
        cells in prop::collection::vec((0i32..4, prop::option::of(-3i32..=3), any::<bool>()), 0..30),
        twice in -7i32..=7,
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
        let value = f64::from(twice) / 2.0;
        let got = first_rows(&t, "x", value, Some("p")).unwrap();
        // Each group's numbers with their rows, in order.
        let mut groups: Vec<(f64, Vec<(usize, f64)>)> = Vec::new();
        for (k, r) in t.rows.iter().enumerate() {
            if !groups.iter().any(|g| g.0 == r.values[0]) {
                groups.push((r.values[0], vec![]));
            }
            let g = groups.iter_mut().find(|g| g.0 == r.values[0]).unwrap();
            if let Ok(v) = &r.result && !v[0].is_nan() {
                g.1.push((k, v[0]));
            }
        }
        let (mut rows, mut unreached) = (got.rows.iter(), got.unreached.iter());
        for (at, numbers) in &groups {
            let low = numbers.iter().all(|n| n.1 < value);
            let high = numbers.iter().all(|n| n.1 > value);
            if low || high {
                let u = unreached.next().unwrap();
                prop_assert_eq!(u.at, Some(*at));
                let least = numbers.iter().map(|n| n.1).reduce(f64::min);
                let greatest = numbers.iter().map(|n| n.1).reduce(f64::max);
                prop_assert_eq!(u.range, least.zip(greatest));
                continue;
            }
            let k = *rows.next().unwrap();
            let i = numbers.iter().position(|n| n.0 == k).unwrap();
            let before = &numbers[..i];
            let x = numbers[i].1;
            prop_assert!(before.iter().all(|n| n.1 < value) || before.iter().all(|n| n.1 > value));
            prop_assert!(x == value || before.first().is_some_and(|n| (n.1 < value) != (x < value)));
        }
        prop_assert!(rows.next().is_none() && unreached.next().is_none());
        prop_assert_eq!(first_rows(&make(-1.0), "x", -value, Some("p")).unwrap().rows, got.rows);
    }
}
