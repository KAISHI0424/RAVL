//! T1140: element loads with section polars (`Prepared::loads_with_polars`,
//! `PolarSession::loads`). On a temp wing: with no polar answer the loads
//! equal `Prepared::loads` bit for bit; with a session's polars the loads
//! add to the session solve's total force (CFTOT times Sref) to 1e-12 of
//! its largest component, one profile-drag load per strip. T1141: written
//! with `loads::write_csv`, the polar loads read back exactly.

use ravl_aero::exec::{OperatingPoint, Prepared};
use ravl_aero::loads::Load;
use ravl_aero::polar::{PolarSession, SpanPolars, StripConditions};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::parse_avl;
use ravl_io::polar::read_polar_csv;

const AVL: &str = "Loads\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
                   SURFACE\nWing\n5 1.0 10 1.0\nYDUPLICATE\n0.0\n\
                   SECTION\n0 0 0 1 0\nSECTION\n0.3 4 0.2 0.6 0\n";
const CSV: &str = "re,mach,alpha,cl,cd,cm\n\
                   1e6,0,-6,-0.5,0.012,-0.02\n1e6,0,0,0.1,0.008,-0.04\n\
                   1e6,0,6,0.7,0.011,-0.05\n1e6,0,14,1.3,0.030,-0.06\n";

fn point(alpha: f64, beta: f64) -> OperatingPoint {
    OperatingPoint {
        alpha,
        beta,
        wrot: Vec3::new(0.02, -0.01, 0.005),
        delcon: Vec::new(),
        mach: 0.0,
        xyz_ref: [0.25, 0.0, 0.0],
        cdref: 0.0,
    }
}

#[test]
fn loads_with_section_polars() {
    let file = parse_avl(AVL).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let p = Prepared::new(&file, &mesh, 0.0, xyz, xyz).unwrap();
    let n = mesh.strips.len();
    let polars = SpanPolars {
        tables: vec![read_polar_csv(CSV).unwrap()],
        sections: vec![vec![Some(0), Some(0)]],
    };
    let conditions = StripConditions {
        reynolds: vec![1e6; n],
        mach: vec![0.0; n],
    };
    let session = PolarSession::new(polars, &file, &mesh, conditions).unwrap();
    for (alpha, beta) in [(0.03, 0.0), (0.09, 0.05)] {
        let pt = point(alpha, beta);
        // No polar answer: AVL's loads.
        let none = |_: usize, _: f64| None;
        assert_eq!(
            p.loads_with_polars(&mesh, &pt, &[], &none).unwrap(),
            p.loads(&mesh, &pt, &[]).unwrap()
        );
        // The session's polars.
        let loads = session.loads(&p, &mesh, &pt, &[]).unwrap();
        let sol = session.solve(&p, &file, &mesh, &pt, &[]).unwrap();
        let v = ravl_aero::vinfab(alpha, beta).v;
        let total = loads.iter().fold(Vec3::ZERO, |f, l| {
            let g = match l {
                Load::Surface(e) => e.force,
                Load::Viscous(e) => e.force,
                Load::Body(e) => e.force,
            };
            Vec3::new(f.x + g.x, f.y + g.y, f.z + g.z)
        });
        // The loads add to the solve's total force (no CDREF here, no
        // y symmetry plane: the mesh holds both halves).
        let cf = sol.totals.loads.cf;
        let sref = file.header.sref;
        let (got, want) = (
            [total.x / sref, total.y / sref, total.z / sref],
            [cf.x, cf.y, cf.z],
        );
        let peak = want.iter().fold(0.0f64, |a, x| a.max(x.abs()));
        for k in 0..3 {
            assert!(
                (got[k] - want[k]).abs() <= 1e-12 * peak,
                "alpha {alpha} item {k}: {:e} vs {:e}",
                got[k],
                want[k]
            );
        }
        // One profile-drag load per strip, its force along the strip's
        // own wind as the solve's profile drag.
        let visc: Vec<_> = loads
            .iter()
            .filter_map(|l| match l {
                Load::Viscous(e) => Some(*e),
                _ => None,
            })
            .collect();
        assert_eq!(visc.len(), n);
        let cdv: f64 = visc
            .iter()
            .map(|e| e.force.x * v.x + e.force.y * v.y + e.force.z * v.z)
            .sum::<f64>()
            / file.header.sref;
        assert!(
            (cdv - sol.totals.cdv).abs() <= 1e-12 * sol.totals.cdv,
            "{cdv} vs {}",
            sol.totals.cdv
        );
    }
}

/// T1141: the polar loads written with `loads::write_csv` read back equal
/// to `PolarSession::loads` bit for bit; beside the plain file (the wing
/// has no `CDCL`) the surface rows are the same lines and the viscous
/// rows, one per strip, are only in the polar file.
#[test]
fn polar_loads_csv() {
    use ravl_aero::loads::{read_csv, write_csv};
    let file = parse_avl(AVL).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let p = Prepared::new(&file, &mesh, 0.0, xyz, xyz).unwrap();
    let n = mesh.strips.len();
    let polars = SpanPolars {
        tables: vec![read_polar_csv(CSV).unwrap()],
        sections: vec![vec![Some(0), Some(0)]],
    };
    let conditions = StripConditions {
        reynolds: vec![2e6; n],
        mach: vec![0.0; n],
    };
    let session = PolarSession::new(polars, &file, &mesh, conditions).unwrap();
    let pt = point(0.06, 0.02);
    let with = session.loads(&p, &mesh, &pt, &[]).unwrap();
    let plain = p.loads(&mesh, &pt, &[]).unwrap();
    let (tw, tp) = (write_csv(&with), write_csv(&plain));
    assert_eq!(read_csv(&tw).unwrap(), with);
    assert_eq!(read_csv(&tp).unwrap(), plain);
    let rows = |t: &str, kind: &str| {
        t.lines()
            .filter(|l| l.starts_with(&format!("{kind},")))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(rows(&tw, "surface"), rows(&tp, "surface"));
    assert_eq!(rows(&tw, "surface").len(), mesh.vortices.len());
    assert_eq!(rows(&tw, "viscous").len(), n);
    assert!(rows(&tp, "viscous").is_empty());
    assert_eq!(tw.lines().count(), 1 + mesh.vortices.len() + n);
}
