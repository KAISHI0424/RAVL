//! T1086: sweeps with section polars. On a wing-tail configuration (a few
//! hundred vortices) nine alphas solved in parallel with
//! `solve_batch_with_polars` equal `solve_with_span_polars` of each state
//! alone, bit for bit, in order; `None` polars equal `Prepared::solve` of
//! each state bit for bit; a wrong Reynolds count fails every state with
//! the same error.

use ravl_aero::exec::{OperatingPoint, Prepared};
use ravl_aero::polar::{
    PolarSolveError, SpanPolars, isa, solve_batch_with_polars, solve_with_span_polars,
    strip_reynolds,
};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::{AvlFile, parse_avl};
use ravl_io::polar::read_polar_csv;
use ravl_testdata::runs_dir;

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
