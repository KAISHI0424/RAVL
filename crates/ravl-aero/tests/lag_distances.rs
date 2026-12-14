//! T1020 (plan A2): lag distances between surfaces. A generated wing and
//! tail (one chordwise panel each, unswept) give the exact distance from
//! the wing's quarter chord to the tail's three-quarter chord; plane's
//! pairs equal its geometry; a wing alone has no pair.

mod common;

use ravl_aero::lag::lag_distances;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::parse_avl;
use ravl_testdata::runs_dir;

/// A wing (chord 1 at x 0) and a tail (chord 0.5 at x `tail_x`), each
/// mirrored, flat, `ns` spanwise panels, one chordwise.
fn wing_tail(tail_x: f64, ns: usize) -> Mesh {
    let src = format!(
        "Wing and tail\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n1 1.0 {ns} 1.0\nCOMPONENT\n1\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n0 4 0 1 0\n\
         SURFACE\nTail\n1 1.0 {ns} 1.0\nCOMPONENT\n2\nYDUPLICATE\n0.0\n\
         SECTION\n{tail_x} 0 0 0.5 0\nSECTION\n{tail_x} 1.5 0 0.5 0\n"
    );
    let avl = parse_avl(&src).unwrap();
    Mesh::from_avl(&avl, &runs_dir(), false).unwrap()
}

#[test]
fn generated_wing_and_tail() {
    let mesh = wing_tail(4.0, 3);
    assert_eq!(mesh.surfaces.len(), 4);
    let pairs = lag_distances(&mesh);
    // Each wing half to each tail half; nothing from the tail.
    let names: Vec<(String, String)> = pairs
        .iter()
        .map(|p| {
            (
                mesh.surfaces[p.upstream].name.clone(),
                mesh.surfaces[p.downstream].name.clone(),
            )
        })
        .collect();
    assert_eq!(pairs.len(), 4, "{names:?}");
    for p in &pairs {
        assert!(mesh.surfaces[p.upstream].name.starts_with("Wing"));
        assert!(mesh.surfaces[p.downstream].name.starts_with("Tail"));
        assert_eq!(p.distance.len(), 9);
        // Quarter chord 0.25 to three-quarter chord 4 + 0.375.
        for d in &p.distance {
            assert_eq!(*d, 4.375 - 0.25);
        }
        assert_eq!(p.max(), 4.125);
    }
    // A tail moved ahead of the wing (a canard) is the upstream one.
    let canard = wing_tail(-3.0, 2);
    let pairs = lag_distances(&canard);
    assert_eq!(pairs.len(), 4);
    for p in pairs {
        assert!(canard.surfaces[p.upstream].name.starts_with("Tail"));
        assert!(canard.surfaces[p.downstream].name.starts_with("Wing"));
        for d in &p.distance {
            assert_eq!(*d, 0.75 - (-3.0 + 0.125));
        }
    }
}

#[test]
fn plane_pairs_follow_the_geometry() {
    let (_, mesh) = common::load_case("plane");
    let pairs = lag_distances(&mesh);
    assert!(!pairs.is_empty());
    for p in &pairs {
        let (si, sj) = (&mesh.surfaces[p.upstream], &mesh.surfaces[p.downstream]);
        assert_ne!(si.component, sj.component);
        let ni = si.n_span * si.n_chord;
        for (k, row) in p.distance.chunks(ni).enumerate() {
            let xc = mesh.vortices[sj.first_vortex + k].control_point.x;
            for (m, d) in row.iter().enumerate() {
                let xv = mesh.vortices[si.first_vortex + m].center.x;
                assert!((d - (xc - xv).max(0.0)).abs() <= 1e-12 * xc.abs().max(1.0));
            }
        }
    }
}

#[test]
fn a_wing_alone_has_no_pair() {
    let src = "Wing\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
               SURFACE\nWing\n4 1.0 6 1.0\nYDUPLICATE\n0.0\n\
               SECTION\n0 0 0 1 0\nSECTION\n0.5 4 0 0.6 0\n";
    let mesh = Mesh::from_avl(&parse_avl(src).unwrap(), &runs_dir(), false).unwrap();
    assert_eq!(mesh.surfaces.len(), 2);
    assert!(lag_distances(&mesh).is_empty());
}
