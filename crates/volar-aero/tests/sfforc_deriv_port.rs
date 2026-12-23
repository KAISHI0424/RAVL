//! T323: SFFORC's force sensitivities per unit component (`_U`), control
//! (`_D`) and design variable (`_G`), summed per strip (`CFST_*`,
//! `CMST_*`, `CLST_*`, `CDST_*`, `CYST_*`, `CNC_*`) and per surface
//! (`CFS_*`, `CMS_*`, `CLS_*`, `CDS_*`, `CYS_*`), against the `FSTRU`,
//! `FSTRD`, `FSTRG`, `FSURU`, `FSURD`, `FSURG` rows of
//! `reference/outputs/<case>/solver.txt`.
//!
//! - From VOLAR's own pipeline: every strip and surface of the six samples,
//!   every variable, equals AVL's to 1e-10 of that variable's largest
//!   value of each quantity.
//! - From AVL's own strip rows, the surface sums are bit for bit.
//! - Each variable's strip sum is [`strip_force`] and [`stability_force`]
//!   applied to that variable's `FGAM_*`, bit for bit.
//! - The totals add exactly the surfaces that count (`LFLOAD`).

use volar_aero::{
    Derivs, Flow, LoadsDeriv, References, StripDeriv, VortexForce, body_velocities,
    control_unit_solutions, core_size, derivs_totals, design_unit_solutions, gamsum, image_planes,
    normalwash_aic, prandtl_glauert, source_core, stability_force, strip_derivs, strip_force,
    strips_derivs, surfaces_derivs, unit_solutions, velocity_matrices, velsum, vortex_forces,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{DerivRow, ForceRow, SOLVER_CASES, SolverDump, reference_solver, runs_dir};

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

/// Picks one variable's `FGAM_*` from a vortex's forces.
type Pick = Box<dyn Fn(&VortexForce) -> Vec3>;

/// VOLAR's vortex forces at the dump's flight state.
fn pipeline(case: &str, d: &SolverDump) -> (volar_io::avl::AvlFile, Mesh, Vec<VortexForce>) {
    let st = d.state.unwrap();
    let flow = Flow {
        vinf: v3(st.vinf),
        wrot: v3(st.wrot),
    };
    let (file, m) = load(case);
    let beta = prandtl_glauert(file.header.mach).unwrap();
    let planes = image_planes(&file.header);
    let core = core_size(&file.header);
    let aic = normalwash_aic(&m, beta, &planes, &core);
    let r = file.header.xyz_ref;
    let bv = body_velocities(&m, beta, &planes, source_core(&file.header), v3(r));
    let bodies = (d.nbody > 0).then_some(&bv);
    let wc = bodies.map(|b| b.at_control.as_slice());
    let g0 = unit_solutions(&m, &aic, r, wc).unwrap();
    let gd = control_unit_solutions(&m, &aic, r, wc).unwrap();
    let gg = design_unit_solutions(&m, &aic, r, wc).unwrap();
    let circ = gamsum(&g0, &gd, &gg, &d.delcon, &d.deldes, &flow);
    let mats = velocity_matrices(&m, beta, &planes, &core);
    let vel = velsum(&mats, &circ, bodies, &flow);
    let f = vortex_forces(&m, &circ, &vel, &flow, r);
    (file, m, f)
}

fn strip_values(s: &StripDeriv) -> [f64; 10] {
    [
        s.cf.x, s.cf.y, s.cf.z, s.cm.x, s.cm.y, s.cm.z, s.cl, s.cd, s.cy, s.cnc,
    ]
}

fn strip_row(r: &DerivRow) -> [f64; 10] {
    let f = &r.force;
    [
        f.cf[0], f.cf[1], f.cf[2], f.cm[0], f.cm[1], f.cm[2], f.cl, f.cd, f.cy, r.cnc,
    ]
}

fn surface_values(s: &LoadsDeriv) -> [f64; 9] {
    [
        s.cf.x, s.cf.y, s.cf.z, s.cm.x, s.cm.y, s.cm.z, s.cl, s.cd, s.cy,
    ]
}

fn surface_row(f: &ForceRow) -> [f64; 9] {
    [
        f.cf[0], f.cf[1], f.cf[2], f.cm[0], f.cm[1], f.cm[2], f.cl, f.cd, f.cy,
    ]
}

/// The dump's tables per variable kind, as (name, table).
fn kinds<T>(u: &[Vec<T>], d: &[Vec<T>], g: &[Vec<T>]) -> [(&'static str, Vec<Vec<T>>); 3]
where
    T: Clone,
{
    [("U", u.to_vec()), ("D", d.to_vec()), ("G", g.to_vec())]
}

/// VOLAR's entries per variable kind: `per_item[item].u/d/g[n]` regrouped
/// as `[kind][n][item]`.
fn regroup<T: Clone>(per_item: &[Derivs<T>]) -> [Vec<Vec<T>>; 3] {
    let Some(first) = per_item.first() else {
        return [Vec::new(), Vec::new(), Vec::new()];
    };
    let col = |pick: &dyn Fn(&Derivs<T>) -> Vec<T>, count: usize| -> Vec<Vec<T>> {
        (0..count)
            .map(|n| per_item.iter().map(|x| pick(x)[n].clone()).collect())
            .collect()
    };
    [
        col(&|x| x.u.to_vec(), first.u.len()),
        col(&|x| x.d.clone(), first.d.len()),
        col(&|x| x.g.clone(), first.g.len()),
    ]
}

/// `ours[n][j]` against `avl[n][j]`: each quantity to `tol` of its peak
/// over the items of variable `n`.
fn compare<const K: usize>(
    what: &str,
    ours: &[Vec<[f64; K]>],
    avl: &[Vec<[f64; K]>],
    tol: Option<f64>,
) -> usize {
    assert_eq!(ours.len(), avl.len(), "{what}: variables");
    let mut n_checked = 0;
    for (n, (o, a)) in ours.iter().zip(avl).enumerate() {
        assert_eq!(o.len(), a.len(), "{what} {}: items", n + 1);
        for k in 0..K {
            let peak = a.iter().map(|r| r[k].abs()).fold(0.0f64, f64::max);
            for (j, (x, y)) in o.iter().zip(a).enumerate() {
                let ok = match tol {
                    Some(t) => (x[k] - y[k]).abs() <= t * peak,
                    None => x[k].to_bits() == y[k].to_bits(),
                };
                assert!(
                    ok,
                    "{what} variable {} item {} value {k}: {:e} vs {:e} (peak {peak:e})",
                    n + 1,
                    j + 1,
                    x[k],
                    y[k]
                );
            }
        }
        n_checked += o.len();
    }
    n_checked
}

#[test]
fn sensitivities_at_a_flight_state_are_avls() {
    let (mut strips, mut surfaces) = (0, 0);
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m, f) = pipeline(case, &d);
        let alpha = d.state.unwrap().alpha;
        let sd = strips_derivs(&m, &f, file.header.xyz_ref, alpha);
        let fd = surfaces_derivs(&m, &sd, refs_of(&file));
        let ours_s = regroup(&sd);
        let ours_f = regroup(&fd);
        let avl_s = kinds(&d.strip_u, &d.strip_d, &d.strip_g);
        let avl_f = kinds(&d.surface_u, &d.surface_d, &d.surface_g);
        for ((name, a), o) in avl_s.iter().zip(&ours_s) {
            let o: Vec<Vec<_>> = o
                .iter()
                .map(|v| v.iter().map(strip_values).collect())
                .collect();
            let a: Vec<Vec<_>> = a
                .iter()
                .map(|v| v.iter().map(strip_row).collect())
                .collect();
            strips += compare(&format!("{case} FSTR{name}"), &o, &a, Some(1e-10));
        }
        for ((name, a), o) in avl_f.iter().zip(&ours_f) {
            let o: Vec<Vec<_>> = o
                .iter()
                .map(|v| v.iter().map(surface_values).collect())
                .collect();
            let a: Vec<Vec<_>> = a
                .iter()
                .map(|v| v.iter().map(surface_row).collect())
                .collect();
            surfaces += compare(&format!("{case} FSUR{name}"), &o, &a, Some(1e-10));
        }
    }
    // Strips x (6 + controls + designs) and surfaces likewise.
    let s = 41 * 10 + 56 * 9 + 83 * 8 + 137 * 11 + 16 * 11 + 88 * 11;
    let f = 5 * 10 + 5 * 9 + 5 * 8 + 11 * 11 + 11 + 7 * 11;
    assert_eq!((strips, surfaces), (s, f));
}

/// AVL's strip rows as VOLAR's strip sensitivities (the quarter-chord
/// moment is not dumped and not used by the sums).
fn avl_strip_derivs(d: &SolverDump) -> Vec<Derivs<StripDeriv>> {
    let conv = |r: &DerivRow| StripDeriv {
        cf: v3(r.force.cf),
        cm_c4: Vec3::ZERO,
        cm: v3(r.force.cm),
        cnc: r.cnc,
        cl: r.force.cl,
        cd: r.force.cd,
        cy: r.force.cy,
    };
    (0..d.strip_forces.len())
        .map(|j| Derivs {
            u: std::array::from_fn(|n| conv(&d.strip_u[n][j])),
            d: d.strip_d.iter().map(|t| conv(&t[j])).collect(),
            g: d.strip_g.iter().map(|t| conv(&t[j])).collect(),
        })
        .collect()
}

#[test]
fn from_avls_own_strip_rows_the_surface_sums_are_bit_for_bit() {
    let mut surfaces = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let fd = surfaces_derivs(&m, &avl_strip_derivs(&d), refs_of(&file));
        let ours = regroup(&fd);
        let avl = kinds(&d.surface_u, &d.surface_d, &d.surface_g);
        for ((name, a), o) in avl.iter().zip(&ours) {
            let o: Vec<Vec<_>> = o
                .iter()
                .map(|v| v.iter().map(surface_values).collect())
                .collect();
            let a: Vec<Vec<_>> = a
                .iter()
                .map(|v| v.iter().map(surface_row).collect())
                .collect();
            let tol = volar_testdata::exact_match_tol();
            surfaces += compare(&format!("{case} FSUR{name}"), &o, &a, tol);
        }
    }
    assert_eq!(surfaces, 5 * 10 + 5 * 9 + 5 * 8 + 11 * 11 + 11 + 7 * 11);
}

#[test]
fn each_variable_sums_like_the_force_itself() {
    let mut n = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m, f) = pipeline(case, &d);
        let alpha = d.state.unwrap().alpha;
        let r = file.header.xyz_ref;
        for s in &m.strips {
            let k = s.first_vortex..s.first_vortex + s.n_vortices;
            let vs = &m.vortices[k.clone()];
            let ds = strip_derivs(s, vs, &f[k.clone()], r, alpha);
            let picks: Vec<(StripDeriv, Pick)> = (0..6)
                .map(|u| {
                    let b: Pick = Box::new(move |x| x.force_u[u]);
                    (ds.u[u], b)
                })
                .chain(ds.d.iter().enumerate().map(|(c, &x)| {
                    let b: Pick = Box::new(move |y| y.force_d[c]);
                    (x, b)
                }))
                .chain(ds.g.iter().enumerate().map(|(c, &x)| {
                    let b: Pick = Box::new(move |y| y.force_g[c]);
                    (x, b)
                }))
                .collect();
            for (got, pick) in picks {
                let swapped: Vec<VortexForce> = f[k.clone()]
                    .iter()
                    .map(|x| VortexForce {
                        force: pick(x),
                        ..x.clone()
                    })
                    .collect();
                let want = strip_force(s, vs, &swapped, r);
                let st = stability_force(want.cf, alpha);
                assert_eq!(got.cf, want.cf, "{case}");
                assert_eq!(got.cm_c4, want.cm_c4, "{case}");
                assert_eq!(got.cm, want.cm, "{case}");
                assert_eq!(got.cnc.to_bits(), want.cnc.to_bits(), "{case}");
                assert_eq!(
                    [got.cl, got.cd, got.cy].map(f64::to_bits),
                    [st.cl, st.cd, st.cy].map(f64::to_bits),
                    "{case}"
                );
                n += 1;
            }
        }
    }
    assert_eq!(n, 41 * 10 + 56 * 9 + 83 * 8 + 137 * 11 + 16 * 11 + 88 * 11);
}

#[test]
fn totals_add_exactly_the_loaded_surfaces() {
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, mut m) = load(case);
        let fd = surfaces_derivs(&m, &avl_strip_derivs(&d), refs_of(&file));
        let written = |m: &Mesh| -> Vec<[f64; 9]> {
            let nvar = 6 + fd[0].d.len() + fd[0].g.len();
            let mut t = vec![[0.0f64; 9]; nvar];
            for (sf, x) in m.surfaces.iter().zip(&fd) {
                if !sf.in_total_loads {
                    continue;
                }
                for (a, y) in t.iter_mut().zip(x.u.iter().chain(&x.d).chain(&x.g)) {
                    for (p, q) in a.iter_mut().zip(surface_values(y)) {
                        *p += q;
                    }
                }
            }
            t
        };
        let flat = |t: &Derivs<LoadsDeriv>| -> Vec<[u64; 9]> {
            t.u.iter()
                .chain(&t.d)
                .chain(&t.g)
                .map(|x| surface_values(x).map(f64::to_bits))
                .collect()
        };
        let bits = |w: Vec<[f64; 9]>| -> Vec<[u64; 9]> {
            w.into_iter().map(|r| r.map(f64::to_bits)).collect()
        };
        let all = derivs_totals(&m, &fd);
        assert_eq!(flat(&all), bits(written(&m)), "{case}");
        for k in 0..m.surfaces.len() {
            m.surfaces[k].in_total_loads = false;
            let t = derivs_totals(&m, &fd);
            assert_eq!(flat(&t), bits(written(&m)), "{case}");
            assert_ne!(t, all, "{case}: surface {k}");
            m.surfaces[k].in_total_loads = true;
        }
    }
}
