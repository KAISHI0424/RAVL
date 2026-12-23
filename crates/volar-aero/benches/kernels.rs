//! Benchmarks of VOLAR's numerical kernels (T047): run with `cargo bench -p volar-aero`.
//!
//! The lattices and matrices are fixed pseudo-random data (Park-Miller, as the
//! Fortran probes), so runs are comparable over time.
//!
//! T159: `lu` also times the condition estimate (Hager's method, a few
//! solves with the factors) next to the factorization; its fixture check
//! asserts on operation counts that it costs under 10 % of the
//! factorization from n = 500.
//!
//! T729: `listings_b737` times each listing's text and MRF file of a
//! solved b737 state and all of them together (tests/listings_cost.rs
//! asserts all of them under 50 ms in release).
//!
//! T1003: `grid_plane` times a 246-state Mach x Xref x alpha grid
//! through `solve_grid` (fast and exact) and as fresh solves; b737's
//! ratio is in the budget example (`b737.grid_vs_fresh`).
//!
//! T345: `solve_chain_b737` times each stage of the solve on AVL's `b737`
//! sample (AIC, LU, unit and control unit solutions, GAMSUM, velocity
//! matrices, VELSUM) and the whole chain, serial and parallel; its fixture
//! check asserts the parallel chain equals the serial one bit for bit.
//! T091: AVL's own time for the same case is `tools/bench/avl_b737.sh`
//! (2026-12-11, 4 cores: AVL's X 5.5 s; VOLAR's chain 0.47 s parallel,
//! 0.70 s serial).
//!
//! T856: `modes` times the eigenmode chain of b737's run case (SYSMAT,
//! eigenvalues, eigenvectors) from the state AVL's MODE trimmed it to
//! (`sys.txt`); its fixture check asserts the chain costs under 1 % of the
//! parallel solve chain above, which a trim runs at least once.
//!
//! T837: `vortex_forces_b737` times `Prepared::vortex_forces` (each
//! vortex's force, for the element loads) next to `Prepared::solve` and a
//! fresh chain (`solve`) at one state of b737 (T984: and
//! `vortex_forces_fast`); its fixture check asserts
//! the prepared forces equal a fresh setup's bit for bit and cost less
//! than the fresh chain.

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use volar_aero::{
    BodyLine, CoreSize, FieldPoint, Flow, Horseshoe, ImagePlanes, Lu, UNIT_COMPONENTS, UNITS,
    VelocityMatrices, all_unit_solutions_from_lu, bound_points, cdcl, control_points,
    control_unit_solutions, core_size, gamsum, horseshoes, image_planes, normalwash_aic,
    normalwash_aic_serial, prandtl_glauert, srdset, unit_solutions, velocity_matrices, velsum,
    vinfab, vorvelc, vsrd, vsrd_par, vvor, vvor_par,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::runs_dir;

/// Park-Miller generator, values in (-1, 1).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0 * 48271 % 2_147_483_647;
        2.0 * self.0 as f64 / 2_147_483_647.0 - 1.0
    }
}

/// A wing-like lattice: `n` horseshoes in spanwise strips of 8 chordwise
/// vortices, with control points at 3/4 of each panel.
fn lattice(n: usize) -> (Vec<Horseshoe>, Vec<FieldPoint>) {
    let nstrip = n.div_ceil(8);
    let width = 5.0 / nstrip as f64;
    let mut vortices = Vec::with_capacity(n);
    let mut points = Vec::with_capacity(n);
    for k in 0..n {
        let (strip, row) = ((k / 8) as f64, (k % 8) as f64);
        let x = 0.125 * row + 0.03125;
        let a = Vec3::new(x, strip * width, 0.0);
        let b = Vec3::new(x, (strip + 1.0) * width, 0.0);
        vortices.push(Horseshoe {
            a,
            b,
            component: 1,
            chord: 1.0,
        });
        let r = Vec3::new(x + 0.09375, (strip + 0.5) * width, 0.0);
        points.push(FieldPoint { r, component: 1 });
    }
    (vortices, points)
}

/// A diagonally dominant `n` x `n` matrix, row by row, and a right-hand side.
fn system(n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut rng = Rng(1_414_213);
    let mut a: Vec<f64> = (0..n * n).map(|_| rng.next()).collect();
    for i in 0..n {
        a[i * n + i] += n as f64;
    }
    let b = (0..n).map(|_| rng.next()).collect();
    (a, b)
}

fn bench_point_kernels(c: &mut Criterion) {
    let p = Vec3::new(0.3, 0.2, 0.1);
    let (a, b) = (Vec3::new(0.0, -0.5, 0.0), Vec3::new(0.05, 0.5, 0.02));
    c.bench_function("vorvelc/bound", |bch| {
        bch.iter(|| vorvelc(black_box(p), true, black_box(a), black_box(b), 0.8, 1e-4))
    });
    c.bench_function("vorvelc/trailing_only", |bch| {
        bch.iter(|| vorvelc(black_box(p), false, black_box(a), black_box(b), 0.8, 1e-4))
    });
    c.bench_function("vinfab", |bch| {
        bch.iter(|| vinfab(black_box(0.1), black_box(-0.05)))
    });
    let polar = [-0.6, 0.012, 0.3, 0.008, 1.4, 0.02];
    c.bench_function("cdcl", |bch| {
        bch.iter(|| cdcl(black_box(&polar), black_box(0.7)))
    });
}

fn bench_vvor(c: &mut Criterion) {
    let planes = ImagePlanes {
        iysym: 1,
        ysym: 0.0,
        izsym: 0,
        zsym: 0.0,
    };
    let core = CoreSize {
        chord_fraction: 0.0,
        width_fraction: 2.0,
    };
    let mut group = c.benchmark_group("vvor");
    group.sample_size(10);
    for n in [96, 480] {
        let (v, p) = lattice(n);
        // Fixture check: every influence is finite and the parallel result
        // equals the serial one.
        let ser = vvor(0.9, &planes, &core, &v, &p, true);
        assert!(
            ser.iter().all(|w| w.is_finite()),
            "lattice {n} gives a non-finite influence"
        );
        assert_eq!(ser, vvor_par(0.9, &planes, &core, &v, &p, true));
        group.bench_with_input(BenchmarkId::new("serial", n), &n, |bch, _| {
            bch.iter(|| vvor(0.9, &planes, &core, black_box(&v), black_box(&p), true))
        });
        group.bench_with_input(BenchmarkId::new("parallel", n), &n, |bch, _| {
            bch.iter(|| vvor_par(0.9, &planes, &core, black_box(&v), black_box(&p), true))
        });
    }
    group.finish();
}

/// Two fuselage-like bodies of `nodes` nodes each (a pod on the centre line
/// and one off it), with SRDSET strengths, and `npoints` field points around
/// them.
fn bodies(nodes: usize, npoints: usize) -> (Vec<BodyLine>, Vec<Vec3>) {
    let mut lines: Vec<BodyLine> = [0.0, 1.5]
        .iter()
        .map(|&y| {
            let x: Vec<f64> = (0..nodes)
                .map(|i| 4.0 * i as f64 / (nodes - 1) as f64)
                .collect();
            BodyLine {
                nodes: x.iter().map(|&x| Vec3::new(x, y, 0.0)).collect(),
                radii: x
                    .iter()
                    .map(|&x| 0.3 * (x * (4.0 - x) / 4.0).sqrt())
                    .collect(),
                strengths: Vec::new(),
            }
        })
        .collect();
    srdset(0.9, Vec3::new(1.0, 0.0, 0.0), 1, &mut lines);
    let mut rng = Rng(7);
    let points = (0..npoints)
        .map(|_| Vec3::new(3.0 * rng.next() + 2.0, 3.0 * rng.next(), rng.next()))
        .collect();
    (lines, points)
}

fn bench_vsrd(c: &mut Criterion) {
    let planes = ImagePlanes {
        iysym: 1,
        ysym: 0.0,
        izsym: 0,
        zsym: 0.0,
    };
    let mut group = c.benchmark_group("vsrd");
    group.sample_size(10);
    for npoints in [100, 1000] {
        let (lines, p) = bodies(40, npoints);
        // Fixture check: every velocity is finite and the parallel result
        // equals the serial one.
        let ser = vsrd(0.9, &planes, 0.25, &lines, &p, UNIT_COMPONENTS);
        assert!(ser.iter().all(|w| w.is_finite()), "{npoints} points");
        assert_eq!(
            ser,
            vsrd_par(0.9, &planes, 0.25, &lines, &p, UNIT_COMPONENTS)
        );
        group.bench_with_input(BenchmarkId::new("serial", npoints), &npoints, |bch, _| {
            bch.iter(|| vsrd(0.9, &planes, 0.25, black_box(&lines), black_box(&p), 6))
        });
        group.bench_with_input(BenchmarkId::new("parallel", npoints), &npoints, |bch, _| {
            bch.iter(|| vsrd_par(0.9, &planes, 0.25, black_box(&lines), black_box(&p), 6))
        });
    }
    group.finish();
}

fn bench_lu(c: &mut Criterion) {
    let mut group = c.benchmark_group("lu");
    group.sample_size(10);
    for n in [100, 500, 1000] {
        let (a, b) = system(n);
        group.bench_with_input(BenchmarkId::new("factor", n), &n, |bch, &n| {
            bch.iter(|| Lu::from_rows(n, black_box(&a)).unwrap())
        });
        let lu = Lu::from_rows(n, &a).unwrap();
        // Fixture check: the solution satisfies the system to rounding.
        let x = lu.solve(&b).unwrap();
        for (row, bi) in a.chunks(n).zip(&b) {
            let ax: f64 = row.iter().zip(&x).map(|(a, x)| a * x).sum();
            assert!(
                (ax - bi).abs() <= 1e-12 * n as f64,
                "residual {} at n = {n}",
                ax - bi
            );
        }
        group.bench_with_input(BenchmarkId::new("solve", n), &n, |bch, _| {
            bch.iter(|| lu.solve(black_box(&b)).unwrap())
        });
        // T159: the condition estimate next to the factorization. Asserted
        // on operation counts (2 n^3 / 3 for the factors, 2 n^2 per solve),
        // not on time: under 10 % of the factorization from n = 500.
        let solves = lu.condition_solves();
        assert!((3..=11).contains(&solves), "{solves} solves at n = {n}");
        let (inv, again) = lu.inverse_norm1();
        assert_eq!(again, solves, "n = {n}");
        assert!(inv > 0.0 && inv.is_finite());
        let (nf, s) = (n as f64, solves as f64);
        if n >= 500 {
            assert!(s * 2.0 * nf * nf < 0.1 * 2.0 * nf.powi(3) / 3.0, "n = {n}");
        }
        group.bench_with_input(BenchmarkId::new("condition_estimate", n), &n, |bch, _| {
            bch.iter(|| black_box(&lu).inverse_norm1())
        });
    }
    group.finish();
}

/// The solve chain on one geometry: what `solve` returns, for the
/// serial/parallel comparison.
struct Solved {
    gam: Vec<f64>,
    gam_u: [Vec<f64>; UNITS],
    gam_d: Vec<Vec<f64>>,
    control: Vec<Vec3>,
    bound: Vec<Vec3>,
}

/// The `b737` sample with everything the solve chain needs.
struct Case {
    mesh: Mesh,
    beta: f64,
    planes: ImagePlanes,
    core: CoreSize,
    xyzref: [f64; 3],
    flow: Flow,
    delcon: Vec<f64>,
}

fn b737() -> Case {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join("b737.avl")).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap();
    let deg = std::f64::consts::PI / 180.0;
    let flow = Flow {
        vinf: vinfab(5.0 * deg, -2.0 * deg).v,
        wrot: Vec3::new(0.12, -0.05, 0.03),
    };
    let delcon = (1..=mesh.n_controls)
        .map(|n| 0.5 * n as f64 - 1.0)
        .collect();
    Case {
        beta: prandtl_glauert(file.header.mach).unwrap(),
        planes: image_planes(&file.header),
        core: core_size(&file.header),
        xyzref: file.header.xyz_ref,
        flow,
        delcon,
        mesh,
    }
}

/// The velocity matrices with the serial `vvor` (`velocity_matrices` is
/// the parallel one).
fn velocity_matrices_serial(c: &Case) -> VelocityMatrices {
    let hs = horseshoes(&c.mesh);
    VelocityMatrices {
        n: hs.len(),
        at_control: vvor(
            c.beta,
            &c.planes,
            &c.core,
            &hs,
            &control_points(&c.mesh),
            false,
        ),
        at_bound: vvor(
            c.beta,
            &c.planes,
            &c.core,
            &hs,
            &bound_points(&c.mesh),
            true,
        ),
    }
}

/// AIC, LU and unit solutions (with the controls'), GAMSUM, velocity
/// matrices and VELSUM: the chain AVL runs for one untrimmed run case.
fn solve(c: &Case, parallel: bool) -> Solved {
    let aic = if parallel {
        normalwash_aic(&c.mesh, c.beta, &c.planes, &c.core)
    } else {
        normalwash_aic_serial(&c.mesh, c.beta, &c.planes, &c.core)
    };
    let g0 = unit_solutions(&c.mesh, &aic, c.xyzref, None).unwrap();
    let gd = control_unit_solutions(&c.mesh, &aic, c.xyzref, None).unwrap();
    let circ = gamsum(&g0, &gd, &[], &c.delcon, &[], &c.flow);
    let mats = if parallel {
        velocity_matrices(&c.mesh, c.beta, &c.planes, &c.core)
    } else {
        velocity_matrices_serial(c)
    };
    let v = velsum(&mats, &circ, None, &c.flow);
    Solved {
        gam: circ.gam,
        gam_u: circ.gam_u,
        gam_d: circ.gam_d,
        control: v.total.control,
        bound: v.total.bound,
    }
}

fn bench_solve_chain(c: &mut Criterion) {
    let case = b737();
    // Fixture check: the parallel chain gives the serial one's results bit
    // for bit, and they are finite and not trivial.
    let (ser, par) = (solve(&case, false), solve(&case, true));
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    let vbits = |v: &[Vec3]| bits(&v.iter().flat_map(|p| [p.x, p.y, p.z]).collect::<Vec<_>>());
    assert_eq!(bits(&ser.gam), bits(&par.gam), "GAM");
    for u in 0..UNITS {
        assert_eq!(bits(&ser.gam_u[u]), bits(&par.gam_u[u]), "GAM_U {u}");
    }
    assert_eq!(ser.gam_d.len(), case.mesh.n_controls);
    for (d, (a, b)) in ser.gam_d.iter().zip(&par.gam_d).enumerate() {
        assert_eq!(bits(a), bits(b), "GAM_D {d}");
    }
    assert_eq!(vbits(&ser.control), vbits(&par.control), "WC");
    assert_eq!(vbits(&ser.bound), vbits(&par.bound), "WV");
    assert_eq!(ser.gam.len(), case.mesh.vortices.len());
    assert!(ser.gam.iter().all(|g| g.is_finite()));
    assert!(ser.gam.iter().any(|g| g.abs() > 1e-3));

    let mut group = c.benchmark_group("solve_chain_b737");
    group.sample_size(10);
    group.bench_function("aic/serial", |bch| {
        bch.iter(|| normalwash_aic_serial(&case.mesh, case.beta, &case.planes, &case.core))
    });
    group.bench_function("aic/parallel", |bch| {
        bch.iter(|| normalwash_aic(&case.mesh, case.beta, &case.planes, &case.core))
    });
    let aic = normalwash_aic(&case.mesh, case.beta, &case.planes, &case.core);
    group.bench_function("lu", |bch| {
        bch.iter(|| Lu::from_rows(aic.n, black_box(&aic.matrix)).unwrap())
    });
    // T1292: GUCALC's back-substitutions with the stored factors (what a
    // setup does after its LU), and the separate functions, which each
    // factor again.
    let lu = Lu::from_rows(aic.n, &aic.matrix).unwrap();
    group.bench_function("unit_solutions", |bch| {
        bch.iter(|| {
            all_unit_solutions_from_lu(&case.mesh, &aic, black_box(&lu), case.xyzref, None).unwrap()
        })
    });
    group.bench_function("unit_solutions/separate", |bch| {
        bch.iter(|| {
            let g0 = unit_solutions(&case.mesh, &aic, case.xyzref, None).unwrap();
            let gd = control_unit_solutions(&case.mesh, &aic, case.xyzref, None).unwrap();
            (g0, gd)
        })
    });
    let g0 = unit_solutions(&case.mesh, &aic, case.xyzref, None).unwrap();
    let gd = control_unit_solutions(&case.mesh, &aic, case.xyzref, None).unwrap();
    group.bench_function("gamsum", |bch| {
        bch.iter(|| gamsum(&g0, &gd, &[], &case.delcon, &[], black_box(&case.flow)))
    });
    group.bench_function("velocity_matrices/serial", |bch| {
        bch.iter(|| velocity_matrices_serial(&case))
    });
    group.bench_function("velocity_matrices/parallel", |bch| {
        bch.iter(|| velocity_matrices(&case.mesh, case.beta, &case.planes, &case.core))
    });
    let circ = gamsum(&g0, &gd, &[], &case.delcon, &[], &case.flow);
    let mats = velocity_matrices(&case.mesh, case.beta, &case.planes, &case.core);
    group.bench_function("velsum", |bch| {
        bch.iter(|| velsum(&mats, black_box(&circ), None, &case.flow))
    });
    group.bench_function("chain/serial", |bch| bch.iter(|| solve(&case, false)));
    group.bench_function("chain/parallel", |bch| bch.iter(|| solve(&case, true)));
    group.finish();
}

/// SYSMAT's inputs for b737's run case from `sys.txt`.
fn b737_sys_inputs() -> volar_dyn::SysInputs {
    let st = &volar_testdata::sys_dump("b737").unwrap()[0].state;
    let half = |v: &[f64; 6], m: usize| [v[3 * m], v[3 * m + 1], v[3 * m + 2]];
    volar_dyn::SysInputs {
        parval: st.parval.clone().try_into().unwrap(),
        unitl: st.refs[0],
        sref: st.refs[1],
        cref: st.refs[2],
        bref: st.refs[3],
        amass: st.amass,
        ainer: st.ainer,
        vinf: st.vinf,
        wrot: st.wrot,
        cftot: half(&st.ftot, 0),
        cmtot: half(&st.ftot, 1),
        cftot_u: st.ftot_u.map(|r| half(&r, 0)),
        cmtot_u: st.ftot_u.map(|r| half(&r, 1)),
        cftot_d: st.ftot_d.iter().map(|r| half(r, 0)).collect(),
        cmtot_d: st.ftot_d.iter().map(|r| half(r, 1)).collect(),
    }
}

/// SYSMAT, the eigenvalues and the eigenvectors of one run case.
fn modes_chain(inp: &volar_dyn::SysInputs) -> (usize, usize) {
    let a = volar_dyn::sysmat(inp).unwrap().a;
    let vee = inp.parval[volar_dyn::sysmat::ip::VEE];
    let values = volar_dyn::eigenvalues(&a, vee, inp.bref, inp.unitl).unwrap();
    let modes = volar_dyn::eigenmodes(&a, vee, inp.bref, inp.unitl).unwrap();
    (values.len(), modes.len())
}

fn bench_modes(c: &mut Criterion) {
    let inp = b737_sys_inputs();
    // Fixture check: b737's 8 modes, and the chain is cheap next to the
    // solve chain (one untrimmed solve; a trim runs it at least once).
    assert_eq!(modes_chain(&inp), (8, 8));
    let case = b737();
    let t = std::time::Instant::now();
    black_box(solve(&case, true));
    let solve_time = t.elapsed();
    let reps = 20;
    let t = std::time::Instant::now();
    for _ in 0..reps {
        black_box(modes_chain(black_box(&inp)));
    }
    let modes_time = t.elapsed() / reps;
    assert!(
        modes_time * 100 < solve_time,
        "modes {modes_time:?} per run case, solve chain {solve_time:?}"
    );
    let mut group = c.benchmark_group("modes");
    group.bench_function("sysmat", |bch| {
        bch.iter(|| volar_dyn::sysmat(black_box(&inp)))
    });
    let a = volar_dyn::sysmat(&inp).unwrap().a;
    let vee = inp.parval[volar_dyn::sysmat::ip::VEE];
    group.bench_function("eigenvalues", |bch| {
        bch.iter(|| volar_dyn::eigenvalues(black_box(&a), vee, inp.bref, inp.unitl))
    });
    group.bench_function("eigenmodes", |bch| {
        bch.iter(|| volar_dyn::eigenmodes(black_box(&a), vee, inp.bref, inp.unitl))
    });
    group.bench_function("chain", |bch| bch.iter(|| modes_chain(black_box(&inp))));
    group.finish();
}

/// One state of b737 for `Prepared` and the fresh chain.
fn b737_point(file: &volar_io::avl::AvlFile, mesh: &Mesh) -> volar_aero::OperatingPoint {
    let deg = std::f64::consts::PI / 180.0;
    let h = &file.header;
    volar_aero::OperatingPoint {
        alpha: 5.0 * deg,
        beta: -2.0 * deg,
        wrot: Vec3::new(0.12, -0.05, 0.03),
        delcon: (1..=mesh.n_controls)
            .map(|n| 0.5 * n as f64 - 1.0)
            .collect(),
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: h.cdp_used(),
    }
}

fn bench_vortex_forces(c: &mut Criterion) {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join("b737.avl")).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap();
    let point = b737_point(&file, &mesh);
    let deldes = vec![0.0; mesh.n_designs];
    let h = &file.header;
    let new = || volar_aero::Prepared::new(&file, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let prep = new();
    // Fixture check: one force per vortex, equal to a fresh setup's bit
    // for bit, not trivial; and cheaper than a fresh chain.
    let forces = prep.vortex_forces(&mesh, &point, &deldes).unwrap();
    assert_eq!(forces.len(), mesh.vortices.len());
    let fresh = new().vortex_forces(&mesh, &point, &deldes).unwrap();
    assert_eq!(format!("{forces:?}"), format!("{fresh:?}"));
    assert!(forces.iter().any(|f| f.force.z.abs() > 1e-6));
    let t = std::time::Instant::now();
    black_box(volar_aero::solve(&file, &mesh, &point, &deldes).unwrap());
    let chain = t.elapsed();
    let t = std::time::Instant::now();
    black_box(prep.vortex_forces(&mesh, &point, &deldes).unwrap());
    let own = t.elapsed();
    assert!(own < chain, "vortex_forces {own:?}, fresh chain {chain:?}");

    let mut group = c.benchmark_group("vortex_forces_b737");
    group.sample_size(10);
    group.bench_function("prepared/vortex_forces", |bch| {
        bch.iter(|| prep.vortex_forces(&mesh, black_box(&point), &deldes))
    });
    group.bench_function("prepared/vortex_forces_fast", |bch| {
        bch.iter(|| prep.vortex_forces_fast(&mesh, black_box(&point), &deldes))
    });
    group.bench_function("prepared/solve", |bch| {
        bch.iter(|| prep.solve(&file, &mesh, black_box(&point), &deldes))
    });
    group.bench_function("fresh/solve", |bch| {
        bch.iter(|| volar_aero::solve(&file, &mesh, black_box(&point), &deldes))
    });
    group.finish();
}

fn bench_listings(c: &mut Criterion) {
    use volar_aero::listings::{Listing, SolvedState};
    let dir = runs_dir();
    let path = dir.join("b737.avl");
    let case = volar_io::case::load(&path).unwrap();
    let latin1 = volar_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(&case.avl, &dir, latin1).unwrap();
    let point = b737_point(&case.avl, &mesh);
    let sol = volar_aero::solve(&case.avl, &mesh, &point, &[]).unwrap();
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &point,
        solution: &sol,
        run_case: 0,
        axes: volar_aero::AxisOptions::default(),
    };
    // Fixture check: eleven MRF files and twelve texts, none empty.
    let files = Listing::ALL.iter().filter(|w| w.has_mrf()).count();
    assert_eq!(files, 11);
    for which in Listing::ALL {
        assert!(!state.text(which).is_empty(), "{which:?}");
    }
    let mut group = c.benchmark_group("listings_b737");
    group.sample_size(10);
    for which in Listing::ALL {
        let name = which.command();
        group.bench_function(format!("text/{name}"), |bch| {
            bch.iter(|| state.text(black_box(which)))
        });
        if which.has_mrf() {
            group.bench_function(format!("mrf/{name}"), |bch| {
                bch.iter(|| state.mrf(black_box(which)))
            });
        }
    }
    group.bench_function("all", |bch| {
        bch.iter(|| {
            Listing::ALL
                .iter()
                .map(|&w| state.text(w).len() + state.mrf(w).map_or(0, |m| m.len()))
                .sum::<usize>()
        })
    });
    group.finish();
}

fn bench_grid(c: &mut Criterion) {
    use volar_aero::sweep::{SweepAxis, SweepVariable, grid, solve_grid};
    let dir = runs_dir();
    let path = dir.join("plane.avl");
    let case = volar_io::case::load(&path).unwrap();
    let latin1 = volar_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(&case.avl, &dir, latin1).unwrap();
    let h = &case.avl.header;
    let base = volar_aero::OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::new(0.0, 0.0, 0.0),
        delcon: vec![0.0; mesh.n_controls],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: h.cdp_used(),
    };
    let axes = [
        SweepAxis {
            variable: SweepVariable::Mach,
            values: vec![0.0, 0.3, 0.6],
        },
        SweepAxis {
            variable: SweepVariable::Xref,
            values: vec![h.xyz_ref[0], h.xyz_ref[0] + 0.1],
        },
        SweepAxis {
            variable: SweepVariable::Alpha,
            values: (0..41)
                .map(|k| (-10.0 + 0.5 * f64::from(k)).to_radians())
                .collect(),
        },
    ];
    let points = grid(&base, &axes, &case.avl.control_names()).unwrap();
    // Fixture check: 246 states, 3 factorized setups (one per Mach), all solved.
    let (r, setups) = solve_grid(&case.avl, &mesh, &points, &[], true);
    assert_eq!((r.len(), setups), (246, 3));
    assert!(r.iter().all(Result::is_ok));
    let mut group = c.benchmark_group("grid_plane");
    group.sample_size(10);
    group.bench_function("fast", |bch| {
        bch.iter(|| solve_grid(&case.avl, &mesh, black_box(&points), &[], true))
    });
    group.bench_function("exact", |bch| {
        bch.iter(|| solve_grid(&case.avl, &mesh, black_box(&points), &[], false))
    });
    group.bench_function("fresh", |bch| {
        bch.iter(|| {
            points
                .iter()
                .map(|p| volar_aero::solve(&case.avl, &mesh, p, &[]).is_ok())
                .filter(|&ok| ok)
                .count()
        })
    });
    group.finish();
}

criterion_group!(
    kernels,
    bench_point_kernels,
    bench_vvor,
    bench_vsrd,
    bench_lu,
    bench_solve_chain,
    bench_modes,
    bench_vortex_forces,
    bench_listings,
    bench_grid
);
criterion_main!(kernels);
