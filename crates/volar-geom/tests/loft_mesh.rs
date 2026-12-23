//! T602: meshes lofted between section rings. Every mesh is closed and
//! manifold (each directed edge once, its reverse once, Euler
//! characteristic 2), faces outward (positive volume) in either ring
//! order, and a prism's volume is its section area times its span; sharp
//! and blunt edges and the exact errors are checked by hand.

use std::collections::HashMap;

use proptest::prelude::*;
use volar_geom::Vec3;
use volar_geom::loft::{IndexedMesh, LoftError, Ring, loft_rings, section_ring};
use volar_geom::naca::naca4;
use volar_geom::outline::closed_outline;
use volar_geom::placement::PlacedSection;
use volar_geom::section::SectionShape;

/// Closed and manifold: every directed edge appears once and its reverse
/// once, no triangle repeats a vertex, every vertex is used, and
/// V - E + F = 2 (a sphere).
fn check_closed(m: &IndexedMesh) -> Result<(), String> {
    let mut edges: HashMap<(usize, usize), usize> = HashMap::new();
    let mut used = vec![false; m.vertices.len()];
    for (k, &[a, b, c]) in m.triangles.iter().enumerate() {
        if a == b || b == c || a == c {
            return Err(format!("triangle {k} repeats a vertex"));
        }
        for (p, q) in [(a, b), (b, c), (c, a)] {
            *edges.entry((p, q)).or_insert(0) += 1;
            used[p] = true;
        }
    }
    for (&(p, q), &count) in &edges {
        if count != 1 {
            return Err(format!("edge {p}->{q} used {count} times"));
        }
        if edges.get(&(q, p)) != Some(&1) {
            return Err(format!("edge {p}->{q} has no partner"));
        }
    }
    if let Some(v) = used.iter().position(|u| !u) {
        return Err(format!("vertex {v} unused"));
    }
    let (v, e, f) = (m.vertices.len(), edges.len() / 2, m.triangles.len());
    if v + f != e + 2 {
        return Err(format!("V {v} - E {e} + F {f} != 2"));
    }
    Ok(())
}

/// A ring at span position `y` from (x, z_upper, z_lower) stations.
fn ring(y: f64, stations: &[(f64, f64, f64)]) -> Ring {
    Ring {
        upper: stations
            .iter()
            .map(|&(x, u, _)| Vec3::new(x, y, u))
            .collect(),
        lower: stations
            .iter()
            .map(|&(x, _, l)| Vec3::new(x, y, l))
            .collect(),
    }
}

/// Shoelace area of a ring's outline (upper LE to TE, then lower back).
fn section_area(stations: &[(f64, f64, f64)]) -> f64 {
    let mut pts: Vec<(f64, f64)> = stations.iter().map(|&(x, u, _)| (x, u)).collect();
    pts.extend(stations.iter().rev().map(|&(x, _, l)| (x, l)));
    let n = pts.len();
    0.5 * (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            b.0 * a.1 - a.0 * b.1
        })
        .sum::<f64>()
}

#[test]
fn rectangular_prism() {
    let box_ = [(0.0, 0.5, -0.5), (1.0, 0.5, -0.5), (2.0, 0.5, -0.5)];
    let m = loft_rings(&[ring(0.0, &box_), ring(3.0, &box_)]).unwrap();
    check_closed(&m).unwrap();
    // 6 vertices per ring; 2 quads on top, 2 below, 2 edge quads and 2
    // cap quads at each end: 10 quads, 20 triangles.
    assert_eq!((m.vertices.len(), m.triangles.len()), (12, 20));
    assert_eq!(m.volume(), 2.0 * 1.0 * 3.0);
    assert_eq!(m.area(), 2.0 * (2.0 * 3.0 + 1.0 * 3.0 + 2.0 * 1.0));
}

#[test]
fn sharp_edges_are_single_vertices() {
    let diamond = [(0.0, 0.0, 0.0), (1.0, 0.25, -0.25), (2.0, 0.0, 0.0)];
    let m = loft_rings(&[ring(0.0, &diamond), ring(1.0, &diamond)]).unwrap();
    check_closed(&m).unwrap();
    // 4 vertices per ring, no edge strips: 4 side quads, 2 x 2 cap
    // triangles.
    assert_eq!((m.vertices.len(), m.triangles.len()), (8, 12));
    assert!((m.volume() - 0.5).abs() <= 1e-15);
}

#[test]
fn sharp_meets_blunt() {
    let sharp = [(0.0, 0.0, 0.0), (1.0, 0.2, -0.2), (2.0, 0.0, 0.0)];
    let blunt = [(0.0, 0.1, -0.1), (1.0, 0.2, -0.2), (2.0, 0.05, -0.05)];
    for rings in [
        vec![ring(0.0, &sharp), ring(1.0, &blunt)],
        vec![ring(0.0, &blunt), ring(1.0, &sharp)],
        vec![ring(0.0, &sharp), ring(1.0, &blunt), ring(2.0, &sharp)],
    ] {
        let m = loft_rings(&rings).unwrap();
        check_closed(&m).unwrap();
        assert!(m.volume() > 0.0);
    }
}

#[test]
fn ring_order_does_not_change_the_mesh_volume() {
    // A tapered section: b is a scaled by 1/2 about (1, 0.2), so the side
    // quads are planar trapezoids and the solid is a frustum, whichever
    // diagonal splits each quad.
    let a = [(0.0, 0.1, -0.1), (1.0, 0.3, -0.1), (2.0, 0.0, -0.02)];
    let b: Vec<(f64, f64, f64)> = a
        .iter()
        .map(|&(x, u, l)| {
            (
                1.0 + 0.5 * (x - 1.0),
                0.2 + 0.5 * (u - 0.2),
                0.2 + 0.5 * (l - 0.2),
            )
        })
        .collect();
    let fwd = loft_rings(&[ring(0.0, &a), ring(2.0, &b)]).unwrap();
    let back = loft_rings(&[ring(2.0, &b), ring(0.0, &a)]).unwrap();
    check_closed(&fwd).unwrap();
    check_closed(&back).unwrap();
    assert!((fwd.volume() - back.volume()).abs() <= 1e-15);
    // (For warped quads the two orders split them along different
    // diagonals, and the volumes differ by the warp.)
    // The prismoid formula is exact for a frustum: V = h/6 (A0 + 4 Am + A1).
    let mid: Vec<(f64, f64, f64)> = a
        .iter()
        .zip(&b)
        .map(|(p, q)| ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0, (p.2 + q.2) / 2.0))
        .collect();
    let v = 2.0 / 6.0 * (section_area(&a) + 4.0 * section_area(&mid) + section_area(&b));
    assert!((fwd.volume() - v).abs() <= 1e-15, "{} vs {v}", fwd.volume());
}

fn placed(y: f64, chord: f64, ainc: f64) -> PlacedSection {
    PlacedSection {
        le: Vec3::new(0.1 * y, y, 0.05 * y),
        chord,
        ainc,
        chsin: chord * ainc.sin(),
        chcos: chord * ainc.cos(),
    }
}

#[test]
fn naca_wing_with_taper_twist_and_dihedral() {
    let root: SectionShape = naca4(2412, [0.0, 1.0]).into();
    let tip: SectionShape = naca4(12, [0.0, 1.0]).into();
    let rings = [
        section_ring(&root, &placed(0.0, 2.0, 0.05)),
        section_ring(&root, &placed(1.0, 1.6, 0.03)),
        section_ring(&tip, &placed(3.0, 0.8, -0.04)),
    ];
    let m = loft_rings(&rings).unwrap();
    check_closed(&m).unwrap();
    // 50 upper + 49 lower vertices per ring (sharp leading edge, blunt
    // trailing edge).
    assert_eq!(m.vertices.len(), 3 * 99);
    // Tip caps face out of the wing: -y at the root, +y at the tip.
    let (mut root_cap, mut tip_cap) = (0, 0);
    for &[a, b, c] in &m.triangles {
        let (pa, pb, pc) = (m.vertices[a], m.vertices[b], m.vertices[c]);
        let n = (pb - pa).cross(pc - pa);
        if pa.y == 0.0 && pb.y == 0.0 && pc.y == 0.0 {
            assert!(n.y < 0.0 && n.x == 0.0 && n.z == 0.0);
            root_cap += 1;
        }
        if pa.y == 3.0 && pb.y == 3.0 && pc.y == 3.0 {
            assert!(n.y > 0.0);
            tip_cap += 1;
        }
    }
    assert_eq!((root_cap, tip_cap), (2 * 49 - 1, 2 * 49 - 1));
    assert!(closed_outline(&root).is_ok() && closed_outline(&tip).is_ok());
}

#[test]
fn bad_rings_are_refused() {
    let r = ring(0.0, &[(0.0, 0.1, -0.1), (1.0, 0.1, -0.1)]);
    assert_eq!(loft_rings(&[]), Err(LoftError::TooFewRings(0)));
    assert_eq!(
        loft_rings(std::slice::from_ref(&r)),
        Err(LoftError::TooFewRings(1))
    );
    let three = ring(1.0, &[(0.0, 0.1, -0.1), (0.5, 0.1, -0.1), (1.0, 0.1, -0.1)]);
    let e = loft_rings(&[r.clone(), three]).unwrap_err();
    assert_eq!(
        e,
        LoftError::StationMismatch {
            ring: 1,
            stations: 3,
            expected: 2
        }
    );
    assert_eq!(e.to_string(), "section 2 has 3 stations, the first has 2");
    let mut odd = r.clone();
    odd.lower.pop();
    assert_eq!(
        loft_rings(&[r.clone(), odd]),
        Err(LoftError::BadRing { ring: 1 })
    );
    let pinched = ring(1.0, &[(0.0, 0.1, -0.1), (0.5, 0.0, 0.0), (1.0, 0.1, -0.1)]);
    let ok3 = ring(0.0, &[(0.0, 0.1, -0.1), (0.5, 0.1, -0.1), (1.0, 0.1, -0.1)]);
    let e = loft_rings(&[ok3, pinched]).unwrap_err();
    assert_eq!(
        e,
        LoftError::Pinched {
            ring: 1,
            station: 1
        }
    );
    assert_eq!(
        e.to_string(),
        "section 2: upper and lower surfaces touch at station 2"
    );
    let flat2 = ring(1.0, &[(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)]);
    assert_eq!(
        loft_rings(&[r, flat2]),
        Err(LoftError::Pinched {
            ring: 1,
            station: 0
        })
    );
    assert_eq!(
        LoftError::TooFewRings(1).to_string(),
        "1 sections: lofting needs at least 2"
    );
    assert_eq!(
        LoftError::BadRing { ring: 0 }.to_string(),
        "section 1 has a malformed outline"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// Any positive-thickness sections, sharp or blunt at either edge, in
    /// any number and order: closed, outward, and the volume of a straight
    /// extrusion is its area times its length.
    #[test]
    fn lofts_are_closed_and_outward(
        n in 2usize..8,
        thick in prop::collection::vec(0.01f64..0.5, 8),
        camber in prop::collection::vec(-0.2f64..0.2, 8),
        sharp_le in any::<bool>(), sharp_te in any::<bool>(),
        ys in prop::collection::vec(-5.0f64..5.0, 2..5),
    ) {
        let stations: Vec<(f64, f64, f64)> = (0..n)
            .map(|i| {
                let x = i as f64 / (n - 1) as f64;
                let edge = (i == 0 && sharp_le) || (i == n - 1 && sharp_te);
                let t = if edge { 0.0 } else { thick[i] };
                (x, camber[i] + t / 2.0, camber[i] - t / 2.0)
            })
            .collect();
        // Two stations both sharp is a flat plate (refused).
        prop_assume!(!(n == 2 && sharp_le && sharp_te));
        let mut ys = ys;
        ys.sort_by(f64::total_cmp);
        ys.dedup();
        prop_assume!(ys.len() >= 2 && ys.windows(2).all(|w| w[1] - w[0] > 1e-3));
        let rings: Vec<Ring> = ys.iter().map(|&y| ring(y, &stations)).collect();
        let m = loft_rings(&rings).unwrap();
        prop_assert!(check_closed(&m).is_ok(), "{:?}", check_closed(&m));
        let span = ys[ys.len() - 1] - ys[0];
        let v = section_area(&stations) * span;
        prop_assert!((m.volume() - v).abs() <= 1e-12 * (1.0 + v), "{} vs {}", m.volume(), v);
        let mut rev = rings.clone();
        rev.reverse();
        let r = loft_rings(&rev).unwrap();
        prop_assert!((r.volume() - m.volume()).abs() <= 1e-12 * (1.0 + v));
    }
}

#[test]
fn noise_level_edge_gaps_close() {
    // A trailing-edge gap of 1e-13 chords (under EDGE_TOLERANCE) is one
    // vertex; 1e-11 chords stays a blunt edge.
    let tol = volar_geom::loft::EDGE_TOLERANCE;
    assert_eq!(tol, 1e-12);
    for (gap, vertices) in [(1e-13, 2 * 4), (1e-11, 2 * 5)] {
        let st = [
            (0.0, 0.0, 0.0),
            (1.0, 0.1, -0.1),
            (2.0, gap / 2.0, -gap / 2.0),
        ];
        // Chord 2 and doubled heights: the gap is `gap` chords.
        let st: Vec<(f64, f64, f64)> = st.iter().map(|&(x, u, l)| (x, 2.0 * u, 2.0 * l)).collect();
        let m = loft_rings(&[ring(0.0, &st), ring(1.0, &st)]).unwrap();
        check_closed(&m).unwrap();
        assert_eq!(m.vertices.len(), vertices, "gap {gap}");
    }
}
