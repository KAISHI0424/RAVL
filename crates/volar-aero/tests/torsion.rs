//! T2668: the torsional moment along a surface, by hand: a flat
//! rectangular wing of four unit strips and its image, each strip lifting
//! 2 at its quarter chord. The sign (nose up on either side), the half of
//! the station's own strip, the root, a strip's own moment, and the axis's
//! place along the chord. (Against whole solves: volar-cli's
//! shear_torsion.rs.)

use volar_aero::{References, StripForce, torsion};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::runs_dir;

fn wing(sections: &str) -> Mesh {
    let text = format!(
        "Wing\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.0 0.0 0.0\nSURFACE\nWing\n1 1.0 4 0.0\n\
         YDUPLICATE\n0.0\n{sections}"
    );
    let dir = runs_dir();
    let file = load_avl_bytes(text.as_bytes(), &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    assert_eq!((mesh.surfaces.len(), mesh.strips.len()), (2, 8));
    mesh
}

const FLAT: &str = "SECTION\n0.0 0.0 0.0 1.0 0.0\nSECTION\n0.0 4.0 0.0 1.0 0.0\n";
/// 45 degrees of sweep.
const SWEPT: &str = "SECTION\n0.0 0.0 0.0 1.0 0.0\nSECTION\n4.0 4.0 0.0 1.0 0.0\n";

const REFS: References = References {
    sref: 8.0,
    cref: 1.0,
    bref: 8.0,
};

/// Every strip with this force and moment about its quarter chord.
fn all(cf: [f64; 3], cm: [f64; 3]) -> Vec<StripForce> {
    let v = |a: [f64; 3]| Vec3::new(a[0], a[1], a[2]);
    let one = StripForce {
        cf: v(cf),
        cm_c4: v(cm),
        cm: v([f64::NAN; 3]),
        cnc: f64::NAN,
    };
    vec![one; 8]
}

/// The torsions times Sref Bref, `[right, left]`.
fn at(mesh: &Mesh, strips: &[StripForce], at: f64) -> Vec<Vec<f64>> {
    let t = torsion(mesh, strips, REFS, at);
    assert_eq!(t.len(), 2);
    t.into_iter()
        .map(|t| t.iter().map(|x| x * 64.0).collect())
        .collect()
}

fn near(got: &[f64], want: [f64; 6]) {
    assert_eq!(got.len(), 6);
    for (a, b) in got.iter().zip(want) {
        assert!((a - b).abs() < 1e-13, "{got:?} against {want:?}");
    }
}

#[test]
fn lift_ahead_of_the_axis_twists_the_nose_up_on_both_sides() {
    let mesh = wing(FLAT);
    let lift = all([0.0, 0.0, 2.0], [0.0; 3]);
    // On the quarter chord the lift has no arm.
    for side in at(&mesh, &lift, 0.25) {
        near(&side, [0.0; 6]);
    }
    // Mid chord: each strip twists by 2 * 0.25 = 0.5. The station has the
    // strips further out and half its own; the root all four.
    for side in at(&mesh, &lift, 0.5) {
        near(&side, [2.0, 1.75, 1.25, 0.75, 0.25, 0.0]);
    }
    // An axis ahead of the lift: nose down.
    for side in at(&mesh, &lift, 0.0) {
        near(&side, [-2.0, -1.75, -1.25, -0.75, -0.25, 0.0]);
    }
    // Drag along the chord line has no arm about any point of it.
    for side in at(&mesh, &all([3.0, 0.0, 0.0], [0.0; 3]), 0.7) {
        near(&side, [0.0; 6]);
    }
    // A strip's own pitching moment (nose up about +y) counts whole.
    for side in at(&mesh, &all([0.0; 3], [0.0, 0.1, 0.0]), 0.9) {
        near(&side, [0.4, 0.35, 0.25, 0.15, 0.05, 0.0]);
    }
}

#[test]
fn a_swept_wings_lift_twists_about_its_own_axis() {
    let mesh = wing(SWEPT);
    // On the swept quarter-chord line the lift still has no arm.
    let lift = all([0.0, 0.0, 2.0], [0.0; 3]);
    for side in at(&mesh, &lift, 0.25) {
        near(&side, [0.0; 6]);
    }
    // An axis a quarter chord behind it, along x, is 0.25 / sqrt 2 away.
    let c = 0.5 / 2f64.sqrt();
    for side in at(&mesh, &lift, 0.5) {
        near(&side, [4.0, 3.5, 2.5, 1.5, 0.5, 0.0].map(|n| n * c));
    }
    // Linear in the axis's place and in the load.
    let (a, b) = (at(&mesh, &lift, -1.0), at(&mesh, &lift, 1.5));
    let twice = at(&mesh, &all([0.0, 0.0, 4.0], [0.0; 3]), 0.25 + 1.25);
    for side in 0..2 {
        for k in 0..6 {
            assert!((a[side][k] + b[side][k]).abs() < 1e-13);
            assert!((twice[side][k] - 2.0 * b[side][k]).abs() < 1e-13);
        }
    }
}

#[test]
fn one_force_per_strip_or_a_panic() {
    let mesh = wing(FLAT);
    let few = all([0.0; 3], [0.0; 3])[..7].to_vec();
    assert!(std::panic::catch_unwind(|| torsion(&mesh, &few, REFS, 0.25)).is_err());
}
