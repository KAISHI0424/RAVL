//! T329: TPFORC's Trefftz-plane forces `CLFF`, `CYFF`, `CDFF` and span
//! efficiency `SPANEF`, with their unit, control and design
//! sensitivities: the `TPFF*` rows of `reference/outputs/<case>/solver.txt`
//! (AERO's own TPFORC call) on all six samples, and the Trefftz line of
//! AVL's FT output (`ft-<n>.txt`) for vanilla's five run cases and ellip.
//!
//! - From AVL's own circulation and trace: bit for bit on every system.
//! - From VOLAR's own pipeline: to 1e-10 of each quantity's largest value.
//! - At the FT states (trimmed alpha, beta and control deflections as AVL
//!   printed them): CLff, CDff, CYff and e to 1e-10 (the task asks 1e-6;
//!   on Linux they agree to 1e-15).
//! - The circulation is linear in the flight state, so CL and CY are
//!   degree 1, CD degree 2 and e degree 0 in it (Euler's identity on the
//!   sensitivities); a y symmetry plane doubles CL, CD and zeroes CY;
//!   surfaces outside the total loads add nothing.

use volar_aero::{
    Circulation, FarField, FarFieldValues, Flow, References, StripCirculation, TraceStrip,
    body_velocities, control_unit_solutions, core_size, design_unit_solutions, far_field, gamsum,
    image_planes, normalwash_aic, prandtl_glauert, source_core, strip_circulations,
    trace_velocities, trefftz_trace, unit_solutions, vinfab,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{
    FarFieldRow, SOLVER_CASES, SolverDump, reference_case, reference_solver, runs_dir,
};

fn load(case: &str) -> (volar_io::avl::AvlFile, Mesh) {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    (file, mesh)
}

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn refs_of(file: &volar_io::avl::AvlFile) -> References {
    References {
        sref: file.header.sref_used(),
        cref: file.header.cref_used(),
        bref: file.header.bref_used(),
    }
}

fn flow_of(d: &SolverDump) -> Flow {
    let st = d.state.unwrap();
    Flow {
        vinf: v3(st.vinf),
        wrot: v3(st.wrot),
    }
}

fn avl_circulation(d: &SolverDump) -> Circulation {
    Circulation {
        gam: d.gam_state.iter().map(|g| g.0).collect(),
        gam_u: std::array::from_fn(|u| d.gam_state.iter().map(|g| g.1[u]).collect()),
        gam_d: d.gam_d_state.clone(),
        gam_g: d.gam_g_state.clone(),
    }
}

fn avl_trace(d: &SolverDump) -> Vec<TraceStrip> {
    d.trefftz_trace
        .iter()
        .map(|r| TraceStrip::from_points(v3(r.rt1), v3(r.rt2), v3(r.rtc)))
        .collect()
}

/// VOLAR's far field from a circulation and a trace.
fn far(
    file: &volar_io::avl::AvlFile,
    m: &Mesh,
    circ: &Circulation,
    trace: &[TraceStrip],
) -> FarField {
    let gs = strip_circulations(m, circ);
    let planes = image_planes(&file.header);
    let vs = trace_velocities(m, trace, &gs, planes, core_size(&file.header));
    far_field(m, trace, &gs, &vs, planes.iysym, refs_of(file))
}

/// VOLAR's own circulation at `flow` with the given deflections.
fn pipeline(
    case: &str,
    file: &volar_io::avl::AvlFile,
    m: &Mesh,
    delcon: &[f64],
    deldes: &[f64],
    flow: &Flow,
) -> Circulation {
    let beta = prandtl_glauert(file.header.mach).unwrap();
    let planes = image_planes(&file.header);
    let core = core_size(&file.header);
    let aic = normalwash_aic(m, beta, &planes, &core);
    let r = file.header.xyz_ref;
    let bv = body_velocities(m, beta, &planes, source_core(&file.header), v3(r));
    let wc = (!m.bodies.is_empty()).then_some(bv.at_control.as_slice());
    let g0 = unit_solutions(m, &aic, r, wc).unwrap_or_else(|e| panic!("{case}: {e:?}"));
    let gd = control_unit_solutions(m, &aic, r, wc).unwrap();
    let gg = design_unit_solutions(m, &aic, r, wc).unwrap();
    gamsum(&g0, &gd, &gg, delcon, deldes, flow)
}

fn vals(v: &FarFieldValues) -> [f64; 4] {
    [v.cl, v.cy, v.cd, v.spanef]
}

fn row(r: &FarFieldRow) -> [f64; 4] {
    [r.cl, r.cy, r.cd, r.spanef]
}

const NAMES: [&str; 4] = ["CLFF", "CYFF", "CDFF", "SPANEF"];

/// A row group: suffix, VOLAR's rows, AVL's rows.
type Group = (&'static str, Vec<[f64; 4]>, Vec<[f64; 4]>);

/// Every row (value, U, D, G) against the dump: bit for bit (`None`) or
/// to `tol` of the largest value of the same quantity in the same group.
fn compare(case: &str, f: &FarField, d: &SolverDump, tol: Option<f64>) -> usize {
    let want = d.far_field.unwrap();
    assert_eq!(
        (d.far_field_u.len(), f.d.len(), f.g.len()),
        (6, d.far_field_d.len(), d.far_field_g.len()),
        "{case}"
    );
    let groups: [Group; 4] = [
        ("", vec![vals(&f.value)], vec![row(&want)]),
        (
            "_U",
            f.u.iter().map(vals).collect(),
            d.far_field_u.iter().map(row).collect(),
        ),
        (
            "_D",
            f.d.iter().map(vals).collect(),
            d.far_field_d.iter().map(row).collect(),
        ),
        (
            "_G",
            f.g.iter().map(vals).collect(),
            d.far_field_g.iter().map(row).collect(),
        ),
    ];
    let mut n = 0;
    for (suffix, ours, avl) in groups {
        for k in 0..4 {
            let peak = avl.iter().fold(0.0f64, |a, r| a.max(r[k].abs()));
            for (i, (o, a)) in ours.iter().zip(&avl).enumerate() {
                let ok = match tol {
                    None => o[k].to_bits() == a[k].to_bits(),
                    Some(t) => (o[k] - a[k]).abs() <= t * peak,
                };
                assert!(
                    ok,
                    "{case}: {}{suffix}({}): {:e} vs {:e}",
                    NAMES[k],
                    i + 1,
                    o[k],
                    a[k]
                );
                n += 1;
            }
        }
    }
    n
}

#[test]
fn from_avls_circulation_and_trace_it_is_bit_for_bit() {
    let mut values = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let f = far(&file, &m, &avl_circulation(&d), &avl_trace(&d));
        assert!(f.value.cd > 0.0 && f.value.spanef > 0.0, "{case}");
        values += compare(case, &f, &d, None);
    }
    // 4 values for the totals and each of 6 + NCONTROL + NDESIGN rows.
    let rows: usize = SOLVER_CASES
        .iter()
        .map(|c| {
            let d = reference_solver(c).unwrap();
            1 + 6 + d.ncontrol + d.ndesign
        })
        .sum();
    assert_eq!(values, 4 * rows);
}

#[test]
fn from_volars_pipeline_it_is_avls() {
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let circ = pipeline(case, &file, &m, &d.delcon, &d.deldes, &flow_of(&d));
        let f = far(&file, &m, &circ, &trefftz_trace(&m, file.header.mach));
        compare(case, &f, &d, Some(1e-10));
    }
}

#[test]
fn trefftz_line_of_avls_ft_output() {
    let mut checked = 0;
    for case in ["vanilla", "ellip"] {
        let (file, m) = load(case);
        let refs = refs_of(&file);
        let ft = reference_case(case).unwrap().forces;
        assert_eq!(ft.len(), if case == "vanilla" { 5 } else { 1 }, "{case}");
        for (n, t) in ft.iter().enumerate() {
            let s = |k: &str| {
                t.scalar(k)
                    .unwrap_or_else(|| panic!("{case} ft-{}: {k}", n + 1))
            };
            assert_eq!(s("Mach"), file.header.mach, "{case}");
            let dtr = std::f64::consts::PI / 180.0;
            let fs = vinfab(s("Alpha") * dtr, s("Beta") * dtr);
            let flow = Flow {
                vinf: fs.v,
                wrot: Vec3::new(
                    s("pb/2V") * 2.0 / refs.bref,
                    s("qc/2V") * 2.0 / refs.cref,
                    s("rb/2V") * 2.0 / refs.bref,
                ),
            };
            let delcon: Vec<f64> = t.controls.iter().map(|c| c.1).collect();
            assert_eq!(delcon.len(), m.n_controls, "{case}");
            let deldes = vec![0.0; m.n_designs];
            let circ = pipeline(case, &file, &m, &delcon, &deldes, &flow);
            let f = far(&file, &m, &circ, &trefftz_trace(&m, file.header.mach));
            let size = s("CLff").abs().max(1e-3);
            for (name, got, want) in [
                ("CLff", f.value.cl, s("CLff")),
                ("CDff", f.value.cd, s("CDff")),
                ("CYff", f.value.cy, s("CYff")),
            ] {
                assert!(
                    (got - want).abs() <= 1e-10 * size,
                    "{case} ft-{}: {name} {got:e} vs {want:e}",
                    n + 1
                );
            }
            let e = s("e");
            assert!(
                (f.value.spanef - e).abs() <= 1e-10 * e.abs().max(1.0),
                "{case} ft-{}: e {:e} vs {e:e}",
                n + 1,
                f.value.spanef
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 6);
}

#[test]
fn homogeneous_in_the_flight_state() {
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let f = far(&file, &m, &avl_circulation(&d), &avl_trace(&d));
        let flow = flow_of(&d);
        let st = [
            flow.vinf.x,
            flow.vinf.y,
            flow.vinf.z,
            flow.wrot.x,
            flow.wrot.y,
            flow.wrot.z,
        ];
        let mut sum = [0.0f64; 4];
        for (u, v) in f.u.iter().enumerate() {
            for (s, x) in sum.iter_mut().zip(vals(v)) {
                *s += st[u] * x;
            }
        }
        let v = f.value;
        let close = |a: f64, b: f64, size: f64| (a - b).abs() <= 1e-12 * size;
        assert!(
            close(sum[0], v.cl, v.cl.abs()),
            "{case}: CL {:e} vs {:e}",
            sum[0],
            v.cl
        );
        assert!(close(sum[1], v.cy, v.cl.abs()), "{case}: CY");
        assert!(
            close(sum[2], 2.0 * v.cd, v.cd),
            "{case}: CD {:e} vs {:e}",
            sum[2],
            2.0 * v.cd
        );
        assert!(close(sum[3], 0.0, v.spanef), "{case}: e {:e}", sum[3]);
    }
}

#[test]
fn symmetry_loads_and_zero_drag() {
    let d = reference_solver("vanilla").unwrap();
    let (file, mut m) = load("vanilla");
    let circ = avl_circulation(&d);
    let trace = avl_trace(&d);
    let gs = strip_circulations(&m, &circ);
    let planes = image_planes(&file.header);
    assert_eq!(planes.iysym, 0);
    let vs = trace_velocities(&m, &trace, &gs, planes, core_size(&file.header));
    let refs = refs_of(&file);
    let base = far_field(&m, &trace, &gs, &vs, 0, refs);
    // IYSYM = 1 doubles CL and CD and zeroes CY, sensitivities too
    // (exactly); -1 changes nothing here.
    let sym = far_field(&m, &trace, &gs, &vs, 1, refs);
    for (a, b) in std::iter::once((&base.value, &sym.value))
        .chain(base.u.iter().zip(&sym.u))
        .chain(base.d.iter().zip(&sym.d))
    {
        assert_eq!((2.0 * a.cl, 0.0, 2.0 * a.cd), (b.cl, b.cy, b.cd));
    }
    assert_eq!(far_field(&m, &trace, &gs, &vs, -1, refs), base);
    // e is independent of SREF (AR scales with it), CL scales with 1/SREF.
    let half = References {
        sref: 2.0 * refs.sref,
        ..refs
    };
    let h = far_field(&m, &trace, &gs, &vs, 0, half);
    assert!((h.value.cl * 2.0 - base.value.cl).abs() <= 1e-15 * base.value.cl.abs());
    assert!((h.value.spanef - base.value.spanef).abs() <= 1e-14 * base.value.spanef);
    // A surface outside the total loads adds nothing.
    let ns = m.surfaces.len();
    let mut each = Vec::new();
    for s in 0..ns {
        let mut one = m.clone();
        for (k, sf) in one.surfaces.iter_mut().enumerate() {
            sf.in_total_loads = k == s;
        }
        each.push(far_field(&one, &trace, &gs, &vs, 0, refs).value);
    }
    let cl: f64 = each.iter().map(|v| v.cl).sum();
    assert!((cl - base.value.cl).abs() <= 1e-14 * base.value.cl.abs());
    let cd: f64 = each.iter().map(|v| v.cd).sum();
    assert!((cd - base.value.cd).abs() <= 1e-14 * base.value.cd);
    for sf in &mut m.surfaces {
        sf.in_total_loads = false;
    }
    let none = far_field(&m, &trace, &gs, &vs, 0, refs);
    assert_eq!(none.value, FarFieldValues::default());
    assert!(none.u.iter().all(|v| *v == FarFieldValues::default()));
    // Zero circulation: zero drag, so e = 0 and its sensitivities 0, even
    // with nonzero circulation sensitivities.
    let zero: Vec<StripCirculation> = gs
        .iter()
        .map(|g| StripCirculation {
            gams: 0.0,
            ..g.clone()
        })
        .collect();
    let (_, m0) = load("vanilla");
    let vz = trace_velocities(&m0, &trace, &zero, planes, core_size(&file.header));
    let z = far_field(&m0, &trace, &zero, &vz, 0, refs);
    assert_eq!(z.value.cd, 0.0);
    assert_eq!(z.value.spanef, 0.0);
    assert!(z.u.iter().any(|v| v.cl != 0.0));
    assert!(z.u.iter().chain(&z.d).all(|v| v.spanef == 0.0));
}
