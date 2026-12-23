//! T999: derivative columns in the sweep table. On plane, each solved
//! state's CLa, CYb, Clp, Cmq, Cnr and Cma equal the `ST` MRF listing's
//! of the same state to 1e-12 relative (the MRF prints full precision);
//! a table with them round-trips bit for bit (a failed state keeps none);
//! mixing rows with and without them is refused with the exact error;
//! tables without them still read.

mod common;

use common::load_case;
use proptest::prelude::*;
use volar_aero::listings::{Listing, SolvedState};
use volar_aero::sweep::{
    DERIVATIVES, SweepRow, TableError, header_with, read_table_csv, row, row_with_derivatives,
    table_csv,
};
use volar_aero::{AxisOptions, OperatingPoint, Prepared, references};
use volar_geom::Vec3;

#[test]
fn derivatives_equal_the_st_listing_and_round_trip() {
    let (case, mesh) = load_case("plane");
    let h = &case.avl.header;
    let refs = references(h);
    let axes = AxisOptions::default();
    let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let mut points: Vec<OperatingPoint> = (0..6)
        .map(|k| OperatingPoint {
            alpha: (f64::from(k) * 2.0 - 2.0).to_radians(),
            beta: (f64::from(k) - 2.0).to_radians(),
            wrot: Vec3::new(0.01 * f64::from(k), -0.005, 0.0),
            delcon: vec![f64::from(k) - 1.0; mesh.n_controls],
            mach: h.mach,
            xyz_ref: h.xyz_ref,
            cdref: h.cdp_used(),
        })
        .collect();
    points[3].delcon.push(1.0);
    let sols: Vec<_> = points
        .iter()
        .map(|p| prep.solve(&case.avl, &mesh, p, &[]))
        .collect();
    let mut rows: Vec<SweepRow> = points
        .iter()
        .zip(&sols)
        .map(|(p, s)| row_with_derivatives(p, s, refs, axes))
        .collect();
    for (k, (p, s)) in points.iter().zip(&sols).enumerate() {
        let Ok(solution) = s else {
            assert_eq!(k, 3);
            assert!(rows[k].derivatives.is_none());
            continue;
        };
        let st = SolvedState {
            case: &case,
            mesh: &mesh,
            point: p,
            solution,
            run_case: 0,
            axes,
        }
        .mrf(Listing::St)
        .unwrap();
        let st = volar_testdata::parse_mrf(&st).unwrap();
        let d = rows[k].derivatives.unwrap();
        for (name, got) in DERIVATIVES.iter().zip(d) {
            let want = st
                .scalar(name)
                .unwrap_or_else(|| panic!("ST has no {name}"));
            assert!(
                (got - want).abs() <= 1e-12 * want.abs().max(1e-12),
                "state {k} {name}: {got:e} vs {want:e}"
            );
        }
        assert!(d[0] > 1.0, "CLa of a wing");
    }
    rows[3].delcon.pop();
    let text = table_csv(&rows).unwrap();
    assert_eq!(
        text.lines().next().unwrap(),
        header_with(mesh.n_controls, true)
    );
    assert!(
        text.lines()
            .next()
            .unwrap()
            .ends_with(",e,CLa,CYb,Clp,Cmq,Cnr,Cma,error")
    );
    assert_eq!(read_table_csv(&text).unwrap(), rows);
    // Mixed rows are refused.
    let mut mixed = rows.clone();
    mixed[4].derivatives = None;
    assert_eq!(table_csv(&mixed), Err(TableError::Derivatives { row: 4 }));
    let mut failed_with = rows.clone();
    failed_with[3].derivatives = Some([0.0; 6]);
    assert_eq!(
        table_csv(&failed_with),
        Err(TableError::Derivatives { row: 3 })
    );
    assert_eq!(
        TableError::Derivatives { row: 4 }.to_string(),
        "state 4 has derivatives where the others have none, or none where they have"
    );
    // Without derivatives the table is T998's.
    let plain: Vec<SweepRow> = points.iter().zip(&sols).map(|(p, s)| row(p, s)).collect();
    let mut plain = plain;
    plain[3].delcon.pop();
    let text = table_csv(&plain).unwrap();
    assert!(!text.contains("CLa"));
    assert_eq!(read_table_csv(&text).unwrap(), plain);
}

proptest! {
    #[test]
    fn rows_with_derivatives_round_trip(
        rows in proptest::collection::vec(
            (
                proptest::collection::vec(-1e3..1e3f64, 7),
                proptest::collection::vec(-1e3..1e3f64, 16),
                any::<bool>(),
            ),
            1..10,
        ),
    ) {
        let rows: Vec<SweepRow> = rows
            .into_iter()
            .map(|(i, o, failed)| SweepRow {
                alpha: i[0],
                beta: i[1],
                wrot: [i[2], i[3], i[4]],
                delcon: i[5..].to_vec(),
                mach: None,
                result: if failed { Err("failed".into()) } else { Ok(o[..10].try_into().unwrap()) },
                derivatives: (!failed).then(|| o[10..].try_into().unwrap()),
            })
            .collect();
        let all_failed = rows.iter().all(|r| r.result.is_err());
        let back = read_table_csv(&table_csv(&rows).unwrap()).unwrap();
        prop_assert_eq!(&back, &rows);
        prop_assert_eq!(table_csv(&rows).unwrap().contains("CLa"), !all_failed);
    }
}
