//! T081: the circulation at a flight state (AVL's `GAMSUM`) equals AVL
//! 3.52's at alpha 5 deg, beta -2 deg, WROT (0.12, -0.05, 0.03) and
//! DELCON(n) = 0.5 n - 1 (`reference/outputs/<case>/solver.txt`, T077) for
//! `vanilla`, `plane`, `bd`, `b737`, and with DELDES(n) = 0.25 n for
//! `testdes` and `supra` (T315): `GAM`, `GAM_U`, `GAM_D` and `GAM_G` on every
//! vortex to 1e-10 of each array's largest value, built from RAVL's own unit
//! solutions; bd's source and doublet strengths `SRC`, `DBL` on every node
//! slot bit for bit on Linux (they need no solve); off Linux, where libm
//! rounds differently, to 1e-12 of the body's largest strength (a
//! cancellation residue of 1e-14 can differ in every digit; approved by
//! Kaishi on 2026-12-06, as for body_chain_port). With AVL's own unit
//! solutions as input, `GAMSUM` itself is bit for bit on Linux.

use ravl_aero::{
    Flow, UNITS, body_lines, body_strengths, body_velocities, control_unit_solutions, core_size,
    design_unit_solutions, gamsum, image_planes, normalwash_aic, prandtl_glauert, source_core,
    unit_solutions, vinfab,
};
use ravl_geom::Vec3;
use ravl_geom::input::load_avl_bytes;
use ravl_geom::mesh::Mesh;
use ravl_testdata::{
    EXTRA_SOLVER_CASES, SOLVER_CASES, noise_unit_floor, reference_solver, runs_dir,
};

fn load(case: &str) -> (ravl_io::avl::AvlFile, Mesh) {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = ravl_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    (file, mesh)
}

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn exact(what: &str, got: f64, want: f64) {
    let ok = if ravl_testdata::GLIBC_MATH {
        got.to_bits() == want.to_bits()
    } else {
        (got - want).abs() <= 1e-12 * want.abs().max(1e-300)
    };
    assert!(ok, "{what}: {got:e} vs {want:e}");
}

fn close(what: &str, got: &[f64], want: impl Iterator<Item = f64>) {
    close_unit(what, got, want, 0.0);
}

/// [`close`] for one unit of several whose largest peak is `largest`: off
/// glibc, a unit of rounding noise (h's side velocity) is checked against
/// Kaishi's absolute floor ([`noise_unit_floor`], T820).
fn close_unit(what: &str, got: &[f64], want: impl Iterator<Item = f64>, largest: f64) {
    let want: Vec<f64> = want.collect();
    assert_eq!(got.len(), want.len(), "{what}");
    let peak = want.iter().fold(0.0f64, |a, w| a.max(w.abs()));
    let tol = match noise_unit_floor(peak, largest) {
        Some(floor) if !ravl_testdata::GLIBC_MATH => floor,
        _ => 1e-10 * peak,
    };
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        assert!(
            (g - w).abs() <= tol,
            "{what} {}: {g:e} vs {w:e}",
            i + 1
        );
    }
}

/// The GAMSUM checks of one sample; returns its number of body node slots.
fn check_gamsum(case: &str) -> usize {
    let mut src_slots = 0;
    {
        let d = reference_solver(case).unwrap();
        let st = d.state.unwrap();
        // The dump's VINF is AVL's VINFAB at its alpha and beta.
        let fs = vinfab(st.alpha, st.beta).v;
        for (g, w) in [fs.x, fs.y, fs.z].into_iter().zip(st.vinf) {
            exact(&format!("{case}: VINF"), g, w);
        }
        let flow = Flow {
            vinf: v3(st.vinf),
            wrot: v3(st.wrot),
        };
        let (file, m) = load(case);
        let beta = prandtl_glauert(file.header.mach).unwrap();
        let planes = image_planes(&file.header);
        let aic = normalwash_aic(&m, beta, &planes, &core_size(&file.header));
        let r = file.header.xyz_ref;
        let srcore = source_core(&file.header);
        let wc = body_velocities(&m, beta, &planes, srcore, v3(r)).at_control;
        let bodies = (d.nbody > 0).then_some(wc.as_slice());
        let g0 = unit_solutions(&m, &aic, r, bodies).unwrap();
        let gd = control_unit_solutions(&m, &aic, r, bodies).unwrap();
        let gg = design_unit_solutions(&m, &aic, r, bodies).unwrap();
        assert_eq!((gg.len(), d.deldes.len()), (d.ndesign, d.ndesign), "{case}");
        for (n, x) in d.deldes.iter().enumerate() {
            assert_eq!(*x, 0.25 * (n + 1) as f64, "{case}: DELDES({})", n + 1);
        }
        let c = gamsum(&g0, &gd, &gg, &d.delcon, &d.deldes, &flow);
        close(
            &format!("{case}: GAM"),
            &c.gam,
            d.gam_state.iter().map(|g| g.0),
        );
        let largest = d
            .gam_state
            .iter()
            .flat_map(|g| g.1.iter())
            .fold(0.0f64, |a, x| a.max(x.abs()));
        for u in 0..UNITS {
            close_unit(
                &format!("{case}: GAM_U({u})"),
                &c.gam_u[u],
                d.gam_state.iter().map(|g| g.1[u]),
                largest,
            );
        }
        assert_eq!(c.gam_d.len(), d.ncontrol);
        for (n, (ours, avl)) in c.gam_d.iter().zip(&d.gam_d_state).enumerate() {
            close(
                &format!("{case}: GAM_D({})", n + 1),
                ours,
                avl.iter().copied(),
            );
        }
        assert_eq!(c.gam_g.len(), d.ndesign);
        for (n, (ours, avl)) in c.gam_g.iter().zip(&d.gam_g_state).enumerate() {
            close(
                &format!("{case}: GAM_G({})", n + 1),
                ours,
                avl.iter().copied(),
            );
        }

        // GAMSUM alone, from AVL's own unit solutions: bit for bit.
        let avl_g0: [Vec<f64>; UNITS] =
            std::array::from_fn(|u| d.gam.iter().map(|g| g[u]).collect());
        let avl_gd: Vec<[Vec<f64>; UNITS]> = d
            .gam_d
            .iter()
            .map(|n| std::array::from_fn(|u| n.iter().map(|g| g[u]).collect()))
            .collect();
        let avl_gg: Vec<[Vec<f64>; UNITS]> = d
            .gam_g
            .iter()
            .map(|n| std::array::from_fn(|u| n.iter().map(|g| g[u]).collect()))
            .collect();
        let a = gamsum(&avl_g0, &avl_gd, &avl_gg, &d.delcon, &d.deldes, &flow);
        for (i, (g, w)) in a.gam.iter().zip(&d.gam_state).enumerate() {
            exact(&format!("{case}: GAM({})", i + 1), *g, w.0);
            for u in 0..UNITS {
                exact(
                    &format!("{case}: GAM_U({},{u})", i + 1),
                    a.gam_u[u][i],
                    w.1[u],
                );
            }
        }
        for (n, (ours, avl)) in a.gam_d.iter().zip(&d.gam_d_state).enumerate() {
            for (i, (g, w)) in ours.iter().zip(avl).enumerate() {
                exact(&format!("{case}: GAM_D({},{})", i + 1, n + 1), *g, *w);
            }
        }
        assert_eq!(a.gam_g.len(), d.gam_g_state.len());
        for (n, (ours, avl)) in a.gam_g.iter().zip(&d.gam_g_state).enumerate() {
            for (i, (g, w)) in ours.iter().zip(avl).enumerate() {
                exact(&format!("{case}: GAM_G({},{})", i + 1, n + 1), *g, *w);
            }
        }

        // Body strengths on every node slot (stray slots stay zero).
        let lines = body_lines(&m, beta, v3(r), planes.iysym);
        let s = body_strengths(&lines, &flow);
        let mut slots = vec![None; m.body_nodes.len()];
        // Each slot's body: AVL's largest SRC or DBL magnitude on it.
        let mut scale = vec![0.0f64; m.body_nodes.len()];
        for (b, seg) in m.bodies.iter().zip(&s) {
            let range = b.first_node..b.first_node + seg.len();
            let peak = d.src[range.clone()].iter().fold(0.0f64, |a, (src, dbl)| {
                dbl.iter().fold(a.max(src.abs()), |a, x| a.max(x.abs()))
            });
            for (l, x) in seg.iter().enumerate() {
                slots[b.first_node + l] = Some(*x);
            }
            for sc in &mut scale[range] {
                *sc = peak;
            }
        }
        assert_eq!(slots.len(), d.src.len(), "{case}: NLNODE");
        let strength = |what: &str, got: f64, want: f64, peak: f64| {
            let ok = if ravl_testdata::GLIBC_MATH {
                got.to_bits() == want.to_bits()
            } else {
                (got - want).abs() <= 1e-12 * peak
            };
            assert!(ok, "{what}: {got:e} vs {want:e} (body peak {peak:e})");
        };
        for (l, (got, (src, dbl))) in slots.iter().zip(&d.src).enumerate() {
            let x = got.unwrap_or_default();
            let peak = scale[l];
            strength(&format!("{case}: SRC({})", l + 1), x.source, *src, peak);
            for (k, (g, w)) in x.doublet.iter().zip(dbl).enumerate() {
                strength(&format!("{case}: DBL({k},{})", l + 1), *g, *w, peak);
            }
            src_slots += 1;
        }
    }
    src_slots
}

#[test]
fn circulation_at_a_flight_state_is_avls() {
    let src_slots: usize = SOLVER_CASES.iter().map(|c| check_gamsum(c)).sum();
    // bd's 12 node slots and supra's 28.
    assert_eq!(src_slots, 12 + 28);
}

/// T815, T816, T817: the same checks on the samples AVL solves without
/// trim (up to 1618 vortices).
#[test]
fn circulation_of_the_extra_samples_is_avls() {
    let slots: Vec<usize> = EXTRA_SOLVER_CASES.iter().map(|c| check_gamsum(c)).collect();
    // Only sub (24 node slots) and supra-big (42) have a body.
    let mut want = vec![0; EXTRA_SOLVER_CASES.len()];
    want[EXTRA_SOLVER_CASES.iter().position(|c| *c == "sub").unwrap()] = 24;
    want[EXTRA_SOLVER_CASES
        .iter()
        .position(|c| *c == "supra-big")
        .unwrap()] = 42;
    assert_eq!(slots, want);
}
