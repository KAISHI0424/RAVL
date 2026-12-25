//! T1013: the mode animation from a run file (`mode_animation`): for plane
//! and b737 case 1 the modes, infos and frames equal the chain of T846
//! (MODE's 10-iteration trim, `sys_inputs`, `sysmat`, `eigenmodes`) plus
//! `session_frames` bit for bit; a trim that fails gives T863's error; a
//! missing case and a missing run file are refused with exact messages.

mod common;

use common::load_case;
use volar_aero::{
    AnimationError, AxisOptions, MODE_ITERATIONS, Session, TrimError, TrimLimit, case_constraints,
    mode_animation, sys_inputs,
};
use volar_dyn::animation::session_frames;
use volar_dyn::eigen::eigenmodes;
use volar_dyn::modemenu::ModeSession;
use volar_dyn::names::mode_infos;
use volar_dyn::sysmat::{ip, sysmat};
use volar_geom::mesh::Mesh;
use volar_io::case::{RunFile, load};
use volar_io::mass::read_mass_file;
use volar_testdata::{runs_dir, workspace_root};

#[test]
fn equals_the_mode_chain() {
    for name in ["plane", "b737"] {
        let (case, mesh) = load_case(name);
        let RunFile::Read { tables, .. } = &case.run else {
            panic!("{name} has a run file");
        };
        let unitl = read_mass_file(&runs_dir().join(format!("{name}.mass")))
            .unwrap()
            .length_unit
            .value;
        let ms = ModeSession::default();
        let got = mode_animation(
            &mut Session::new(),
            &case.avl,
            &mesh,
            &case.run,
            (0, &[]),
            unitl,
            &ms,
        )
        .unwrap();

        let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
        let trimmed = Session::new()
            .exec(
                &case.avl,
                &mesh,
                &run,
                &vec![0.0; mesh.n_designs],
                MODE_ITERATIONS,
                AxisOptions::default(),
            )
            .unwrap();
        let inp = sys_inputs(&case.avl, &mesh, tables.parval[0], unitl, &trimmed.solution);
        let a = sysmat(&inp).unwrap().a;
        let vee = inp.parval[ip::VEE];
        let modes = eigenmodes(&a, vee, inp.bref, inp.unitl).unwrap();
        assert!(modes.len() >= 8, "{name}");
        assert_eq!(got.modes, modes, "{name}");
        assert_eq!(got.infos, mode_infos(&modes, vee), "{name}");
        assert_eq!(
            got.frames,
            session_frames(&ms, &modes, &inp.parval, inp.bref, inp.unitl).unwrap(),
            "{name}"
        );
        assert_eq!(got.frames.len(), modes.len());
        assert!(got.frames.iter().all(|f| f.len() == 201));
    }
}

#[test]
fn refusals() {
    let dir = workspace_root().join("tests/data/modefail");
    let case = load(&dir.join("fail.avl")).unwrap();
    let mesh = Mesh::from_avl(&case.avl, &dir, false).unwrap();
    let unitl = read_mass_file(&dir.join("fail.mass"))
        .unwrap()
        .length_unit
        .value;
    let ms = ModeSession::default();
    let mut session = Session::new();
    // Case 1 trims; case 2 (CL 60) breaks the alpha limit, as in T863.
    let first = mode_animation(
        &mut session,
        &case.avl,
        &mesh,
        &case.run,
        (0, &[]),
        unitl,
        &ms,
    )
    .unwrap();
    assert_eq!(first.modes.len(), 8);
    let err = mode_animation(
        &mut session,
        &case.avl,
        &mesh,
        &case.run,
        (1, &[]),
        unitl,
        &ms,
    )
    .unwrap_err();
    let AnimationError::Trim(TrimError::TooLarge { limit, .. }) = &err else {
        panic!("{err:?}");
    };
    assert_eq!(*limit, TrimLimit::Alpha);
    assert!(
        err.to_string()
            .starts_with("Cannot trim.  Alpha too large."),
        "{err}"
    );

    let err = mode_animation(
        &mut session,
        &case.avl,
        &mesh,
        &case.run,
        (2, &[]),
        unitl,
        &ms,
    )
    .unwrap_err();
    assert_eq!(err.to_string(), "run case 3 does not exist (2 read)");

    let err = mode_animation(
        &mut session,
        &case.avl,
        &mesh,
        &RunFile::Missing,
        (0, &[]),
        unitl,
        &ms,
    )
    .unwrap_err();
    assert_eq!(err, AnimationError::NoRunFile);
    assert_eq!(
        err.to_string(),
        "no run file was read: the mode animation needs a run case"
    );

    let mut bad = ModeSession::default();
    bad.time.settings.dt_frame = 0.0;
    let err = mode_animation(
        &mut Session::new(),
        &case.avl,
        &mesh,
        &case.run,
        (0, &[]),
        unitl,
        &bad,
    )
    .unwrap_err();
    assert!(matches!(err, AnimationError::Frames(_)), "{err:?}");
}
