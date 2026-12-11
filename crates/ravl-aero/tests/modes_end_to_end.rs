//! T846: eigenvalues end to end from RAVL's own pieces. Each sample with a
//! mass file is run as the reference session ran it (OPER's `X` for run
//! cases 1, 2, ... in order, then MODE's `N` for all cases: `EXEC` with 10
//! iterations each, every case starting from the state the previous one
//! left); SYSMAT is fed RAVL's trimmed solution, the run case's
//! parameters, the mass file's `Lunit` and `apparent_mass`. The A matrices
//! equal `sys.txt`'s and the eigenvalues `eig.txt`'s, on all 39 run cases
//! of the 9 samples. T852: the `tools/sysdump` session (`S` then `SC` for
//! each case) gives SYSMAT's and APPMAT's A, B and R.

mod common;

use common::load_case;
use ravl_aero::{AxisOptions, Session, TRIM_ITERATIONS, Trimmed, case_constraints, references};
use ravl_dyn::eigen::eigenvalues;
use ravl_dyn::sysmat::{NSYS, StateSpace, SysInputs, appmat, ip, sysmat};
use ravl_geom::apparent::apparent_mass;
use ravl_io::case::RunFile;
use ravl_io::mass::read_mass_file;
use ravl_testdata::{SYS_CASES, StateSystem, outputs_dir, parse_eig, runs_dir, sys_dump};

/// MODE's `EXEC` iterations (`NITER = 10` in MODE's `N` command).
const MODE_ITERATIONS: usize = 10;

/// SYSMAT's inputs from a trimmed run case.
fn inputs(name: &str, ir: usize, trimmed: &Trimmed) -> SysInputs {
    let (case, mesh) = load_case(name);
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("{name} has a .run file");
    };
    let mass = read_mass_file(&runs_dir().join(format!("{name}.mass"))).unwrap();
    let unitl = mass.length_unit.value;
    let app = apparent_mass(&mesh, unitl);
    let refs = references(&case.avl.header);
    let t = &trimmed.solution.totals;
    let f = &trimmed.solution.flow;
    let v = |x: ravl_geom::Vec3| [x.x, x.y, x.z];
    SysInputs {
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
    }
}

/// The MODE pass of the reference session: run case `ir`'s trim after
/// OPER's `X` for every case and MODE's `EXEC` for the cases before it.
fn mode_session(name: &str) -> Vec<Trimmed> {
    let (case, mesh) = load_case(name);
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("{name} has a .run file");
    };
    let deldes = vec![0.0; mesh.n_designs];
    let mut session = Session::new();
    let mut exec = |ir: usize, niter: usize| {
        let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, ir).unwrap();
        session
            .exec(
                &case.avl,
                &mesh,
                &run,
                &deldes,
                niter,
                AxisOptions::default(),
            )
            .unwrap_or_else(|e| panic!("{name} case {}: {e}", ir + 1))
    };
    for ir in 0..tables.nrun {
        exec(ir, TRIM_ITERATIONS);
    }
    (0..tables.nrun)
        .map(|ir| exec(ir, MODE_ITERATIONS))
        .collect()
}

#[test]
fn eigenvalues_from_ravls_own_trim() {
    let (mut runs, mut values) = (0, 0);
    let (mut worst_a, mut worst_eig) = (0.0f64, 0.0f64);
    for name in SYS_CASES {
        let trims = mode_session(name);
        let dumps = sys_dump(name).unwrap();
        let eig_text = std::fs::read_to_string(outputs_dir().join(name).join("eig.txt")).unwrap();
        let avl_eig = parse_eig(&eig_text).unwrap();
        assert_eq!(trims.len(), dumps.len(), "{name}");
        for (ir, (trimmed, dump)) in trims.iter().zip(&dumps).enumerate() {
            let what = format!("{name} run {}", ir + 1);
            let inp = inputs(name, ir, trimmed);
            let a = sysmat(&inp).unwrap_or_else(|e| panic!("{what}: {e:?}")).a;
            // A against SYSMAT's own matrix.
            let want = &dump.sysmat.a;
            let peak = want.iter().flatten().fold(0.0f64, |m, x| m.max(x.abs()));
            for i in 0..NSYS {
                for j in 0..NSYS {
                    let d = (a[i][j] - want[i][j]).abs() / peak;
                    worst_a = worst_a.max(d);
                    assert!(
                        d <= 1e-10,
                        "{what}: A({}, {}) {:e} vs AVL {:e}",
                        i + 1,
                        j + 1,
                        a[i][j],
                        want[i][j]
                    );
                }
            }
            // Eigenvalues against eig.txt: each of AVL's to 1e-6 of its
            // size, by nearest match, and no other.
            let got = eigenvalues(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
            let avl: Vec<_> = avl_eig.iter().filter(|e| e.run_case == ir + 1).collect();
            assert_eq!(got.len(), avl.len(), "{what}: {got:?}");
            let mut used = vec![false; got.len()];
            for w in &avl {
                let size = w.re.hypot(w.im);
                let (k, d) = (0..got.len())
                    .filter(|&k| !used[k])
                    .map(|k| (k, (got[k].re - w.re).hypot(got[k].im - w.im)))
                    .min_by(|x, y| x.1.total_cmp(&y.1))
                    .unwrap();
                worst_eig = worst_eig.max(d / size);
                assert!(d <= 1e-6 * size, "{what}: AVL {w:?}, nearest {:?}", got[k]);
                used[k] = true;
                values += 1;
            }
            runs += 1;
        }
    }
    assert_eq!((runs, values), (39, 312));
    eprintln!("worst A {worst_a:e} of peak, worst eigenvalue {worst_eig:e} relative");
}

/// `got` (A, B, R) equals AVL's rows to `tol` of their peak; returns the
/// largest difference over the peak.
fn assert_system(got: &StateSpace, want: &StateSystem, tol: f64, what: &str) -> f64 {
    let g: Vec<f64> = got
        .a
        .iter()
        .flatten()
        .chain(got.b.iter().flatten())
        .chain(&got.r)
        .copied()
        .collect();
    let w: Vec<f64> = want
        .a
        .iter()
        .flatten()
        .chain(want.b.iter().flatten())
        .chain(&want.r)
        .copied()
        .collect();
    assert_eq!(g.len(), w.len(), "{what}: sizes");
    let peak = w.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    let mut worst = 0.0f64;
    for (k, (x, y)) in g.iter().zip(&w).enumerate() {
        let d = (x - y).abs() / peak;
        worst = worst.max(d);
        assert!(d <= tol, "{what}: entry {k} {x:e} vs AVL {y:e}");
    }
    worst
}

/// T852: the session of `tools/sysdump` (MODE only: for each run case `S`
/// then `SC`, each running `EXEC` with 10 iterations first) from RAVL's
/// own trim: SYSMAT's and APPMAT's A, B and R equal `sys.txt`'s, APPMAT
/// keeping RSYS rows 1 to 8 from the `S` command before it.
#[test]
fn system_matrices_of_the_sysdump_session_from_ravls_own_trim() {
    let (mut runs, mut worst) = (0, 0.0f64);
    for name in SYS_CASES {
        let (case, mesh) = load_case(name);
        let deldes = vec![0.0; mesh.n_designs];
        let mut session = Session::new();
        for dump in sys_dump(name).unwrap() {
            let ir = dump.run - 1;
            let what = format!("{name} run {}", dump.run);
            let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, ir).unwrap();
            let mut exec = || {
                session
                    .exec(
                        &case.avl,
                        &mesh,
                        &run,
                        &deldes,
                        MODE_ITERATIONS,
                        AxisOptions::default(),
                    )
                    .unwrap_or_else(|e| panic!("{what}: {e}"))
            };
            let s = sysmat(&inputs(name, ir, &exec())).unwrap();
            worst = worst.max(assert_system(&s, &dump.sysmat, 1e-10, &format!("{what} S")));
            let app = appmat(&inputs(name, ir, &exec()), s.r).unwrap();
            worst = worst.max(assert_system(
                &app,
                &dump.appmat,
                1e-10,
                &format!("{what} SC"),
            ));
            runs += 1;
        }
    }
    assert_eq!(runs, 39);
    eprintln!("worst entry {worst:e} of peak");
}
