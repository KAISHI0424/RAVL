//! T316: the circulation derivatives at a flight state (AVL's `GDCALC`)
//! equal AVL 3.52's at two flight states (`GDSTATE` 1: alpha 5 deg, beta
//! -2 deg, WROT (0.12, -0.05, 0.03); `GDSTATE` 2: alpha -3 deg, beta 4 deg,
//! WROT (-0.07, 0.09, 0.02); `reference/outputs/<case>/solver.txt`) for
//! every solver sample: the controls' `GAM_D` (vanilla, plane, bd, b737,
//! supra) and the design variables' `GAM_G` (testdes, supra, with supra's
//! body), every vortex to 1e-10 of each array's largest value.
//!
//! The right-hand sides are checked on their own against AVL's AIC rows:
//! on every sampled row, AVL's matrix times AVL's `GAM_D` / `GAM_G` gives
//! VOLAR's right-hand side. And AVL's two routes agree: `GDCALC` at the
//! first state equals `GAMSUM`'s unit-solution sums (`GAMSD`, `GAMSG`).

use proptest::prelude::*;
use volar_aero::{
    Aic, Flow, UNITS, body_velocities, control_state_rhs, control_state_solutions,
    control_unit_solutions, core_size, design_state_rhs, design_state_solutions,
    design_unit_solutions, image_planes, normalwash_aic, prandtl_glauert, source_core, vinfab,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{SOLVER_CASES, SolverDump, reference_solver, runs_dir};

struct Case {
    mesh: Mesh,
    aic: Aic,
    xyzref: [f64; 3],
    bodies: Option<Vec<Vec3>>,
}

fn setup(case: &str, d: &SolverDump) -> Case {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    let beta = prandtl_glauert(file.header.mach).unwrap();
    let planes = image_planes(&file.header);
    let aic = normalwash_aic(&mesh, beta, &planes, &core_size(&file.header));
    let xyzref = file.header.xyz_ref;
    let bodies = (d.nbody > 0).then(|| {
        body_velocities(&mesh, beta, &planes, source_core(&file.header), v3(xyzref)).at_control
    });
    Case {
        mesh,
        aic,
        xyzref,
        bodies,
    }
}

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn peak(x: &[f64]) -> f64 {
    x.iter().fold(0.0f64, |a, w| a.max(w.abs()))
}

fn close(what: &str, got: &[f64], want: &[f64], tol: f64) {
    assert_eq!(got.len(), want.len(), "{what}");
    let p = peak(want);
    assert!(p > 0.0, "{what}: all zero");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!(
            (g - w).abs() <= tol * p,
            "{what} {}: {g:e} vs {w:e} (peak {p:e})",
            i + 1
        );
    }
}

/// AVL's matrix rows (the dump's sampled rows) times AVL's circulation
/// equal VOLAR's right-hand side on those rows, to 1e-10 of the largest
/// term of the row's sum or of the right-hand side.
fn rhs_matches_avl_rows(what: &str, d: &SolverDump, rhs: &[f64], gam: &[f64]) {
    let scale = peak(rhs);
    for (i, row) in &d.rows {
        let mut sum = 0.0;
        let mut size = 0.0f64;
        for (a, g) in row.iter().zip(gam) {
            sum += a * g;
            size = size.max((a * g).abs());
        }
        let want = rhs[i - 1];
        assert!(
            (sum - want).abs() <= 1e-10 * size.max(scale),
            "{what}: row {i}: A GAM = {sum:e}, VOLAR right-hand side {want:e}"
        );
    }
}

#[test]
fn gdcalc_at_two_flight_states_is_avls() {
    let (mut controls, mut designs) = (0, 0);
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        assert_eq!(d.gdcalc.len(), 2, "{case}: GDCALC states");
        // State 1 is GAMSUM's state.
        assert_eq!(d.gdcalc[0].state, d.state.unwrap(), "{case}");
        let c = setup(case, &d);
        for (k, g) in d.gdcalc.iter().enumerate() {
            let st = g.state;
            // The dump's VINF is AVL's VINFAB at its alpha and beta.
            let fs = vinfab(st.alpha, st.beta).v;
            for (ours, avl) in [fs.x, fs.y, fs.z].into_iter().zip(st.vinf) {
                let ok = if volar_testdata::GLIBC_MATH {
                    ours.to_bits() == avl.to_bits()
                } else {
                    (ours - avl).abs() <= 1e-15
                };
                assert!(ok, "{case}: state {}: VINF {ours:e} vs {avl:e}", k + 1);
            }
            let flow = Flow {
                vinf: v3(st.vinf),
                wrot: v3(st.wrot),
            };
            let bodies = c.bodies.as_deref();
            let gd = control_state_solutions(&c.mesh, &c.aic, c.xyzref, bodies, &flow).unwrap();
            assert_eq!(
                (gd.len(), g.gam_d.len()),
                (d.ncontrol, d.ncontrol),
                "{case}"
            );
            for (n, (ours, avl)) in gd.iter().zip(&g.gam_d).enumerate() {
                let what = format!("{case}: state {}: GAM_D({})", k + 1, n + 1);
                close(&what, ours, avl, 1e-10);
                let rhs = control_state_rhs(&c.mesh, &c.aic.lvnc, c.xyzref, bodies, &flow, n);
                rhs_matches_avl_rows(&what, &d, &rhs, avl);
                controls += 1;
            }
            let gg = design_state_solutions(&c.mesh, &c.aic, c.xyzref, bodies, &flow).unwrap();
            assert_eq!((gg.len(), g.gam_g.len()), (d.ndesign, d.ndesign), "{case}");
            for (n, (ours, avl)) in gg.iter().zip(&g.gam_g).enumerate() {
                let what = format!("{case}: state {}: GAM_G({})", k + 1, n + 1);
                close(&what, ours, avl, 1e-10);
                let rhs = design_state_rhs(&c.mesh, &c.aic.lvnc, c.xyzref, bodies, &flow, n);
                rhs_matches_avl_rows(&what, &d, &rhs, avl);
                designs += 1;
            }
        }
        // AVL's GDCALC and GAMSUM agree at the first state.
        for (n, (a, b)) in d.gdcalc[0].gam_d.iter().zip(&d.gam_d_state).enumerate() {
            close(
                &format!("{case}: GDCALC vs GAMSUM GAM_D({})", n + 1),
                a,
                b,
                1e-10,
            );
        }
        for (n, (a, b)) in d.gdcalc[0].gam_g.iter().zip(&d.gam_g_state).enumerate() {
            close(
                &format!("{case}: GDCALC vs GAMSUM GAM_G({})", n + 1),
                a,
                b,
                1e-10,
            );
        }
    }
    // Two states of vanilla 4, plane 3, bd 2, b737 5, supra 4 controls;
    // testdes 5 and supra 1 design variables.
    assert_eq!(controls, 2 * (4 + 3 + 2 + 5 + 4));
    assert_eq!(designs, 2 * (5 + 1));
}

/// Unit-solution derivatives `[n][u][j]`.
type UnitDerivs = Vec<[Vec<f64>; UNITS]>;

/// supra: the only sample with a body, controls and a design variable.
fn supra() -> &'static (Case, UnitDerivs, UnitDerivs) {
    static S: std::sync::OnceLock<(Case, UnitDerivs, UnitDerivs)> = std::sync::OnceLock::new();
    S.get_or_init(|| {
        let d = reference_solver("supra").unwrap();
        let c = setup("supra", &d);
        let b = c.bodies.as_deref();
        let gud = control_unit_solutions(&c.mesh, &c.aic, c.xyzref, b).unwrap();
        let gug = design_unit_solutions(&c.mesh, &c.aic, c.xyzref, b).unwrap();
        (c, gud, gug)
    })
}

/// `sum_u gam_u[u][j] * weight[u]`, as GAMSUM sums the unit solutions.
fn unit_sum(gam_u: &[Vec<f64>; UNITS], flow: &Flow) -> Vec<f64> {
    let (v, w) = (flow.vinf, flow.wrot);
    let weights = [v.x, v.y, v.z, w.x, w.y, w.z];
    (0..gam_u[0].len())
        .map(|j| (0..UNITS).map(|u| gam_u[u][j] * weights[u]).sum())
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// GDCALC is linear in the state: at any VINF and WROT its solution is
    /// the unit solutions' derivatives weighted by the state (GAMSUM's
    /// route), for supra's controls and design variable, with its body.
    #[test]
    fn gdcalc_equals_the_weighted_unit_solutions(
        v in prop::array::uniform3(-1.0f64..1.0),
        w in prop::array::uniform3(-0.5f64..0.5),
    ) {
        prop_assume!(v.iter().chain(&w).any(|x| x.abs() > 1e-3));
        let (c, gud, gug) = supra();
        let flow = Flow { vinf: v3(v), wrot: v3(w) };
        let b = c.bodies.as_deref();
        let gd = control_state_solutions(&c.mesh, &c.aic, c.xyzref, b, &flow).unwrap();
        for (n, (ours, units)) in gd.iter().zip(gud).enumerate() {
            let want = unit_sum(units, &flow);
            let p = peak(&want);
            for (j, (g, s)) in ours.iter().zip(&want).enumerate() {
                prop_assert!((g - s).abs() <= 1e-10 * p, "GAM_D({}) {}: {g:e} vs {s:e}", n + 1, j + 1);
            }
        }
        let gg = design_state_solutions(&c.mesh, &c.aic, c.xyzref, b, &flow).unwrap();
        for (n, (ours, units)) in gg.iter().zip(gug).enumerate() {
            let want = unit_sum(units, &flow);
            let p = peak(&want);
            for (j, (g, s)) in ours.iter().zip(&want).enumerate() {
                prop_assert!((g - s).abs() <= 1e-10 * p, "GAM_G({}) {}: {g:e} vs {s:e}", n + 1, j + 1);
            }
        }
    }

    /// The right-hand side is odd in the state: flipping VINF and WROT
    /// flips every entry exactly (no term is left out of the sign).
    #[test]
    fn rhs_is_odd_in_the_state(
        v in prop::array::uniform3(-1.0f64..1.0),
        w in prop::array::uniform3(-0.5f64..0.5),
    ) {
        let (c, _, _) = supra();
        let b = c.bodies.as_deref();
        let plus = Flow { vinf: v3(v), wrot: v3(w) };
        let minus = Flow {
            vinf: v3([-v[0], -v[1], -v[2]]),
            wrot: v3([-w[0], -w[1], -w[2]]),
        };
        for n in 0..c.mesh.n_controls {
            let a = control_state_rhs(&c.mesh, &c.aic.lvnc, c.xyzref, b, &plus, n);
            let m = control_state_rhs(&c.mesh, &c.aic.lvnc, c.xyzref, b, &minus, n);
            for (x, y) in a.iter().zip(&m) {
                prop_assert_eq!(*x, -*y);
            }
        }
    }
}

#[test]
fn rhs_is_zero_without_a_flow_and_on_no_equation_rows() {
    let (c, _, _) = supra();
    let still = Flow {
        vinf: Vec3::new(0.0, 0.0, 0.0),
        wrot: Vec3::new(0.0, 0.0, 0.0),
    };
    let b = c.bodies.as_deref();
    for n in 0..c.mesh.n_controls {
        let r = control_state_rhs(&c.mesh, &c.aic.lvnc, c.xyzref, b, &still, n);
        assert!(r.iter().all(|x| *x == 0.0), "control {n}");
    }
    // A surface that ignores the freestream (NOALBE) gets zero right-hand
    // sides without bodies, and only the bodies' part with them.
    let flow = Flow {
        vinf: Vec3::new(0.9, -0.1, 0.3),
        wrot: Vec3::new(0.2, -0.3, 0.1),
    };
    let mut m2 = c.mesh.clone();
    for v in &mut m2.vortices {
        v.sees_freestream = false;
    }
    for n in 0..c.mesh.n_controls {
        let r = control_state_rhs(&m2, &c.aic.lvnc, c.xyzref, None, &flow, n);
        assert!(r.iter().all(|x| *x == 0.0), "NOALBE control {n}");
        let with = control_state_rhs(&m2, &c.aic.lvnc, c.xyzref, b, &flow, n);
        assert!(
            with.iter().any(|x| *x != 0.0),
            "NOALBE control {n}: body part"
        );
        // The body part alone, written out: -ENC_D . sum_u WCSRD_U(u) x_u.
        let w = b.unwrap();
        let (vi, wr) = (flow.vinf, flow.wrot);
        let x = [vi.x, vi.y, vi.z, wr.x, wr.y, wr.z];
        for (i, (v, got)) in m2.vortices.iter().zip(&with).enumerate() {
            if !c.aic.lvnc[i] {
                continue;
            }
            let mut q = [0.0f64; 3];
            for (k, qk) in q.iter_mut().enumerate() {
                for u in 0..UNITS {
                    let wu = w[i * UNITS + u];
                    *qk += [wu.x, wu.y, wu.z][k] * x[u];
                }
            }
            let e = v.normal_control_d[n];
            let want = -(e.x * q[0] + e.y * q[1] + e.z * q[2]);
            assert_eq!(
                got.to_bits(),
                want.to_bits(),
                "NOALBE control {n}, vortex {i}"
            );
        }
    }
    // A row without a V.n equation gets 0, whatever its normal; the
    // other rows are unchanged.
    let lvnc: Vec<bool> = (0..c.aic.lvnc.len()).map(|i| i % 3 != 1).collect();
    let mut gated = 0;
    for n in 0..c.mesh.n_controls {
        let all = control_state_rhs(&c.mesh, &c.aic.lvnc, c.xyzref, b, &flow, n);
        let some = control_state_rhs(&c.mesh, &lvnc, c.xyzref, b, &flow, n);
        for ((a, s), eq) in all.iter().zip(&some).zip(&lvnc) {
            if *eq {
                assert_eq!(a.to_bits(), s.to_bits());
            } else {
                assert_eq!(*s, 0.0);
                gated += usize::from(*a != 0.0);
            }
        }
    }
    assert!(
        gated > 100,
        "{gated} gated rows with a nonzero right-hand side"
    );
    // b737's no-wake surfaces: the sum(Gamma) = 0 rows get 0.
    let d = reference_solver("b737").unwrap();
    let c = setup("b737", &d);
    let st = d.gdcalc[1].state;
    let flow = Flow {
        vinf: v3(st.vinf),
        wrot: v3(st.wrot),
    };
    let off = c.aic.lvnc.iter().filter(|e| !**e).count();
    assert!(off > 0, "b737 has no-wake rows");
    for n in 0..c.mesh.n_controls {
        let r = control_state_rhs(&c.mesh, &c.aic.lvnc, c.xyzref, None, &flow, n);
        for (x, eq) in r.iter().zip(&c.aic.lvnc) {
            if !eq {
                assert_eq!(*x, 0.0);
            }
        }
    }
}

#[test]
#[should_panic(expected = "control 4 of 4")]
fn control_out_of_range_panics() {
    let (c, _, _) = supra();
    let flow = Flow {
        vinf: Vec3::new(1.0, 0.0, 0.0),
        wrot: Vec3::new(0.0, 0.0, 0.0),
    };
    control_state_rhs(&c.mesh, &c.aic.lvnc, c.xyzref, None, &flow, 4);
}
