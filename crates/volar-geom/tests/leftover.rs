//! T2786: what AVL's control and design arrays keep of the configurations
//! read before (`volar_geom::leftover::ControlArrays`).
//!
//! - A fresh AVL: every sample keeps the mesh `Mesh::from_avl` makes, bit
//!   for bit, and reading it again (after other design changes too) as well
//!   once the changes are zero.
//! - `a.avl` then `b.avl` of `tests/data/secondload`: the elevator turns the
//!   wing with a's flap data, the stab with its own.
//! - Every ordered pair of samples with controls: each vortex's gain is the
//!   new model's where its surface was built after the control's
//!   declaration, else the first model's at that vortex number (zero past
//!   its last), and the derivatives of the normals follow the gains.
//! - Design changes made before the `LOAD` turn the new normals, and only
//!   once.

use std::path::Path;

use volar_geom::Vec3;
use volar_geom::input::control_counts;
use volar_geom::leftover::ControlArrays;
use volar_geom::mesh::Mesh;
use volar_geom::strips::avl_surfaces;
use volar_io::avl::{AvlFile, parse_avl};
use volar_testdata::{runs_dir, workspace_root};

fn model(dir: &Path, name: &str) -> (AvlFile, Mesh) {
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let text = volar_io::text::decode(&bytes);
    let file = parse_avl(&text.text).unwrap_or_else(|e| panic!("{name}: {e}"));
    let mesh = Mesh::from_avl(&file, dir, text.latin1).unwrap_or_else(|e| panic!("{name}: {e}"));
    (file, mesh)
}

/// Every number the same: written out, for d81's aft nodes hold NaN.
fn same(a: &Mesh, b: &Mesh) -> bool {
    format!("{a:?}") == format!("{b:?}")
}

const SAMPLES: [&str; 8] = [
    "plane.avl",
    "bd.avl",
    "supra.avl",
    "vanilla.avl",
    "testdes.avl",
    "allegro.avl",
    "d81.avl",
    "b737.avl",
];

#[test]
fn a_fresh_avl_and_the_same_model_again() {
    let runs = runs_dir();
    for name in SAMPLES {
        let (file, fresh) = model(&runs, name);
        let mut arrays = ControlArrays::default();
        let mut mesh = fresh.clone();
        arrays.read(&file, &mut mesh, &[]);
        assert!(same(&mesh, &fresh), "{name}");
        let mut again = fresh.clone();
        let changes = vec![1.5; fresh.n_designs];
        arrays.read(&file, &mut again, &changes);
        let unchanged = fresh.n_designs == 0;
        assert_eq!(same(&again, &fresh), unchanged, "{name}, changed");
        let mut third = fresh.clone();
        arrays.read(&file, &mut third, &vec![0.0; fresh.n_designs]);
        assert!(same(&third, &fresh), "{name}, back");
    }
}

#[test]
fn the_elevator_turns_the_first_models_flap() {
    let dir = workspace_root().join("tests/data/secondload");
    let (fa, mut a) = model(&dir, "a.avl");
    let (fb, fresh) = model(&dir, "b.avl");
    let mut b = fresh.clone();
    let mut arrays = ControlArrays::default();
    arrays.read(&fa, &mut a, &[]);
    arrays.read(&fb, &mut b, &[]);
    let wing = b.surface_vortices(1).end;
    let mut turned = 0;
    for i in 0..b.vortices.len() {
        let (got, first, own) = (&b.vortices[i], &a.vortices[i], &fresh.vortices[i]);
        let want = if i < wing { first } else { own };
        assert_eq!(got.control_gain, want.control_gain, "vortex {i}");
        // Same wing in both files: the same turned normals.
        assert_eq!(got.normal_control_d, want.normal_control_d, "vortex {i}");
        assert_eq!(got.normal_vortex_d, want.normal_vortex_d, "vortex {i}");
        assert_eq!(got.normal_control, own.normal_control, "vortex {i}");
        turned += usize::from(i < wing && got.control_gain[0] != 0.0);
    }
    assert!(turned > 0);
}

#[test]
fn every_pair_of_samples() {
    let runs = runs_dir();
    let models: Vec<_> = SAMPLES.iter().map(|n| (n, model(&runs, n))).collect();
    let mut kept_somewhere = 0;
    for (n1, (f1, m1)) in &models {
        for (n2, (f2, fresh)) in &models {
            let mut arrays = ControlArrays::default();
            arrays.read(f1, &mut m1.clone(), &[]);
            let mut mesh = fresh.clone();
            arrays.read(f2, &mut mesh, &vec![0.0; m1.n_designs]);
            let counts = control_counts(f2);
            let surfaces = avl_surfaces(f2);
            for (j, s) in mesh.strips.iter().enumerate() {
                let set = counts[surfaces[s.surface].surface];
                for i in s.first_vortex..s.first_vortex + s.n_vortices {
                    let v = &mesh.vortices[i];
                    for n in 0..mesh.n_controls {
                        let own = fresh.vortices[i].control_gain[n];
                        let old = m1.vortices.get(i).and_then(|v| v.control_gain.get(n));
                        let want = if n < set {
                            own
                        } else {
                            old.copied().unwrap_or(0.0)
                        };
                        assert_eq!(v.control_gain[n], want, "{n1}, {n2}: vortex {i}, {n}");
                        if n < set {
                            assert_eq!(
                                v.normal_control_d[n],
                                fresh.vortices[i].normal_control_d[n]
                            );
                        } else {
                            kept_somewhere += usize::from(want != 0.0);
                            let hinge = m1.strips.get(j).and_then(|s| s.hinges.get(n));
                            // A normal along the hinge does not turn.
                            let still = want == 0.0
                                || hinge
                                    .is_none_or(|h| h.axis.cross(v.normal_control) == Vec3::ZERO);
                            assert_eq!(
                                v.normal_control_d[n] == Vec3::ZERO,
                                still,
                                "{n1}, {n2}: vortex {i}, {n}"
                            );
                        }
                    }
                }
            }
            // Nothing else of the mesh moves.
            assert_eq!(mesh.surfaces, fresh.surfaces);
            assert_eq!(mesh.bodies, fresh.bodies);
        }
    }
    assert!(kept_somewhere > 100, "{kept_somewhere}");
}

#[test]
fn design_changes_before_the_load() {
    let runs = runs_dir();
    let (file, fresh) = model(&runs, "testdes.avl");
    let mut arrays = ControlArrays::default();
    arrays.read(&file, &mut fresh.clone(), &[]);
    let changes = [2.0, -1.0, 0.5, 0.0, 3.0];
    let mut mesh = fresh.clone();
    arrays.read(&file, &mut mesh, &changes);
    let mut want = fresh.clone();
    want.set_design_deflections(&changes);
    assert!(mesh == want && mesh != fresh);
    // A model without design variables: nothing to turn, and the changes
    // stay for the numbers it does not have (VARINI clears its own only).
    let (plain, p) = model(&runs, "plane.avl");
    let mut after = p.clone();
    arrays.read(&plain, &mut after, &changes);
    assert!(after == p);
    let mut back = fresh.clone();
    arrays.read(&file, &mut back, &[]);
    assert!(back == want);
    let mut last = fresh.clone();
    arrays.read(&file, &mut last, &[0.0; 5]);
    assert!(last == fresh);
}
