//! T1026 (plan P1): XFOIL polar files. Hand-written polars in XFOIL's
//! layout read with every header value and row; the format's edge cases
//! (an empty file, one point, comments, extra columns, a table without
//! rows) read or are refused with the exact message; writing and reading
//! back gives the same polar.

use proptest::prelude::*;
use volar_io::polar::{
    PolarError, REQUIRED_COLUMNS, XfoilPolar, column_format, read_xfoil_polar, write_xfoil_polar,
};

const NACA0012: &str = "
       XFOIL         Version 6.99

 Calculated polar for: NACA 0012

 1 1 Reynolds number fixed          Mach number fixed

 xtrf =   1.000 (top)        1.000 (bottom)
 Mach =   0.000     Re =     1.000 e 6     Ncrit =   9.000

   alpha    CL        CD       CDp       CM     Top_Xtr  Bot_Xtr
  ------ -------- --------- --------- -------- -------- --------
  -2.000  -0.2142   0.00563   0.00103  -0.0026   0.7914   0.2961
   0.000   0.0000   0.00540   0.00091   0.0000   0.5381   0.5381
   2.000   0.2142   0.00563   0.00103   0.0026   0.2961   0.7914
";

fn err(text: &str) -> String {
    read_xfoil_polar(text).unwrap_err().to_string()
}

#[test]
fn naca0012_reads_every_value() {
    let p = read_xfoil_polar(NACA0012).unwrap();
    assert_eq!(p.name.as_deref(), Some("NACA 0012"));
    assert_eq!(p.mach, Some(0.0));
    assert_eq!(p.reynolds, Some(1.0e6));
    assert_eq!(p.ncrit, Some(9.0));
    assert_eq!(
        p.columns,
        ["alpha", "CL", "CD", "CDp", "CM", "Top_Xtr", "Bot_Xtr"]
    );
    assert_eq!(p.rows.len(), 3);
    assert_eq!(p.values("alpha").unwrap(), [-2.0, 0.0, 2.0]);
    assert_eq!(p.values("cl").unwrap(), [-0.2142, 0.0, 0.2142]);
    assert_eq!(p.values("CD").unwrap(), [0.00563, 0.0054, 0.00563]);
    assert_eq!(p.values("CM").unwrap(), [-0.0026, 0.0, 0.0026]);
    assert_eq!(
        p.rows[2],
        [2.0, 0.2142, 0.00563, 0.00103, 0.0026, 0.2961, 0.7914]
    );
    assert_eq!(p.values("Cdf"), None);
}

#[test]
fn edge_cases_that_read() {
    // One point, no header text, lower-case names, comments and blank
    // lines, an extra column, Re written as a plain number.
    let p = read_xfoil_polar(
        "# my polar\n Mach = 0.3 Re = 250000 Ncrit = 5\nalpha cl cd cm xcp\n\n# c\n 1.5 0.2 0.01 -0.05 0.3\n",
    )
    .unwrap();
    assert_eq!(p.name, None);
    assert_eq!(
        (p.mach, p.reynolds, p.ncrit),
        (Some(0.3), Some(2.5e5), Some(5.0))
    );
    assert_eq!(p.columns, ["alpha", "cl", "cd", "cm", "xcp"]);
    assert_eq!(p.rows, [vec![1.5, 0.2, 0.01, -0.05, 0.3]]);
    // No Mach line at all.
    let p = read_xfoil_polar("alpha CL CD CM\n0 0 0.01 0\n").unwrap();
    assert_eq!((p.mach, p.reynolds, p.ncrit), (None, None, None));
    // CRLF line ends.
    let p = read_xfoil_polar(&NACA0012.replace('\n', "\r\n")).unwrap();
    assert_eq!(p, read_xfoil_polar(NACA0012).unwrap());
}

#[test]
fn exact_errors() {
    let none = "no polar table: no line starts with the column name alpha";
    assert_eq!(err(""), none);
    assert_eq!(err("\n\n# only a comment\n"), none);
    assert_eq!(err(" Calculated polar for: x\n CL CD alpha CM\n"), none);
    for (i, column) in REQUIRED_COLUMNS.iter().enumerate().skip(1) {
        let mut names: Vec<&str> = REQUIRED_COLUMNS.to_vec();
        names.remove(i);
        let text = format!("\n{}\n0 0 0\n", names.join(" "));
        assert_eq!(
            err(&text),
            format!("line 2: the column line has no {column} column")
        );
    }
    assert_eq!(
        err("alpha CL CD CM\n ---- -- -- --\n\n"),
        "line 1: the polar table has no rows"
    );
    assert_eq!(
        err("alpha CL CD CM\n0 0.1 0.01\n"),
        "line 2: 3 numbers for 4 columns"
    );
    assert_eq!(
        err("alpha CL CD CM\n0 0.1 0.01 0 9\n"),
        "line 2: 5 numbers for 4 columns"
    );
    assert_eq!(
        err("alpha CL CD CM\n0 0.1 x 0\n"),
        "line 2: CD is not a number: x"
    );
    assert_eq!(
        err("alpha CL CD CM\n0 0.1 0.01 NaN\n"),
        "line 2: CM is not a number: NaN"
    );
    assert_eq!(
        err("alpha CL CD CM\n1 0.1 0.01 0\n# c\n-1 0.1 0.01 0\n"),
        "line 4: alpha -1 does not increase from 1 on the row before"
    );
    assert_eq!(
        err("alpha CL CD CM\n1 0.1 0.01 0\n1 0.1 0.01 0\n"),
        "line 3: alpha 1 does not increase from 1 on the row before"
    );
    // A dashed line after the first row is a row, and not a number.
    assert_eq!(
        err("alpha CL CD CM\n1 0.1 0.01 0\n-- -- -- --\n"),
        "line 3: alpha is not a number: --"
    );
    assert!(matches!(
        read_xfoil_polar("alpha CL CD\n"),
        Err(PolarError::MissingColumn {
            line: 1,
            column: "CM"
        })
    ));
}

#[test]
fn naca0012_round_trips_through_the_writer() {
    let p = read_xfoil_polar(NACA0012).unwrap();
    let text = write_xfoil_polar(&p);
    assert_eq!(read_xfoil_polar(&text).unwrap(), p);
    // The writer's rows use XFOIL's widths.
    // The writer's dashed line and rows are XFOIL's, byte for byte.
    let rows: Vec<&str> = text.lines().rev().take(4).collect();
    let want: Vec<&str> = NACA0012.lines().rev().take(4).collect();
    assert_eq!(rows, want);
    // A number wider than its field stays apart from the one before.
    let wide = XfoilPolar {
        rows: vec![vec![12345.0, -12345.0, 0.0, 0.0]],
        columns: REQUIRED_COLUMNS.map(String::from).to_vec(),
        ..p.clone()
    };
    let back = read_xfoil_polar(&write_xfoil_polar(&wide)).unwrap();
    assert_eq!(back.rows, wide.rows);
    assert_eq!(column_format("ALPHA"), (8, 3));
    assert_eq!(column_format("Cdp"), (10, 5));
}

fn polar_strategy() -> impl Strategy<Value = XfoilPolar> {
    (
        prop::collection::vec(
            (
                -2000i32..2000,
                -30000i32..30000,
                0i32..90000,
                -9000i32..9000,
            ),
            1..20,
        ),
        prop::option::of(0i32..900),
        prop::option::of((1000i64..9999, 3i32..8)),
        any::<bool>(),
    )
        .prop_map(|(pts, mach, re, named)| {
            // Strictly increasing alpha: cumulative steps of 1..4000 thousandths.
            let mut a = -10_000i32;
            let rows = pts
                .iter()
                .map(|&(step, cl, cd, cm)| {
                    a += step.rem_euclid(4000) + 1;
                    vec![
                        f64::from(a) / 1000.0,
                        f64::from(cl) / 10000.0,
                        f64::from(cd) / 100_000.0,
                        f64::from(cm) / 10000.0,
                    ]
                })
                .collect();
            XfoilPolar {
                name: named.then(|| "Test foil 1".to_string()),
                mach: mach.map(|m| f64::from(m) / 1000.0),
                reynolds: re.map(|(m, e)| m as f64 * 10f64.powi(e - 3)),
                ncrit: mach.map(|_| 9.0),
                columns: ["alpha", "CL", "CD", "CM"].map(String::from).to_vec(),
                rows,
            }
        })
}

proptest! {
    #[test]
    fn written_polars_read_back(p in polar_strategy()) {
        let back = read_xfoil_polar(&write_xfoil_polar(&p)).unwrap();
        let mut want = p.clone();
        // The Mach line holds all three numbers or none.
        if want.mach.is_some() || want.reynolds.is_some() {
            want.mach = Some(want.mach.unwrap_or(0.0));
            want.reynolds = Some(want.reynolds.unwrap_or(0.0));
            want.ncrit = Some(want.ncrit.unwrap_or(0.0));
        }
        prop_assert_eq!(back, want);
    }
}

#[test]
fn polars_combine_into_one_csv() {
    use volar_io::polar::{read_polar_csv, write_polar_csv};
    let p = read_xfoil_polar(NACA0012).unwrap();
    let low = read_xfoil_polar(&NACA0012.replace("1.000 e 6", "5.000 e 5")).unwrap();
    let sets = vec![p.to_set().unwrap(), low.to_set().unwrap()];
    assert_eq!((sets[0].reynolds, sets[0].mach), (1e6, 0.0));
    assert_eq!(sets[1].reynolds, 5e5);
    assert_eq!(sets[0].alpha, p.values("alpha").unwrap());
    assert_eq!(sets[0].cl, p.values("CL").unwrap());
    assert_eq!(sets[0].cd, p.values("CD").unwrap());
    assert_eq!(sets[0].cm, p.values("CM").unwrap());
    assert_eq!(read_polar_csv(&write_polar_csv(&sets)).unwrap(), sets);

    let bare = read_xfoil_polar("alpha CL CD CM\n0 0 0.01 0\n").unwrap();
    assert_eq!(
        bare.to_set().unwrap_err().to_string(),
        "the polar has no Mach number (no `Mach =` line)"
    );
    let no_re = read_xfoil_polar(" Mach = 0.2\nalpha CL CD CM\n0 0 0.01 0\n").unwrap();
    assert_eq!(
        no_re.to_set().unwrap_err().to_string(),
        "the polar has no Reynolds number (no `Re =` on a Mach line)"
    );
}
