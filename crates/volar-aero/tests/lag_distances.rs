//! T1020 (plan A2): lag distances between surfaces. A generated wing and
//! tail (one chordwise panel each, unswept) give the exact distance from
//! the wing's quarter chord to the tail's three-quarter chord; plane's
//! pairs equal its geometry; a wing alone has no pair. T1061: lags along
//! the freestream equal x bit for bit at alpha 0 and the hand projection
//! at 10 degrees.

mod common;

use volar_aero::lag::lag_distances;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_testdata::runs_dir;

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

// T1061: lags along the freestream.

/// The generated wing and tail with the tail raised by `dz`.
fn wing_tail_raised(dz: f64, ns: usize) -> Mesh {
    let src = format!(
        "Wing and tail\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n1 1.0 {ns} 1.0\nCOMPONENT\n1\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n0 4 0 1 0\n\
         SURFACE\nTail\n1 1.0 {ns} 1.0\nCOMPONENT\n2\nYDUPLICATE\n0.0\n\
         SECTION\n4 0 {dz} 0.5 0\nSECTION\n4 1.5 {dz} 0.5 0\n"
    );
    let avl = parse_avl(&src).unwrap();
    Mesh::from_avl(&avl, &runs_dir(), false).unwrap()
}

#[test]
fn along_the_flow_at_alpha_zero_equals_x() {
    use volar_aero::lag::lag_distances_along;
    for mesh in [
        wing_tail(4.0, 3),
        wing_tail(-3.0, 2),
        wing_tail_raised(0.5, 3),
    ] {
        assert_eq!(lag_distances_along(&mesh, 0.0), lag_distances(&mesh));
    }
    let (_, plane) = common::load_case("plane");
    let (a, b) = (lag_distances_along(&plane, 0.0), lag_distances(&plane));
    assert_eq!(a.len(), b.len());
    for (p, q) in a.iter().zip(&b) {
        assert_eq!((p.upstream, p.downstream), (q.upstream, q.downstream));
        let bits = |v: &[f64]| v.iter().map(|d| d.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&p.distance), bits(&q.distance));
    }
}

#[test]
fn along_the_flow_at_ten_degrees() {
    use volar_aero::lag::lag_distances_along;
    let a = 10f64.to_radians();
    let mesh = wing_tail_raised(0.5, 3);
    let pairs = lag_distances_along(&mesh, a);
    assert_eq!(pairs.len(), 4);
    // Quarter chord (0.25, y, 0) to three-quarter chord (4.375, y, 0.5).
    let want = 4.125 * a.cos() + 0.5 * a.sin();
    for p in &pairs {
        assert!(mesh.surfaces[p.downstream].name.starts_with("Tail"));
        for d in &p.distance {
            assert!((d - want).abs() <= 1e-12 * want, "{d} {want}");
        }
    }
    // Against each vortex's own geometry on plane.
    let (_, plane) = common::load_case("plane");
    for p in lag_distances_along(&plane, a) {
        let (si, sj) = (&plane.surfaces[p.upstream], &plane.surfaces[p.downstream]);
        let ni = si.n_span * si.n_chord;
        for (k, row) in p.distance.chunks(ni).enumerate() {
            let c = plane.vortices[sj.first_vortex + k].control_point;
            for (m, d) in row.iter().enumerate() {
                let v = plane.vortices[si.first_vortex + m].center;
                let hand = ((c.x - v.x) * a.cos() + (c.z - v.z) * a.sin()).max(0.0);
                assert!((d - hand).abs() <= 1e-12 * c.x.abs().max(1.0));
            }
        }
    }
    // A tail low enough is no longer behind the wing's wake direction at
    // a steep angle: the lag goes to zero, never negative.
    let low = wing_tail_raised(-30.0, 2);
    let steep = lag_distances_along(&low, 80f64.to_radians());
    assert!(steep.iter().all(|p| p.distance.iter().all(|d| *d >= 0.0)));
    assert!(
        steep
            .iter()
            .all(|p| !low.surfaces[p.downstream].name.starts_with("Tail"))
    );
}

/// T1337: `Mesh::lagging_surfaces` lists exactly the pairs of
/// `lag_distances`, in order, on the generated models and every sample
/// that builds.
#[test]
fn lagging_surfaces_are_the_pairs() {
    let indices = |mesh: &Mesh| -> Vec<(usize, usize)> {
        let pairs = lag_distances(mesh);
        pairs.iter().map(|p| (p.upstream, p.downstream)).collect()
    };
    for (tail_x, n) in [(4.0, 4), (-3.0, 4), (0.25, 8)] {
        let mesh = wing_tail(tail_x, 2);
        assert_eq!(mesh.lagging_surfaces(), indices(&mesh), "{tail_x}");
        assert_eq!(mesh.lagging_surfaces().len(), n, "{tail_x}");
    }
    let (mut built, mut some) = (0, 0);
    for f in std::fs::read_dir(runs_dir()).unwrap() {
        let path = f.unwrap().path();
        if path.extension().is_none_or(|e| e != "avl") {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let Ok(file) = volar_geom::input::load_avl_bytes(&bytes, &runs_dir()) else {
            continue;
        };
        let Ok(mesh) = Mesh::from_avl(&file, &runs_dir(), latin1) else {
            continue;
        };
        built += 1;
        let pairs = mesh.lagging_surfaces();
        assert_eq!(pairs, indices(&mesh), "{}", path.display());
        some += usize::from(!pairs.is_empty());
    }
    assert!(built >= 20 && some >= 5 && some < built, "{built} {some}");
}
