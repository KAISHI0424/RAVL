//! T1084: which strips' polar lookups clamped. On a rectangular wing the
//! strips whose section cl (as the solve hands it to the polar) lies past
//! the table's cl range are exactly those reported with `cl` set; strips
//! whose Reynolds number lies outside the table's are exactly those with
//! `reynolds` set; a state inside the table reports none; the solution
//! equals `solve_with_span_polars`' bit for bit.

use std::cell::RefCell;

use volar_aero::exec::{OperatingPoint, Prepared};
use volar_aero::polar::{
    SpanPolars, solve_with_span_polars, solve_with_span_polars_clamps, strip_weights,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_io::polar::read_polar_csv;
use volar_testdata::runs_dir;

const XREF: [f64; 3] = [0.25, 0.0, 0.0];
// cl ranges: [-0.30, 0.90] at Re 5e5 and [-0.32, 0.95] at Re 2e6.
const CSV: &str = "re,mach,alpha,cl,cd,cm\n\
                   5e5,0,-4,-0.30,0.011,-0.020\n5e5,0,8,0.90,0.016,-0.050\n\
                   2e6,0,-4,-0.32,0.008,-0.025\n2e6,0,8,0.95,0.012,-0.055\n";

fn wing() -> (AvlFile, Mesh, SpanPolars) {
    let avl = parse_avl(
        "Wing\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n6 1.0 12 1.0\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n0 4 0 1 0\n",
    )
    .unwrap();
    let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
    let polars = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![read_polar_csv(CSV).unwrap()],
        sections: vec![vec![Some(0), Some(0)]],
    };
    (avl, mesh, polars)
}

fn at(alpha_deg: f64) -> OperatingPoint {
    OperatingPoint {
        alpha: alpha_deg.to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: Vec::new(),
        mach: 0.0,
        xyz_ref: XREF,
        cdref: 0.0,
    }
}

/// Each strip's cl as the solve hands it to the drag polar.
fn strip_cls(p: &Prepared, avl: &AvlFile, mesh: &Mesh, point: &OperatingPoint) -> Vec<f64> {
    let cls = RefCell::new(vec![f64::NAN; mesh.strips.len()]);
    let record = |j: usize, cl: f64| {
        cls.borrow_mut()[j] = cl;
        Some((0.0, 0.0))
    };
    p.solve_with_polars(avl, mesh, point, &[], &record).unwrap();
    cls.into_inner()
}

#[test]
fn cl_clamps_are_exactly_the_strips_past_the_table() {
    let (avl, mesh, polars) = wing();
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    assert_eq!(strip_weights(&avl).unwrap().len(), mesh.strips.len());
    let re = vec![1e6; mesh.strips.len()];
    let mut seen_some = false;
    for alpha in [-6.0, 0.0, 4.0, 12.0, 14.0] {
        let point = at(alpha);
        let (sol, clamps) =
            solve_with_span_polars_clamps(&p, &avl, &mesh, &point, &[], Some(&polars), &re)
                .unwrap();
        let want_sol =
            solve_with_span_polars(&p, &avl, &mesh, &point, &[], Some(&polars), &re).unwrap();
        assert_eq!(sol, want_sol, "alpha {alpha}");
        let cls = strip_cls(&p, &avl, &mesh, &point);
        let want: Vec<usize> = (0..cls.len())
            .filter(|&j| cls[j] > 0.90 || cls[j] < -0.30)
            .collect();
        let got: Vec<usize> = clamps.iter().map(|(j, _)| *j).collect();
        assert_eq!(got, want, "alpha {alpha}: cls {cls:?}");
        for (j, c) in &clamps {
            assert!(c.cl && !c.reynolds && !c.mach, "alpha {alpha} strip {j}");
        }
        if alpha == 0.0 || alpha == 4.0 {
            assert!(clamps.is_empty(), "alpha {alpha}: inside the table");
        }
        if !want.is_empty() && want.len() < cls.len() {
            seen_some = true;
        }
    }
    assert!(seen_some, "some state clamps some strips but not all");
}

#[test]
fn reynolds_clamps_are_exactly_the_strips_outside() {
    let (avl, mesh, polars) = wing();
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let n = mesh.strips.len();
    let re: Vec<f64> = (0..n)
        .map(|j| match j % 4 {
            0 => 1e5,
            1 => 5e5,
            2 => 3e6,
            _ => 1e6,
        })
        .collect();
    let (_, clamps) =
        solve_with_span_polars_clamps(&p, &avl, &mesh, &at(2.0), &[], Some(&polars), &re).unwrap();
    let got: Vec<usize> = clamps.iter().map(|(j, _)| *j).collect();
    let want: Vec<usize> = (0..n).filter(|j| j % 4 == 0 || j % 4 == 2).collect();
    assert_eq!(got, want);
    assert!(clamps.iter().all(|(_, c)| c.reynolds && !c.cl && !c.mach));
}

#[test]
fn no_polars_report_nothing() {
    let (avl, mesh, _) = wing();
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let (sol, clamps) =
        solve_with_span_polars_clamps(&p, &avl, &mesh, &at(14.0), &[], None, &[]).unwrap();
    assert!(clamps.is_empty());
    assert_eq!(sol, p.solve(&avl, &mesh, &at(14.0), &[]).unwrap());
}
