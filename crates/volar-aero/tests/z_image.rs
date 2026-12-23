//! T362: the force harness on the samples that model the ground: a z
//! symmetry plane (`IZSYM = 1`: `hers-zsym05` at `Zsym = -0.25`; `h0`, the
//! other one, has an untwisted wing at zero incidence, so every total of
//! its run case is zero and shows nothing), a second wing written as an image (`hers-zimg05`) and a
//! paneled ground plane (`hers-gp10`). Run case 1 of each, solved from the
//! sample's files alone, gives AVL's FT output to `TOL` of the case's
//! largest total; and each case's ground model matters: without it (the
//! plane turned off, the image or ground surfaces left out) some total
//! moves by more than 1e3 times `TOL`, so the check would see it lost.

mod common;

use common::{DTR, N_STATE, ft_values, printed};
use volar_aero::{AxisOptions, operating_point, solve};
use volar_geom::mesh::Mesh;
use volar_io::case::{Case, load};
use volar_testdata::{reference_case, runs_dir};

/// Totals against AVL's FT, as a part of the case's largest total.
const TOL: f64 = 1e-6;

/// How each sample's ground is modelled, and the surfaces that model it.
enum Ground {
    Plane,
    Surfaces(&'static [&'static str]),
}

const CASES: [(&str, Ground); 3] = [
    ("hers-zsym05", Ground::Plane),
    ("hers-zimg05", Ground::Surfaces(&["Wing Image"])),
    (
        "hers-gp10",
        Ground::Surfaces(&[
            "GND Plane1 z=-0.25",
            "GND Plane2 z=-0.25",
            "GND Plane3 z=-0.25",
        ]),
    ),
];

fn mesh_of(case: &Case, name: &str) -> Mesh {
    let path = runs_dir().join(format!("{name}.avl"));
    let latin1 = volar_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    Mesh::from_avl(&case.avl, &runs_dir(), latin1).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The largest difference of the totals (FT after the state lines) from
/// AVL's, as a part of AVL's largest total.
fn error(name: &str, case: &Case) -> f64 {
    let mesh = mesh_of(case, name);
    let p = operating_point(
        &case.run,
        &case.avl.header,
        mesh.n_controls,
        0,
        AxisOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{name}: {e}"));
    let sol = solve(&case.avl, &mesh, &p, &vec![0.0; mesh.n_designs])
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    let ft = &reference_case(name).unwrap().forces[0];
    let want = printed(ft, name);
    let got = ft_values(case, &p, &sol);
    // The state is the run case's: alpha in degrees as printed.
    assert!(
        (got[6] - want[6]).abs() <= 1e-12 * DTR.recip(),
        "{name}: alpha"
    );
    let peak = want[N_STATE..].iter().fold(0.0f64, |m, v| m.max(v.abs()));
    got[N_STATE..]
        .iter()
        .zip(&want[N_STATE..])
        .fold(0.0f64, |m, (g, w)| m.max((g - w).abs()))
        / peak
}

#[test]
fn the_ground_samples_give_avls_totals() {
    for (name, ground) in &CASES {
        let path = runs_dir().join(format!("{name}.avl"));
        let case = load(&path).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        match ground {
            Ground::Plane => assert_eq!(case.avl.header.izsym, 1, "{name}"),
            Ground::Surfaces(_) => assert_eq!(case.avl.header.izsym, 0, "{name}"),
        }
        let err = error(name, &case);
        eprintln!("{name}: {err:e}");
        assert!(err <= TOL, "{name}: {err:e}");

        // The same case without its ground model.
        let mut bare = case.clone();
        match ground {
            Ground::Plane => bare.avl.header.izsym = 0,
            Ground::Surfaces(names) => {
                let before = bare.avl.surfaces.len();
                bare.avl
                    .surfaces
                    .retain(|s| !names.contains(&s.name.as_str()));
                assert_eq!(bare.avl.surfaces.len(), before - names.len(), "{name}");
            }
        }
        let lost = error(name, &bare);
        eprintln!("{name} without its ground: {lost:e}");
        assert!(lost > 1e3 * TOL, "{name}: {lost:e}");
    }
}
