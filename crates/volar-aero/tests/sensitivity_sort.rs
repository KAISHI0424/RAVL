//! T2613: `sort_sensitivities` puts the path first whose value, changed by
//! the same fraction, changes a column most; ties keep their order, and a
//! value of zero, a derivative that is not a number and a path that failed
//! come last, in that order.

use proptest::prelude::*;
use volar_aero::geomsens::TrimmedSensitivity;
use volar_aero::sweep::{RunSweepError, pick_sensitivity_columns, sort_sensitivities};

fn columns() -> Vec<String> {
    ["CL", "CD"].map(str::to_string).to_vec()
}

fn row(path: &str, value: f64, derivatives: Result<[f64; 2], &str>) -> TrimmedSensitivity {
    TrimmedSensitivity {
        path: path.to_string(),
        value,
        step: 1e-4,
        error: derivatives
            .as_ref()
            .map_or(Vec::new(), |d| vec![d[0] * 1e-9, d[1] * 1e-9]),
        derivatives: derivatives.map(|d| d.to_vec()).map_err(str::to_string),
        relative_error: 1e-9,
        halvings: 0,
    }
}

fn order(rows: &[TrimmedSensitivity]) -> Vec<&str> {
    rows.iter().map(|r| r.path.as_str()).collect()
}

#[test]
fn the_strongest_path_first() {
    let rows = vec![
        row("failed", 9.0, Err("no side")),
        row("nan", 9.0, Ok([f64::NAN, 1e-3])),
        row("zero", 0.0, Ok([100.0, 100.0])),
        row("small", 1.0, Ok([0.1, 0.5])),
        row("tie", -2.0, Ok([0.05, 0.0])),
        row("steep", 0.001, Ok([50.0, -3.0])),
        row("large", 10.0, Ok([-0.3, 0.01])),
        row("failed too", 1.0, Err("no side")),
        row("endless", 1.0, Ok([f64::NEG_INFINITY, 0.0])),
    ];
    let sorted = sort_sensitivities(&columns(), rows.clone(), "CL", None).unwrap();
    assert_eq!(
        order(&sorted),
        [
            "endless",
            "large",
            "small",
            "tie",
            "steep",
            "zero",
            "nan",
            "failed",
            "failed too"
        ]
    );
    // By another column, and only the first rows.
    let sorted = sort_sensitivities(&columns(), rows.clone(), "CD", Some(4)).unwrap();
    assert_eq!(order(&sorted), ["small", "large", "nan", "steep"]);
    // Whole rows move, unchanged.
    for r in &sorted {
        assert_eq!(
            format!("{r:?}"),
            format!("{:?}", rows.iter().find(|x| x.path == r.path).unwrap())
        );
    }
    // More than there are.
    let sorted = sort_sensitivities(&columns(), rows.clone(), "CL", Some(100)).unwrap();
    assert_eq!(sorted.len(), rows.len());
    for (name, hint) in [
        ("cl", "; did you mean `CL`?"),
        ("CDtot", "; did you mean `CD`?"),
        ("Cmtot", ""),
        ("", ""),
        ("path", ""),
        ("value", ""),
    ] {
        let want = format!("`{name}` is not a column (CL, CD){hint}");
        let e = sort_sensitivities(&columns(), rows.clone(), name, None).unwrap_err();
        assert!(matches!(e, RunSweepError::Sensitivity(_)));
        assert_eq!(e.to_string(), want);
        let e = pick_sensitivity_columns(&columns(), rows.clone(), &[name.to_string()]);
        assert_eq!(e.unwrap_err().to_string(), want);
    }
}

proptest! {
    /// Any table: the same rows, the sizes falling, equal sizes in the
    /// given order, and `top` a prefix of the whole.
    #[test]
    fn a_stable_descending_order(
        cells in prop::collection::vec((-3i32..=3, -3i32..=3, any::<bool>()), 0..40),
        top in 0usize..45,
    ) {
        let rows: Vec<_> = cells
            .iter()
            .enumerate()
            .map(|(k, &(v, d, ok))| {
                let d = [f64::from(d) * 0.5, 1.0];
                row(&k.to_string(), f64::from(v), if ok { Ok(d) } else { Err("no side") })
            })
            .collect();
        let sorted = sort_sensitivities(&columns(), rows.clone(), "CL", None).unwrap();
        prop_assert_eq!(sorted.len(), rows.len());
        let key = |r: &TrimmedSensitivity| {
            let k: usize = r.path.parse().unwrap();
            let size = r.derivatives.as_ref().map_or(-1.0, |d| (d[0] * r.value).abs());
            (size, k)
        };
        for w in sorted.windows(2) {
            let ((a, i), (b, j)) = (key(&w[0]), key(&w[1]));
            prop_assert!(a > b || (a == b && i < j), "{a} {i} before {b} {j}");
        }
        let few = sort_sensitivities(&columns(), rows, "CL", Some(top)).unwrap();
        prop_assert_eq!(&few[..], &sorted[..top.min(sorted.len())]);
    }
}
