//! T871: the root locus over the CG position. Each row moves plane's run
//! case 1 reference point (OPER's `RE` menu `X`, which also resets the
//! bodies' setup), trims it again in a fresh session and builds SYSMAT's
//! system from that trim (`ravl_dyn::inputs_locus`). Checked:
//!
//! 1. the row at the run case's own CG matches AVL's `eig.txt` for that
//!    run case to 1e-6 of each eigenvalue's size (T846's check), and each
//!    row's eigenvalues are `eigenvalues` of its own system bit for bit;
//! 2. every row is trimmed (CL and Cm within 1e-10 of their targets);
//! 3. the short period's natural frequency falls as the CG moves aft while
//!    the CG is ahead of the neutral point (AVL's `XNP` at the own CG);
//! 4. ahead of the neutral point no longitudinal eigenvalue is real and
//!    positive; a CG behind it gives one (static instability, the short
//!    period's pair splits into two real roots).

mod common;

use common::load_case;
use ravl_aero::{
    AxisOptions, Session, TRIM_ITERATIONS, Trimmed, case_constraints, references, stability_rates,
    stability_summary, vinfab,
};
use ravl_dyn::eigen::{eigenmodes, eigenvalues};
use ravl_dyn::locus::inputs_locus;
use ravl_dyn::names::{ModeName, mode_infos};
use ravl_dyn::sysmat::{SysInputs, ip, sysmat};
use ravl_geom::apparent::apparent_mass;
use ravl_io::case::RunFile;
use ravl_io::mass::read_mass_file;
use ravl_testdata::{outputs_dir, parse_eig, runs_dir};

const NAME: &str = "plane";

/// SYSMAT's inputs from a trim of run case 1 with the CG at `xcg`.
fn inputs(xcg: f64, trimmed: &Trimmed) -> SysInputs {
    let (case, mesh) = load_case(NAME);
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("{NAME} has a .run file");
    };
    let mass = read_mass_file(&runs_dir().join(format!("{NAME}.mass"))).unwrap();
    let unitl = mass.length_unit.value;
    let app = apparent_mass(&mesh, unitl);
    let refs = references(&case.avl.header);
    let t = &trimmed.solution.totals;
    let f = &trimmed.solution.flow;
    let v = |x: ravl_geom::Vec3| [x.x, x.y, x.z];
    let mut parval = tables.parval[0];
    parval[ip::XCG] = xcg;
    SysInputs {
        parval,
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
    }
}

/// Run case 1 trimmed in a fresh session with the reference point at
/// `xcg` (Y and Z as the run case's).
fn trim_at(xcg: f64) -> Trimmed {
    let (case, mesh) = load_case(NAME);
    let mut run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let mut session = Session::new();
    let xyz = [xcg, run.xyz_ref[1], run.xyz_ref[2]];
    session.set_reference(&mut run, xyz);
    let deldes = vec![0.0; mesh.n_designs];
    session
        .exec(
            &case.avl,
            &mesh,
            &run,
            &deldes,
            TRIM_ITERATIONS,
            AxisOptions::default(),
        )
        .unwrap_or_else(|e| panic!("CG {xcg}: {e}"))
}

/// AVL's `XNP` of a trim.
fn neutral_point(trimmed: &Trimmed) -> f64 {
    let (case, _) = load_case(NAME);
    let p = &trimmed.point;
    let rates = stability_rates(p.wrot, p.alpha, AxisOptions::default().dir());
    let fs = vinfab(p.alpha, p.beta);
    stability_summary(
        &trimmed.solution.totals,
        &fs,
        &rates,
        p.alpha,
        p.xyz_ref[0],
        references(&case.avl.header),
    )
    .neutral_point
    .unwrap()
}

/// The CG positions: the run case's own and three steps of `dx` on each
/// side, plus `extra`.
fn positions(x0: f64, dx: f64, extra: &[f64]) -> Vec<f64> {
    let mut xs: Vec<f64> = (-3..=3).map(|k| x0 + f64::from(k) * dx).collect();
    xs.extend_from_slice(extra);
    xs.sort_by(f64::total_cmp);
    xs
}

/// The short period's natural frequency of a system, when it oscillates.
fn short_period(inp: &SysInputs) -> Option<f64> {
    let a = sysmat(inp).unwrap().a;
    let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
    mode_infos(&modes, inp.parval[ip::VEE])
        .into_iter()
        .zip(&modes)
        .find(|(m, mode)| m.name == ModeName::ShortPeriod && mode.value.im != 0.0)
        .map(|(m, _)| m.natural_frequency)
}

/// Whether a system has a longitudinal mode (short period or phugoid by
/// `mode_infos`) that is real and grows.
fn longitudinal_divergence(inp: &SysInputs) -> bool {
    let a = sysmat(inp).unwrap().a;
    let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
    mode_infos(&modes, inp.parval[ip::VEE])
        .into_iter()
        .zip(&modes)
        .any(|(m, mode)| {
            matches!(m.name, ModeName::ShortPeriod | ModeName::Phugoid)
                && mode.value.im == 0.0
                && mode.value.re > 0.0
        })
}

#[test]
fn cg_locus_of_plane() {
    let (case, _) = load_case(NAME);
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("{NAME} has a .run file");
    };
    let x0 = tables.parval[0][ip::XCG];
    let own = trim_at(x0);
    let xnp = neutral_point(&own);
    let cref = references(&case.avl.header).cref;
    eprintln!("x0 {x0}, xnp {xnp}, cref {cref}");
    // Seven rows ahead of the neutral point, then two behind it.
    let dx = (xnp - x0) / 8.0;
    let xs = positions(x0, dx, &[xnp + 0.05 * cref, xnp + 0.1 * cref]);
    let trims: Vec<Trimmed> = xs.iter().map(|&x| trim_at(x)).collect();
    let rows: Vec<(f64, SysInputs)> = xs
        .iter()
        .zip(&trims)
        .map(|(&x, t)| (x, inputs(x, t)))
        .collect();
    let locus = inputs_locus(&rows).unwrap();
    assert_eq!(locus.len(), xs.len());

    // 2. Every row is trimmed.
    for (x, t) in xs.iter().zip(&trims) {
        let l = &t.solution.totals.loads;
        let cl = tables.parval[0][ip::CL];
        assert!((l.cl - cl).abs() <= 1e-10, "CG {x}: CL {}", l.cl);
        assert!(l.cm.y.abs() <= 1e-10, "CG {x}: Cm {}", l.cm.y);
    }

    // 1. Each row holds its own system's eigenvalues bit for bit, and the
    // own-CG row matches eig.txt.
    for (row, (x, inp)) in locus.iter().zip(&rows) {
        let a = sysmat(inp).unwrap().a;
        let mut want = eigenvalues(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
        let mut got: Vec<_> = row.eigenvalues.iter().flatten().copied().collect();
        let key = |e: &ravl_dyn::eigen::Eigenvalue| (e.re.to_bits(), e.im.to_bits());
        want.sort_by_key(key);
        got.sort_by_key(key);
        assert_eq!(got, want, "CG {x}");
    }
    let k0 = xs.iter().position(|&x| x == x0).unwrap();
    let eig_text = std::fs::read_to_string(outputs_dir().join(NAME).join("eig.txt")).unwrap();
    let avl: Vec<_> = parse_eig(&eig_text)
        .unwrap()
        .into_iter()
        .filter(|e| e.run_case == 1)
        .collect();
    let got: Vec<_> = locus[k0].eigenvalues.iter().flatten().copied().collect();
    assert_eq!(got.len(), avl.len());
    for w in &avl {
        let size = w.re.hypot(w.im);
        let d = got
            .iter()
            .map(|g| (g.re - w.re).hypot(g.im - w.im))
            .fold(f64::INFINITY, f64::min);
        assert!(d <= 1e-6 * size, "AVL {w:?}: nearest is {d:e} away");
    }

    // 3. and 4.
    let ahead: Vec<usize> = (0..xs.len()).filter(|&k| xs[k] < xnp).collect();
    assert_eq!(ahead.len(), 7);
    let freqs: Vec<f64> = ahead
        .iter()
        .map(|&k| short_period(&rows[k].1).expect("an oscillating short period"))
        .collect();
    eprintln!("short-period frequencies {freqs:?}");
    for w in freqs.windows(2) {
        assert!(w[1] < w[0], "{freqs:?}");
    }
    for k in 0..xs.len() {
        let behind = xs[k] > xnp;
        assert_eq!(
            longitudinal_divergence(&rows[k].1),
            behind,
            "CG {}: {:?}",
            xs[k],
            locus[k]
        );
    }
}
