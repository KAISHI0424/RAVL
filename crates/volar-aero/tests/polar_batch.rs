//! T1086: sweeps with section polars. On a wing-tail configuration (a few
//! hundred vortices) nine alphas solved in parallel with
//! `solve_batch_with_polars` equal `solve_with_span_polars` of each state
//! alone, bit for bit, in order; `None` polars equal `Prepared::solve` of
//! each state bit for bit; a wrong Reynolds count fails every state with
//! the same error.

use volar_aero::exec::{OperatingPoint, Prepared};
use volar_aero::polar::{
    PolarSolveError, SpanPolars, isa, solve_batch_with_polars, solve_with_span_polars,
    strip_reynolds,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_io::polar::read_polar_csv;
use volar_testdata::runs_dir;

const XREF: [f64; 3] = [0.3, 0.0, 0.0];
const CSV: &str = "re,mach,alpha,cl,cd,cm\n\
                   5e5,0,-4,-0.30,0.011,-0.020\n5e5,0,8,0.90,0.016,-0.050\n\
                   2e6,0,-4,-0.32,0.008,-0.025\n2e6,0,8,0.95,0.012,-0.055\n";

fn plane() -> (AvlFile, Mesh, SpanPolars) {
    let avl = parse_avl(
        "Plane\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.3 0.0 0.0\n0.0\n\
         SURFACE\nWing\n10 1.0 20 1.0\nYDUPLICATE\n0.0\nANGLE\n2.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n0.1 4 0 0.8 0\n\
         SURFACE\nTail\n6 1.0 8 1.0\nYDUPLICATE\n0.0\n\
         SECTION\n3.5 0 0.2 0.6 0\nCONTROL\nelevator 1.0 0.0 0 0 0 1\n\
         SECTION\n3.6 1.2 0.2 0.5 0\nCONTROL\nelevator 1.0 0.0 0 0 0 1\n",
    )
    .unwrap();
    let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
    let polars = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![read_polar_csv(CSV).unwrap()],
        sections: vec![vec![Some(0), Some(0)], vec![Some(0), None]],
    };
    (avl, mesh, polars)
}

fn points() -> Vec<OperatingPoint> {
    (0..9)
        .map(|k| OperatingPoint {
            alpha: (-4.0 + 2.0 * f64::from(k)).to_radians(),
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![-2.0 + 0.5 * f64::from(k)],
            mach: 0.0,
            xyz_ref: XREF,
            cdref: 0.01,
        })
        .collect()
}

#[test]
fn batch_equals_single_states() {
    let (avl, mesh, polars) = plane();
    assert!(mesh.vortices.len() > 400, "{}", mesh.vortices.len());
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let re = strip_reynolds(&mesh, 25.0, 1.0, &isa(500.0).unwrap());
    let pts = points();
    let got = solve_batch_with_polars(&p, &avl, &mesh, &pts, &[], Some(&polars), &re);
    assert_eq!(got.len(), pts.len());
    for (k, (g, pt)) in got.iter().zip(&pts).enumerate() {
        let want = solve_with_span_polars(&p, &avl, &mesh, pt, &[], Some(&polars), &re);
        assert_eq!(g, &want, "state {k}");
        let plain = p.solve(&avl, &mesh, pt, &[]).unwrap();
        assert!(
            g.as_ref().unwrap().totals.cdv > plain.totals.cdv,
            "state {k}"
        );
    }
    let none = solve_batch_with_polars(&p, &avl, &mesh, &pts, &[], None, &[]);
    for (k, (g, pt)) in none.iter().zip(&pts).enumerate() {
        assert_eq!(
            g,
            &p.solve(&avl, &mesh, pt, &[])
                .map_err(PolarSolveError::Solve),
            "state {k}"
        );
    }
}

#[test]
fn wrong_count_fails_every_state() {
    let (avl, mesh, polars) = plane();
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let got = solve_batch_with_polars(&p, &avl, &mesh, &points(), &[], Some(&polars), &[1e6; 3]);
    let n = mesh.strips.len();
    assert!(got.iter().all(|r| r
        == &Err(PolarSolveError::StripCount {
            strips: n,
            reynolds: 3
        })));
}

/// T1087: the polar sweep table. Nine states (one replaced by a failure) written with `polar_table_csv` read back bit for
/// bit; each solved state's clamp count equals
/// `solve_with_span_polars_clamps`' list length; the table without its
/// clamp column is `table_csv`'s, byte for byte.
#[test]
fn polar_table_round_trip() {
    use volar_aero::polar::{
        CLAMPED_COLUMN, polar_row, polar_table_csv, read_polar_table_csv,
        solve_batch_with_polars_clamps, solve_with_span_polars_clamps,
    };
    use volar_aero::sweep::{read_table_csv, row, table_csv};
    let (avl, mesh, polars) = plane();
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let re = strip_reynolds(&mesh, 25.0, 1.0, &isa(500.0).unwrap());
    let pts = points();
    let mut results =
        solve_batch_with_polars_clamps(&p, &avl, &mesh, &pts, &[], Some(&polars), &re);
    // A failed state (a per-state failure that keeps the table's columns).
    let failure = Err(PolarSolveError::StripCount {
        strips: 7,
        reynolds: 2,
    });
    let solved3 = std::mem::replace(&mut results[3], failure);
    assert!(solved3.is_ok());
    let rows: Vec<_> = pts
        .iter()
        .zip(&results)
        .map(|(pt, r)| polar_row(pt, r))
        .collect();
    let mut some_clamped = false;
    for (k, ((_, n), pt)) in rows.iter().zip(&pts).enumerate() {
        if k == 3 {
            assert_eq!(*n, None);
            continue;
        }
        let alone = solve_with_span_polars_clamps(&p, &avl, &mesh, pt, &[], Some(&polars), &re);
        assert_eq!(&results[k], &alone, "state {k}");
        assert_eq!(*n, alone.as_ref().ok().map(|(_, c)| c.len()), "state {k}");
        some_clamped |= n.unwrap_or(0) > 0;
    }
    assert!(some_clamped, "the high alphas run past the table");
    assert_eq!(
        rows[3].0.result,
        Err("2 Reynolds numbers for 7 strips: give one per strip".to_string())
    );
    let text = polar_table_csv(&rows).unwrap();
    assert!(
        text.lines()
            .next()
            .unwrap()
            .ends_with(&format!(",{CLAMPED_COLUMN},error"))
    );
    assert_eq!(read_polar_table_csv(&text).unwrap(), rows);
    // Without the column: table_csv of the plain rows, byte for byte.
    let plain: Vec<_> = rows.iter().map(|(r, _)| r.clone()).collect();
    let stripped: String = text
        .lines()
        .map(|l| {
            let cut = l.rfind(',').unwrap();
            let col = l[..cut].rfind(',').unwrap();
            format!("{}{}\n", &l[..col], &l[cut..])
        })
        .collect();
    assert_eq!(stripped, table_csv(&plain).unwrap());
    assert_eq!(read_table_csv(&stripped).unwrap(), plain);
    // A solved state's row equals sweep::row of its solution.
    let (sol, _) = results[0].as_ref().unwrap();
    assert_eq!(rows[0].0, row(&pts[0], &Ok(sol.clone())));
}

#[test]
fn polar_table_refusals() {
    use volar_aero::polar::read_polar_table_csv;
    use volar_aero::sweep::{TableError, header};
    let plain = format!("{}\n", header(0));
    assert_eq!(read_polar_table_csv(&plain), Err(TableError::Header));
    let h = header(0).replace(",error", ",clamped,error");
    let ok = "0.0,0.0,0.0,0.0,0.0,1.0,2.0,3.0,4.0,5.0,6.0,7.0,8.0,9.0,10.0";
    assert_eq!(
        read_polar_table_csv(&format!("{h}\n{ok},x,\n")),
        Err(TableError::Line { line: 2 })
    );
    assert_eq!(
        read_polar_table_csv(&format!("{h}\n{ok},,\n")),
        Err(TableError::Line { line: 2 }),
        "a solved state needs its count"
    );
    let failed = "0.0,0.0,0.0,0.0,0.0,,,,,,,,,,";
    assert_eq!(
        read_polar_table_csv(&format!("{h}\n{failed},2,boom\n")),
        Err(TableError::Line { line: 2 }),
        "a failed state has no count"
    );
    let rows = read_polar_table_csv(&format!("{h}\n{ok},2,\n{failed},,boom\n")).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[0].1, rows[1].1), (Some(2), None));
    assert_eq!(rows[1].0.result, Err("boom".to_string()));
}
