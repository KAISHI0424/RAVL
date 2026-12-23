//! T1180: `symmetry_plane_warnings` on b737. One cambered polar (cm
//! -0.05 at cl 0) on every section gives exactly three warnings, for the
//! surfaces in the plane of symmetry (Fin, Fuselage V Bottom, Fuselage V
//! Top), with the exact text; a symmetric polar (cm 0) on those three, as
//! docs/polars.md's example has it, gives none; a table used on several
//! sections of one surface warns once.

mod common;

use common::load_case;
use volar_aero::polar::{SpanPolars, SymmetryPlaneWarning, symmetry_plane_warnings};
use volar_io::polar::read_polar_csv;

const CAMBERED: &str = "re,mach,alpha,cl,cd,cm\n\
                        1e6,0,-8,-0.6,0.0105,-0.045\n1e6,0,0,0.25,0.0062,-0.05\n\
                        1e6,0,8,1.1,0.0105,-0.054\n";
const SYMMETRIC: &str = "re,mach,alpha,cl,cd,cm\n\
                         1e6,0,-8,-0.8,0.0105,0\n1e6,0,0,0,0.0062,0\n1e6,0,8,0.8,0.0105,0\n";

#[test]
fn b737_in_plane_surfaces_warn() {
    let (case, _) = load_case("b737");
    let in_plane = ["Fin", "Fuselage V Bottom", "Fuselage V Top"];
    let polars = |fix: bool| SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![
            read_polar_csv(CAMBERED).unwrap(),
            read_polar_csv(SYMMETRIC).unwrap(),
        ],
        sections: case
            .avl
            .surfaces
            .iter()
            .map(|s| {
                let k = usize::from(fix && in_plane.contains(&s.name.trim()));
                vec![Some(k); s.sections.len()]
            })
            .collect(),
    };
    let w = symmetry_plane_warnings(&polars(false), &case.avl);
    let names: Vec<&str> = w.iter().map(|w| w.name.trim()).collect();
    assert_eq!(names, in_plane);
    // cm at cl 0 interpolated between the rows at cl -0.6 and 0.25.
    let cm = -0.045 + (0.6 / 0.85) * (-0.05 + 0.045);
    for x in &w {
        assert_eq!(x.table, 0);
        assert!((x.cm - cm).abs() < 1e-15, "{}", x.cm);
        assert!(case.avl.surfaces[x.surface].y_duplicate.is_none());
        assert!(case.avl.surfaces[x.surface].sections.len() > 1);
    }
    assert_eq!(
        w[0].to_string(),
        format!(
            "surface Fin lies in the plane of symmetry, but polar table 1 has cm {} at cl 0: \
             its section moments roll and yaw the airplane (give it a symmetric polar)",
            w[0].cm
        )
    );
    assert_eq!(
        symmetry_plane_warnings(&polars(true), &case.avl),
        Vec::<SymmetryPlaneWarning>::new()
    );
    // No polars at all: nothing to warn about.
    let none = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: Vec::new(),
        sections: case
            .avl
            .surfaces
            .iter()
            .map(|s| vec![None; s.sections.len()])
            .collect(),
    };
    assert!(symmetry_plane_warnings(&none, &case.avl).is_empty());
}
