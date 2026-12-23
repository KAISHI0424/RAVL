//! T1027 (plan P2): polar CSV files with several Reynolds and Mach
//! numbers. Valid files read into one set per Reynolds and Mach number;
//! invalid and edge-case files are refused with the exact message;
//! writing then reading gives the same sets (property test).

use proptest::prelude::*;
use volar_io::polar::{CSV_COLUMNS, PolarSet, read_polar_csv, write_polar_csv};

fn err(text: &str) -> String {
    read_polar_csv(text).unwrap_err().to_string()
}

#[test]
fn two_reynolds_numbers_and_two_mach_numbers() {
    let text = "# NACA 0012\n\
                Re, Mach, alpha, CL, CD, CM, note\n\
                1e6, 0, -2, -0.2142, 0.00563, -0.0026, a\n\
                5e5, 0, -2, -0.2, 0.0071, -0.002, b\n\
                \n\
                1e6, 0, 0, 0, 0.0054, 0, c\n\
                1e6, 0.3, 0, 0, 0.0056, 0, d\n\
                5e5, 0, 2.5, 0.27, 0.0075, 0.003,\n";
    let sets = read_polar_csv(text).unwrap();
    assert_eq!(sets.len(), 3);
    assert_eq!(
        sets[0],
        PolarSet {
            reynolds: 1e6,
            mach: 0.0,
            alpha: vec![-2.0, 0.0],
            cl: vec![-0.2142, 0.0],
            cd: vec![0.00563, 0.0054],
            cm: vec![-0.0026, 0.0],
        }
    );
    assert_eq!((sets[1].reynolds, sets[1].mach), (5e5, 0.0));
    assert_eq!(sets[1].alpha, [-2.0, 2.5]);
    assert_eq!(sets[1].cd, [0.0071, 0.0075]);
    assert_eq!((sets[2].reynolds, sets[2].mach), (1e6, 0.3));
    assert_eq!(sets[2].alpha, [0.0]);
}

#[test]
fn edge_cases_that_read() {
    // Columns in another order, one row, CRLF, spaces around fields.
    let sets = read_polar_csv("cm,cd,cl,alpha,mach,re\r\n 0.01 , 0.02 ,0.5,4,0.1,2e5\r\n").unwrap();
    assert_eq!(
        sets,
        [PolarSet {
            reynolds: 2e5,
            mach: 0.1,
            alpha: vec![4.0],
            cl: vec![0.5],
            cd: vec![0.02],
            cm: vec![0.01],
        }]
    );
}

#[test]
fn exact_errors() {
    assert_eq!(err(""), "empty polar file: no header line");
    assert_eq!(err("# c\n\n"), "empty polar file: no header line");
    for (i, column) in CSV_COLUMNS.iter().enumerate() {
        let mut names: Vec<&str> = CSV_COLUMNS.to_vec();
        names.remove(i);
        assert_eq!(
            err(&format!("# x\n{}\n", names.join(","))),
            format!("line 2: the header has no {column} column")
        );
    }
    assert_eq!(
        err("re,mach,alpha,cl,cd,cm,CL\n"),
        "line 1: the header names CL twice"
    );
    assert_eq!(
        err("re,mach,alpha,cl,cd,cm\n# only comments\n"),
        "the polar file has no rows after its header"
    );
    assert_eq!(
        err("re,mach,alpha,cl,cd,cm\n1e6,0,0,0,0.01\n"),
        "line 2: 5 fields for 6 columns"
    );
    assert_eq!(
        err("re,mach,alpha,cl,cd,cm\n1e6,0,0,0,0.01,0,7\n"),
        "line 2: 7 fields for 6 columns"
    );
    assert_eq!(
        err("re,mach,alpha,CL,cd,cm\n1e6,0,0,,0.01,0\n"),
        "line 2: CL is not a number: "
    );
    assert_eq!(
        err("re,mach,alpha,cl,cd,cm\n1e6,0,0,0,inf,0\n"),
        "line 2: cd is not a number: inf"
    );
    assert_eq!(
        err("re,mach,alpha,cl,cd,cm\n1e6,0,1,0,0.01,0\n5e5,0,0,0,0.01,0\n1e6,0,1,0,0.01,0\n"),
        "line 4: alpha 1 does not increase from 1 (Re 1000000, Mach 0)"
    );
    assert_eq!(
        err("re,mach,alpha,cl,cd,cm\n1e6,0.2,1,0,0.01,0\n1e6,0.2,-3,0,0.01,0\n"),
        "line 3: alpha -3 does not increase from 1 (Re 1000000, Mach 0.2)"
    );
}

fn finite() -> impl Strategy<Value = f64> {
    prop_oneof![
        -1e3f64..1e3,
        Just(0.0),
        Just(-0.0),
        (-300i32..300).prop_map(|e| 1.234_567_890_123 * 10f64.powi(e)),
    ]
}

fn sets_strategy() -> impl Strategy<Value = Vec<PolarSet>> {
    prop::collection::vec(
        (
            prop::collection::vec((0.001f64..5.0, finite(), finite(), finite()), 1..8),
            1u32..10_000,
        ),
        1..5,
    )
    .prop_map(|groups| {
        groups
            .into_iter()
            .enumerate()
            .map(|(g, (pts, m))| {
                let mut a = -10.0;
                let (mut alpha, mut cl, mut cd, mut cm) = (vec![], vec![], vec![], vec![]);
                for (step, l, d, c) in pts {
                    a += step;
                    alpha.push(a);
                    cl.push(l);
                    cd.push(d);
                    cm.push(c);
                }
                PolarSet {
                    // Distinct per group.
                    reynolds: 1e5 * (g + 1) as f64,
                    mach: f64::from(m) / 1e4,
                    alpha,
                    cl,
                    cd,
                    cm,
                }
            })
            .collect()
    })
}

proptest! {
    #[test]
    fn written_sets_read_back(sets in sets_strategy()) {
        let back = read_polar_csv(&write_polar_csv(&sets)).unwrap();
        prop_assert_eq!(back.len(), sets.len());
        for (b, s) in back.iter().zip(&sets) {
            prop_assert_eq!(b.reynolds.to_bits(), s.reynolds.to_bits());
            prop_assert_eq!(b.mach.to_bits(), s.mach.to_bits());
            for (x, y) in [(&b.alpha, &s.alpha), (&b.cl, &s.cl), (&b.cd, &s.cd), (&b.cm, &s.cm)] {
                let xb: Vec<u64> = x.iter().map(|v| v.to_bits()).collect();
                let yb: Vec<u64> = y.iter().map(|v| v.to_bits()).collect();
                prop_assert_eq!(xb, yb);
            }
        }
    }
}
