//! T660: overlap check between the solids of a case.
//!
//! - Generated cubes: overlapping, face-, edge- and corner-touching,
//!   partly touching on a face, apart (by 1e-12 too), and nested (not
//!   reported, as documented).
//! - Single triangles: crossing, T-junction, edge on edge, coplanar cases.
//! - Random triangle soups on a small integer grid (many degenerate
//!   contacts): the contact is symmetric, and the pruned search finds the
//!   same contact and first pair as a brute-force loop over every pair.
//! - Every sample, without and with plates: every surface touching its
//!   image on the `YDUPLICATE` plane is reported, and the list of meeting
//!   pairs is pinned in `tests/data/solid-contacts.txt` (regenerate with
//!   `VOLAR_UPDATE_SNAPSHOTS=1`).

use proptest::prelude::*;
use volar_geom::input::load_avl_bytes;
use volar_geom::overlap::{
    Contact, SolidPair, Witness, solid_contacts, solids_contact, strictly_inside, triangle_contact,
    triangles_contact,
};
use volar_geom::solids::{NamedSolid, SolidKind, case_solids, touching_pairs};
use volar_geom::watertight::check;
use volar_io::stl::Triangle;
use volar_testdata::{runs_dir, workspace_root};

fn cube(o: [f64; 3], s: f64) -> Vec<Triangle> {
    let p = |i: usize| {
        [
            o[0] + s * (i & 1) as f64,
            o[1] + s * ((i >> 1) & 1) as f64,
            o[2] + s * ((i >> 2) & 1) as f64,
        ]
    };
    // Outward quads (corner numbers: bit 0 x, bit 1 y, bit 2 z).
    let quads = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let mut t = Vec::new();
    for [a, b, c, d] in quads {
        t.push(Triangle::new(p(a), p(b), p(c)));
        t.push(Triangle::new(p(a), p(c), p(d)));
    }
    t
}

fn contact(a: &[Triangle], b: &[Triangle]) -> Option<Contact> {
    let c = solids_contact(a, b).map(|c| c.0);
    assert_eq!(c, solids_contact(b, a).map(|c| c.0), "symmetric");
    c
}

#[test]
fn cubes() {
    let unit = cube([0.0; 3], 1.0);
    let w = check(&unit).unwrap();
    assert_eq!(w.volume, 1.0);
    let at = |o: [f64; 3]| cube(o, 1.0);
    assert_eq!(contact(&unit, &at([0.5, 0.0, 0.0])), Some(Contact::Overlap));
    assert_eq!(contact(&unit, &at([0.5, 0.5, 0.5])), Some(Contact::Overlap));
    assert_eq!(contact(&unit, &at([1.0, 0.0, 0.0])), Some(Contact::Touch));
    assert_eq!(contact(&unit, &at([0.0, 0.0, -1.0])), Some(Contact::Touch));
    assert_eq!(contact(&unit, &at([1.0, 1.0, 0.0])), Some(Contact::Touch));
    assert_eq!(contact(&unit, &at([1.0, 1.0, 1.0])), Some(Contact::Touch));
    assert_eq!(contact(&unit, &at([1.0, 0.25, 0.5])), Some(Contact::Touch));
    assert_eq!(contact(&unit, &at([1.5, 0.0, 0.0])), None);
    assert_eq!(contact(&unit, &at([1.0 + 1e-12, 0.0, 0.0])), None);
    assert_eq!(
        contact(&unit, &at([1.0 - 1e-12, 0.0, 0.0])),
        Some(Contact::Overlap)
    );
    // A small cube on a big cube's face, corners inside the face.
    let big = cube([0.0; 3], 2.0);
    assert_eq!(
        contact(&big, &cube([2.0, 0.5, 0.5], 0.5)),
        Some(Contact::Touch)
    );
    // Through it.
    assert_eq!(
        contact(&big, &cube([1.75, 0.5, 0.5], 0.5)),
        Some(Contact::Overlap)
    );
    // Wholly inside: no triangles meet, the corners are inside.
    let inner = cube([0.5, 0.5, 0.5], 0.5);
    assert_eq!(triangles_contact(&big, &inner), None);
    assert_eq!(
        solids_contact(&big, &inner),
        Some((
            Contact::Overlap,
            Witness::Inside {
                of_first: false,
                triangle: 0,
                point: [0.5, 0.5, 0.5]
            }
        ))
    );
    // Inside, touching a face from within: overlap (shared face, inside
    // points).
    assert_eq!(
        contact(&big, &cube([1.0, 0.0, 0.0], 1.0)),
        Some(Contact::Overlap)
    );
    // Shifted along one axis only: faces coincide, no strict crossing,
    // but the overlap's points are inside.
    assert_eq!(
        triangles_contact(&unit, &at([0.5, 0.0, 0.0])).map(|c| c.0),
        Some(Contact::Touch)
    );
    // Winding numbers.
    assert!(strictly_inside([0.5; 3], &unit));
    assert!(!strictly_inside([1.0, 0.5, 0.5], &unit), "on a face");
    assert!(!strictly_inside([1.0, 1.0, 1.0], &unit), "a corner");
    assert!(!strictly_inside([1.5, 0.5, 0.5], &unit));
    assert!(strictly_inside([1.0 - 1e-9, 0.5, 0.5], &unit));
    // Empty lists.
    assert_eq!(contact(&big, &[]), None);
    assert_eq!(contact(&[], &big), None);
    // The pair list.
    let solid = |name: &str, t: Vec<Triangle>| NamedSolid {
        name: name.into(),
        kind: SolidKind::Body { index: 0 },
        triangles: t,
    };
    let solids = [
        solid("a", unit.clone()),
        solid("b", at([1.0, 0.0, 0.0])),
        solid("c", at([0.5, 0.0, 0.0])),
        solid("d", at([5.0, 0.0, 0.0])),
    ];
    let pairs = solid_contacts(&solids);
    let short: Vec<(usize, usize, Contact)> = pairs
        .iter()
        .map(|p| (p.first, p.second, p.contact))
        .collect();
    assert_eq!(
        short,
        [
            (0, 1, Contact::Touch),
            (0, 2, Contact::Overlap),
            (1, 2, Contact::Overlap),
        ]
    );
    for p in &pairs {
        assert_witness(&solids, p);
    }
}

fn assert_witness(solids: &[NamedSolid], p: &SolidPair) {
    let (a, b) = (&solids[p.first].triangles, &solids[p.second].triangles);
    match p.witness {
        Witness::Triangles(i, j) => {
            assert_eq!(triangle_contact(&a[i], &b[j]), Some(p.contact));
        }
        Witness::Inside {
            of_first,
            triangle,
            point,
        } => {
            assert_eq!(p.contact, Contact::Overlap);
            let (own, other) = if of_first { (a, b) } else { (b, a) };
            let t = own[triangle].vertices;
            let g: [f64; 3] = std::array::from_fn(|k| {
                t[0][k] + ((t[1][k] - t[0][k]) + (t[2][k] - t[0][k])) / 3.0
            });
            assert!(t.contains(&point) || g == point);
            assert!(strictly_inside(point, other));
        }
    }
}

#[test]
fn triangles() {
    let t = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| Triangle::new(a, b, c);
    let flat = t([0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [0.0, 4.0, 0.0]);
    // Crossing through the inside.
    let x = t([1.0, 1.0, -1.0], [1.0, 1.0, 1.0], [2.0, 1.0, 1.0]);
    assert_eq!(triangle_contact(&flat, &x), Some(Contact::Overlap));
    // An edge ends on the inside (T-junction).
    let tj = t([1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [2.0, 1.0, 1.0]);
    assert_eq!(triangle_contact(&flat, &tj), Some(Contact::Touch));
    // Crosses the plane through the triangle's edge.
    let e = t([2.0, 0.0, -1.0], [2.0, 0.0, 1.0], [3.0, -1.0, 0.0]);
    assert_eq!(triangle_contact(&flat, &e), Some(Contact::Touch));
    // Crosses the plane outside.
    let out = t([5.0, 5.0, -1.0], [5.0, 5.0, 1.0], [6.0, 5.0, 1.0]);
    assert_eq!(triangle_contact(&flat, &out), None);
    // Coplanar: overlapping, sharing an edge, a corner, crossing edges,
    // apart.
    let z = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        t([a[0], a[1], 0.0], [b[0], b[1], 0.0], [c[0], c[1], 0.0])
    };
    assert_eq!(
        triangle_contact(&flat, &z([1.0, 1.0], [2.0, 1.0], [1.0, 2.0])),
        Some(Contact::Touch)
    );
    assert_eq!(
        triangle_contact(&flat, &z([0.0, 0.0], [4.0, 0.0], [0.0, -4.0])),
        Some(Contact::Touch)
    );
    assert_eq!(
        triangle_contact(&flat, &z([4.0, 0.0], [5.0, 0.0], [5.0, 1.0])),
        Some(Contact::Touch)
    );
    assert_eq!(
        triangle_contact(&flat, &z([-1.0, 1.0], [3.0, -1.0], [3.0, -2.0])),
        Some(Contact::Touch)
    );
    assert_eq!(
        triangle_contact(&flat, &z([5.0, 5.0], [6.0, 5.0], [5.0, 6.0])),
        None
    );
    // Parallel planes apart.
    let up = t([0.0, 0.0, 1.0], [4.0, 0.0, 1.0], [0.0, 4.0, 1.0]);
    assert_eq!(triangle_contact(&flat, &up), None);
}

fn brute(s: &[Triangle], t: &[Triangle]) -> Option<(Contact, (usize, usize))> {
    let mut best: Option<(Contact, (usize, usize))> = None;
    for (i, a) in s.iter().enumerate() {
        for (j, b) in t.iter().enumerate() {
            if let Some(c) = triangle_contact(a, b)
                && best.is_none_or(|(bc, _)| c > bc)
            {
                best = Some((c, (i, j)));
            }
        }
    }
    best
}

fn soup() -> impl Strategy<Value = Vec<Triangle>> {
    let p = prop::array::uniform3(0i8..4).prop_map(|a| a.map(f64::from));
    prop::collection::vec((p.clone(), p.clone(), p), 0..12).prop_map(|v| {
        v.into_iter()
            .map(|(a, b, c)| Triangle::new(a, b, c))
            .collect()
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]
    #[test]
    fn pruned_equals_brute_force_and_symmetric(s in soup(), t in soup()) {
        prop_assert_eq!(triangles_contact(&s, &t), brute(&s, &t));
        for a in &s {
            for b in &t {
                prop_assert_eq!(triangle_contact(a, b), triangle_contact(b, a));
            }
        }
    }
}

#[test]
fn every_sample() {
    let dir = runs_dir();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let mut lines = Vec::new();
    let (mut files, mut touching) = (0, 0);
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let Ok(file) = load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let c = case_solids(&file, &dir, latin1, 16).unwrap();
        files += 1;
        let plates = c.with_plates(&file, &dir, latin1, 0.02, 2).unwrap();
        for (label, cs) in [("", &c), (" plates", &plates)] {
            let pairs = solid_contacts(&cs.solids);
            for tp in touching_pairs(cs, &file) {
                assert!(
                    pairs
                        .iter()
                        .any(|p: &SolidPair| (p.first, p.second) == (tp.parent, tp.image)),
                    "{name}{label}: {tp:?}"
                );
                if label.is_empty() {
                    touching += 1;
                }
            }
            for p in &pairs {
                assert_witness(&cs.solids, p);
                let w = match p.witness {
                    Witness::Triangles(i, j) => format!("triangles {i}, {j}"),
                    Witness::Inside {
                        of_first, triangle, ..
                    } => format!(
                        "a point of triangle {triangle} of the {} inside",
                        if of_first { "first" } else { "second" }
                    ),
                };
                lines.push(format!(
                    "{name}{label}: {:?} \"{}\" \"{}\" ({w})",
                    p.contact, cs.solids[p.first].name, cs.solids[p.second].name
                ));
            }
        }
    }
    assert_eq!(files, 55);
    // 19 surfaces touch their images (T644).
    assert_eq!(touching, 19);
    let text = lines.join("\n") + "\n";
    let path = workspace_root().join("tests/data/solid-contacts.txt");
    if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(text, want, "tests/data/solid-contacts.txt");
}
