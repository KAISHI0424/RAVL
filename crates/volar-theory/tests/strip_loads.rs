//! T719: strip loads and induced drag of the untwisted elliptic wing
//! (`volar_theory::wings::EllipticWing`, AR 8, 4 strips per interval, 4
//! chordwise vortices) against lifting-line theory, on meshes of 12, 24 and
//! 48 intervals.
//!
//! Lifting-line theory says an elliptic planform carries an elliptic load,
//! so its section cl is constant along the span, and its induced drag is
//! CL²/(π AR) (Anderson, *Fundamentals of Aerodynamics*, 6th ed., chapter 5). A
//! vortex lattice is a lifting-surface method, and the lifting-surface load
//! of an elliptic wing with a straight quarter-chord line is not exactly
//! elliptic: the three-quarter-chord line, where flow tangency is set,
//! curves forward near the tips. So:
//!
//! - The spanloading `CNC` (FS listing's `c cl`) follows the ellipse within
//!   0.7% over the inner half span, 3% to 80% and 5.5% to 90%, and those
//!   gaps grow slightly as the mesh is refined: they are a lifting-surface
//!   effect, not discretization error. (The task's first idea, cl constant
//!   to 1e-3, holds only in the lifting-line limit.)
//! - The Trefftz-plane induced drag converges to CL²/(π AR): 1.0% low at 12
//!   intervals, within 0.1% at 48.
//! - The near-field drag (FT's and FN's `CDi`, from the bound legs)
//!   converges more slowly: 1.7% low at 12 intervals, 0.8% at 48, its gap
//!   shrinking with each refinement.
//! - With `IYsym` 1, FN's surface is the modelled half: its CDi is exactly
//!   half the total.

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::wings::EllipticWing;

struct Run {
    /// Largest |CNC / (Cref sqrt(1 − η²)) / root value − 1| for |η| ≤ 0.5,
    /// 0.8 and 0.9.
    load_gap: [f64; 3],
    /// Trefftz-plane CDi / (CL² / (π AR)).
    far: f64,
    /// Near-field total CD / (CL² / (π AR)).
    near: f64,
}

fn run(intervals: usize) -> Run {
    let w = EllipticWing {
        intervals,
        n_span: 4,
        n_chord: 4,
        ..Default::default()
    };
    let file = parse_avl(&w.avl_text().unwrap()).unwrap();
    let mesh = Mesh::from_avl(&file, Path::new("."), false).unwrap();
    let p = OperatingPoint {
        alpha: 0.05,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: Vec::new(),
        mach: 0.0,
        xyz_ref: file.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&file, &mesh, &p, &[]).unwrap();
    let (b, cref) = (file.header.bref, file.header.cref);
    let shape = |y: f64| {
        let eta: f64 = 2.0 * y / b;
        (eta.abs(), (1.0 - eta * eta).sqrt())
    };
    let root = {
        let (_, e) = shape(mesh.strips[0].le.y);
        s.strips[0].cnc / cref / e
    };
    let mut load_gap = [0.0f64; 3];
    for (st, fs) in mesh.strips.iter().zip(&s.strips) {
        let (eta, e) = shape(st.le.y);
        let gap = (fs.cnc / cref / e / root - 1.0).abs();
        for (k, lim) in [0.5, 0.8, 0.9].into_iter().enumerate() {
            if eta <= lim {
                load_gap[k] = load_gap[k].max(gap);
            }
        }
    }
    let cl = s.totals.loads.cl;
    let ideal = cl * cl / (PI * w.aspect_ratio);
    // FN's surface CDi (CD − CDv, here CDv = 0) is the modelled half.
    assert_eq!(s.surfaces.len(), 1);
    assert_eq!(s.surface_cdv[0], 0.0);
    assert_eq!(
        2.0 * s.surfaces[0].cd,
        s.totals.loads.cd,
        "IYsym 1 doubles the half"
    );
    Run {
        load_gap,
        far: s.far_field.value.cd / ideal,
        near: s.totals.loads.cd / ideal,
    }
}

#[test]
fn elliptic_wing_loads_and_induced_drag_against_lifting_line() {
    let runs: Vec<Run> = [12, 24, 48].into_iter().map(run).collect();
    for (r, n) in runs.iter().zip([12, 24, 48]) {
        let [g50, g80, g90] = r.load_gap;
        assert!(g50 < 0.007, "{n}: load gap to eta 0.5 is {g50}");
        assert!(g80 < 0.03, "{n}: load gap to eta 0.8 is {g80}");
        assert!(g90 < 0.055, "{n}: load gap to eta 0.9 is {g90}");
        assert!(
            g50 > 0.005,
            "{n}: the lifting-surface load is not elliptic ({g50})"
        );
        assert!(r.near < 1.0, "{n}: near-field CDi below CL^2/(pi AR)");
    }
    // Refinement: the load gaps grow a little (a lifting-surface effect)...
    for w in runs.windows(2) {
        for k in 0..3 {
            assert!(w[1].load_gap[k] > w[0].load_gap[k]);
            assert!(w[1].load_gap[k] < 1.2 * w[0].load_gap[k]);
        }
        // ...while both drags close in on CL^2/(pi AR).
        assert!((w[1].far - 1.0).abs() < 0.5 * (w[0].far - 1.0).abs());
        assert!((w[1].near - 1.0).abs() < 0.75 * (w[0].near - 1.0).abs());
    }
    assert!((runs[0].far - 1.0).abs() < 0.011, "{}", runs[0].far);
    assert!((runs[2].far - 1.0).abs() < 1e-3, "{}", runs[2].far);
    assert!((runs[0].near - 1.0).abs() < 0.018, "{}", runs[0].near);
    assert!((runs[2].near - 1.0).abs() < 0.0085, "{}", runs[2].near);
}
