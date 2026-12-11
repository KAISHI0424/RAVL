//! T863: MODE's `N` on a run case whose trim fails, against a recorded
//! AVL session (`tests/data/modefail`): case 1 trims in 3 steps; case 2
//! (CL 60) starts from case 1's state, its first step breaks the alpha
//! limit, and MODE still builds SYSMAT's system at the state EXEC left and
//! prints its eigenmodes. RAVL's session stops the same way, and the
//! eigenvalues at the state its error carries equal AVL's printed ones
//! (to their printed digits), which are case 1's again.

mod common;

use ravl_aero::{AxisOptions, Session, TrimError, TrimLimit, case_constraints, references, solve};
use ravl_dyn::eigen::{Eigenvalue, eigenvalues};
use ravl_dyn::sysmat::{SysInputs, ip, sysmat};
use ravl_geom::apparent::apparent_mass;
use ravl_geom::mesh::Mesh;
use ravl_io::case::{RunFile, load};
use ravl_io::mass::read_mass_file;
use ravl_testdata::workspace_root;

/// MODE's `EXEC` iterations (`NITER = 10` in MODE's `N` command).
const MODE_ITERATIONS: usize = 10;

/// The eigenvalues of each `Run case` listing in the log, in order.
fn logged_modes(log: &str) -> Vec<Vec<Eigenvalue>> {
    let mut out: Vec<Vec<Eigenvalue>> = Vec::new();
    for l in log.lines() {
        if l.starts_with(" Run case ") {
            out.push(Vec::new());
        } else if let Some(rest) = l.strip_prefix("  mode") {
            let v: Vec<f64> = rest
                .split(':')
                .nth(1)
                .unwrap()
                .split_whitespace()
                .map(|t| t.parse().unwrap())
                .collect();
            out.last_mut()
                .unwrap()
                .push(Eigenvalue { re: v[0], im: v[1] });
        }
    }
    out
}

/// Half a unit of the last digit `G14.6` prints of `v`.
fn half_unit(v: f64) -> f64 {
    if v == 0.0 {
        5e-6
    } else {
        5e-6 * 10f64.powf(v.abs().log10().floor() + 1.0)
    }
}

#[test]
fn mode_lists_the_state_exec_left() {
    let dir = workspace_root().join("tests/data/modefail");
    let log = std::fs::read_to_string(dir.join("fail.log"))
        .unwrap()
        .replace("\r\n", "\n");
    let listed = logged_modes(&log);
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].len(), 8);
    // AVL prints case 1's modes again for case 2.
    assert_eq!(listed[0], listed[1]);
    assert!(log.contains(" Cannot trim.  Alpha too large.  a =   590.36021186297535"));

    let path = dir.join("fail.avl");
    let case = load(&path).unwrap();
    let mesh = Mesh::from_avl(&case.avl, &dir, false).unwrap();
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("fail.run is read");
    };
    assert_eq!(tables.nrun, 2);
    let mass = read_mass_file(&dir.join("fail.mass")).unwrap();
    let unitl = mass.length_unit.value;
    let app = apparent_mass(&mesh, unitl);
    let refs = references(&case.avl.header);

    let mut session = Session::new();
    let mut exec = |ir: usize| {
        let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, ir).unwrap();
        session.exec(
            &case.avl,
            &mesh,
            &run,
            &[],
            MODE_ITERATIONS,
            AxisOptions::default(),
        )
    };
    let first = exec(0).unwrap();
    assert_eq!(first.steps.len(), 3);
    let Err(TrimError::TooLarge {
        steps,
        limit,
        value,
        point,
    }) = exec(1)
    else {
        panic!("case 2 breaks the alpha limit");
    };
    assert_eq!((steps.len(), limit), (1, TrimLimit::Alpha));
    assert!(
        (value - 590.360_211_862_975_4).abs() <= 1e-10 * value,
        "{value}"
    );
    // The state EXEC left is case 1's trimmed state.
    assert_eq!(point.alpha, first.point.alpha);
    assert_eq!(point.delcon, first.point.delcon);

    for (ir, p) in [(0, &first.point), (1, &*point)] {
        let sol = solve(&case.avl, &mesh, p, &[]).unwrap();
        let t = &sol.totals;
        let f = &sol.flow;
        let v = |x: ravl_geom::Vec3| [x.x, x.y, x.z];
        let inp = SysInputs {
            parval: tables.parval[ir],
            unitl,
            sref: refs.sref,
            cref: refs.cref,
            bref: refs.bref,
            amass: app.mass,
            ainer: app.inertia,
            vinf: v(f.vinf),
            wrot: v(f.wrot),
            cftot: v(t.loads.cf),
            cmtot: v(t.loads.cm),
            cftot_u: std::array::from_fn(|k| v(t.derivs.u[k].cf)),
            cmtot_u: std::array::from_fn(|k| v(t.derivs.u[k].cm)),
            cftot_d: t.derivs.d.iter().map(|d| v(d.cf)).collect(),
            cmtot_d: t.derivs.d.iter().map(|d| v(d.cm)).collect(),
        };
        let a = sysmat(&inp).unwrap().a;
        let got = eigenvalues(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
        assert_eq!(got.len(), listed[ir].len(), "case {}", ir + 1);
        for w in &listed[ir] {
            let near = got
                .iter()
                .min_by(|x, y| {
                    let d = |e: &&Eigenvalue| (e.re - w.re).hypot(e.im - w.im);
                    d(x).total_cmp(&d(y))
                })
                .unwrap();
            assert!(
                (near.re - w.re).abs() <= half_unit(w.re)
                    && (near.im - w.im).abs() <= half_unit(w.im),
                "case {}: {near:?} vs AVL {w:?}",
                ir + 1
            );
        }
    }
}
