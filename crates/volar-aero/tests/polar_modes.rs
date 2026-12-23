//! T1091: MODE's system of a state trimmed with section polars. plane's
//! run case 1 trimmed through `trim_with_polar_setup` and handed to
//! `sys_inputs` (its solution carries the polars' derivatives):
//! - sections without polars give the plain trim and SYSMAT's system bit
//!   for bit;
//! - a section cm falling with cl (cm = -0.03 - 0.05 cl, no drag) moves
//!   the short-period eigenvalue by more than 1 % of its frequency;
//! - at the polar-trimmed state the solution's dCm/dalpha (what SYSMAT
//!   reads) equals central differences of polar solves to 1e-6.

mod common;

use common::load_case;
use volar_aero::polar::{PolarSetup, SpanPolars, solve_with_polar_setup, trim_with_polar_setup};
use volar_aero::{
    AxisOptions, OperatingPoint, Prepared, Session, TRIM_ITERATIONS, TrimOptions, case_constraints,
    sys_inputs,
};
use volar_dyn::eigen::{Mode, eigenmodes};
use volar_dyn::names::{ModeName, mode_infos};
use volar_dyn::sysmat::{ip, sysmat};
use volar_geom::Vec3;
use volar_io::case::RunFile;
use volar_io::mass::read_mass_file;
use volar_io::polar::read_polar_csv;
use volar_testdata::runs_dir;

fn short_period(modes: &[Mode], vee: f64) -> (f64, f64) {
    let infos = mode_infos(modes, vee);
    let k = (0..modes.len())
        .filter(|&k| infos[k].name == ModeName::ShortPeriod && modes[k].value.im >= 0.0)
        .max_by(|&a, &b| modes[a].value.im.total_cmp(&modes[b].value.im))
        .expect("a short period");
    (modes[k].value.re, modes[k].value.im)
}

#[test]
fn polar_trim_feeds_mode() {
    let (case, mesh) = load_case("plane");
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("plane has a .run file");
    };
    let parval = tables.parval[0];
    let unitl = read_mass_file(&runs_dir().join("plane.mass"))
        .unwrap()
        .length_unit
        .value;
    let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let axes = AxisOptions::default();
    let deldes = vec![0.0; mesh.n_designs];
    let plain = Session::new()
        .exec(&case.avl, &mesh, &run, &deldes, TRIM_ITERATIONS, axes)
        .unwrap();
    let p = Prepared::new(&case.avl, &mesh, run.mach, run.xyz_ref, run.xyz_ref).unwrap();
    let start = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0; mesh.n_controls],
        mach: run.mach,
        xyz_ref: run.xyz_ref,
        cdref: run.cdref,
    };
    let re = vec![1e6; mesh.strips.len()];
    let trim = |polars: &SpanPolars| {
        let setup = PolarSetup::new(polars, &case.avl).unwrap();
        let (t, _) = trim_with_polar_setup(
            &p,
            &case.avl,
            &mesh,
            &run.icon,
            &run.conval,
            &start,
            &deldes,
            TRIM_ITERATIONS,
            axes,
            TrimOptions::default(),
            &setup,
            &re,
        )
        .unwrap();
        t
    };
    let vee = parval[ip::VEE];
    let modes_of = |sol: &volar_aero::Solution| {
        let inputs = sys_inputs(&case.avl, &mesh, parval, unitl, sol);
        let ss = sysmat(&inputs).unwrap();
        (
            ss.clone(),
            eigenmodes(&ss.a, vee, inputs.bref, inputs.unitl).unwrap(),
        )
    };

    // Sections without polars: the plain trim and system, bit for bit.
    let table = read_polar_csv(
        "re,mach,alpha,cl,cd,cm\n\
         1e5,0,-10,-1.0,0.0,0.02\n1e5,0,15,1.6,0.0,-0.11\n\
         1e7,0,-10,-1.0,0.0,0.02\n1e7,0,15,1.6,0.0,-0.11\n",
    )
    .unwrap();
    let empty = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![table.clone()],
        sections: case
            .avl
            .surfaces
            .iter()
            .map(|s| vec![None; s.sections.len()])
            .collect(),
    };
    let t0 = trim(&empty);
    assert_eq!(t0, plain);
    let (ss0, modes0) = modes_of(&t0.solution);
    assert_eq!(ss0, modes_of(&plain.solution).0);

    // cm = -0.03 - 0.05 cl (no drag) on every section.
    let all = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        sections: case
            .avl
            .surfaces
            .iter()
            .map(|s| vec![Some(0); s.sections.len()])
            .collect(),
        ..empty
    };
    let t1 = trim(&all);
    let (_, modes1) = modes_of(&t1.solution);
    let (sp0, sp1) = (short_period(&modes0, vee), short_period(&modes1, vee));
    eprintln!("short period {sp0:?} -> {sp1:?}");
    assert!(
        (sp1.0 - sp0.0).abs() + (sp1.1 - sp0.1).abs() > 1e-2 * sp0.1.abs(),
        "{sp0:?} vs {sp1:?}"
    );

    // dCm/dalpha at the polar-trimmed state against central differences.
    let setup = PolarSetup::new(&all, &case.avl).unwrap();
    let at = |a: f64| {
        let mut pt = t1.point.clone();
        pt.alpha = a;
        solve_with_polar_setup(&p, &case.avl, &mesh, &pt, &deldes, Some(&setup), &re).unwrap()
    };
    let alpha = t1.point.alpha;
    let s = at(alpha);
    assert_eq!(s, t1.solution, "the trimmed solution");
    let dv = [-alpha.sin(), 0.0, alpha.cos()];
    let got: f64 = (0..3).map(|n| s.totals.derivs.u[n].cm.y * dv[n]).sum();
    let h = 1e-5;
    let fd = (at(alpha + h).totals.loads.cm.y - at(alpha - h).totals.loads.cm.y) / (2.0 * h);
    assert!((got - fd).abs() <= 1e-6 * fd.abs(), "{got} vs {fd}");
}
