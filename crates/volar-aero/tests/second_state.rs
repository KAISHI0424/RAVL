//! T353: AERO at a second flight state. The solver dumps end with AVL's
//! GAMSUM, VELSUM and AERO at GDCALC's second state (alpha -3 deg, beta
//! 4 deg, `WROT` = (-0.07, 0.09, 0.02), the first state's deflections and
//! design values): the `S2*` rows of `reference/outputs/<case>/solver.txt`.
//! VOLAR's `solve` at that state matches them on every dumped sample:
//!
//! - the state itself: `VINF` from alpha and beta to 1e-15, and the row
//!   equals GDCALC's second `GDSTATE` row bit for bit;
//! - every strip's `CFSTRP`, `CMSTRP` and stability-axis `CLSTRP`,
//!   `CDSTRP`, `CYSTRP` to 1e-12 of the sample's largest value of each;
//! - the totals `CFTOT`, `CMTOT`, `CLTOT`, `CDTOT`, `CYTOT`, `CDVTOT` and
//!   their six unit sensitivities to 1e-12 of each block's largest value;
//! - `DCP` on the sampled vortices to 1e-12 of the largest.
//!
//! 1e-12 holds with glibc's and musl's math library alike.
//!
//! - T821: `DCP_U` (the six unit sensitivities of `DCP`) on the sampled
//!   vortices from `Prepared::vortex_forces` (T831; equal bit for bit to
//!   a fresh chain on every sample) to 1e-12 of each unit's peak; a unit
//!   AVL leaves at exactly zero must be exactly zero here too.
//!
//! - T822: every control's hinge moment `CHINGE` and its unit
//!   sensitivities `CHINGE_U` (`S2HINGE` rows) to 1e-12 of the sample's
//!   largest value of each.
//!
//! - T823: the Trefftz-plane `CLFF`, `CYFF`, `CDFF`, `SPANEF`
//!   (`S2TPFF`) to 1e-12 of the row's largest value.
//!
//! - T825: the totals' control and design sensitivities (`S2TOTD`,
//!   `S2TOTG`) to 1e-12 of each block's largest value of each quantity.
//!
//! - T826: each body's forces (`S2FBODY`: BDFORC's `CFBDY`, `CMBDY`,
//!   `CLBDY`, `CDBDY`, `CYBDY`) to 1e-12 of the sample's largest value of
//!   each.
//!
//! - T827: each surface's forces (`S2SURF`: `CFSURF`, `CMSURF`,
//!   `CLSURF`, `CDSURF`, `CYSURF`, images included) to 1e-12 of the
//!   sample's largest value of each.
//!
//! - T828: each strip's spanloading `CNC` and strip-local loads
//!   (`S2SPAN`: `CL_LSTRP`, `CD_LSTRP`, `CMC4_LSTRP`, `CA_LSTRP`,
//!   `CN_LSTRP`, `CLT_LSTRP`, `CLA_LSTRP`, `CMLE_LSTRP`) to 1e-12 of the
//!   sample's largest value of each.
//!
//! - T829: each strip's viscous drag `CDV_LSTRP` (`S2CDV`) and each
//!   surface's `CDVSURF` (`S2CDVS`): exactly zero without a polar, to
//!   1e-12 of the sample's largest value with one.
//!
//! - T830: the totals and their unit sensitivities at the same state with
//!   a baseline drag `CDREF = 0.02` (`S3TOT`, `S3TOTU`) to 1e-12 of peak;
//!   in AVL's own rows the baseline drag changes only `CF`, `CD`, `CY`,
//!   `CDVTOT` and the u, v, w columns of `CF_U` and `CD_U`, by AERO's
//!   formulas (to 4 units in the last place), and leaves every other value bit for bit.
//!
//! - T832: the totals and their unit sensitivities at a third state far
//!   from zero (alpha 15 deg, beta -10 deg, `WROT` = (0.2, -0.15, 0.1);
//!   `S4TOT`, `S4TOTU`) to 1e-12 of peak.
//!
//! The first state is checked by `aero_totals_port`, `sfforc_*_port` and
//! the FT checks; this one moves alpha and beta to the other sign and
//! turns every rate, so sign slips and swapped axes show.

// Index loops kept: they read like the matrix formulas they check.
#![allow(clippy::needless_range_loop)]

use volar_aero::{
    Flow, OperatingPoint, Prepared, Solution, UNITS, VortexForce, body_velocities,
    control_unit_solutions, core_size, design_unit_solutions, gamsum, image_planes, normalwash_aic,
    prandtl_glauert, solve, source_core, stability_force, strip_forces, strips_derivs,
    strips_local, strips_viscous, unit_solutions, velocity_matrices, velsum, vortex_forces,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{
    EXTRA_SOLVER_CASES, ForceRow, SOLVER_CASES, SolverDump, VISCOUS_CASES, noise_unit_floor,
    reference_solver,
};

type AvlFile = volar_io::avl::AvlFile;

/// Fraction of the largest value each comparison allows.
const TOL: f64 = 1e-12;

/// The fraction of the peak a sample's comparisons allow: [`TOL`], or
/// 1e-11 for `gap` off glibc, whose closely stacked wings amplify libm's
/// last-digit differences to about 3e-12 of the peak (Kaishi, T820,
/// 2026-12-12).
fn rel(case: &str) -> f64 {
    if case == "gap" && !volar_testdata::GLIBC_MATH {
        1e-11
    } else {
        TOL
    }
}

/// Values compared over all 50 samples.
const PINNED_TOTAL: usize = 34_125;

/// `DCP_U` values compared over all samples (T821).
const PINNED_DCP_U: usize = 14_532;

/// Hinge values compared over all samples with controls (T822).
const PINNED_HINGE: usize = 630;

/// Units whose `DCP_U` AVL leaves at exactly zero on every sampled row
/// (0-based: 1 is the side velocity v, as in their unit solutions).
const PINNED_ZERO_UNITS: [(&str, usize); 5] = [
    ("har", 1),
    ("square", 1),
    ("h03", 1),
    ("longwing", 1),
    ("h6", 1),
];

fn load(case: &str) -> (AvlFile, Mesh) {
    let dir = volar_testdata::solver_case_dir(case);
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    (file, mesh)
}

fn all_cases() -> Vec<&'static str> {
    SOLVER_CASES
        .into_iter()
        .chain(VISCOUS_CASES)
        .chain(EXTRA_SOLVER_CASES)
        .collect()
}

fn v(a: Vec3) -> [f64; 3] {
    [a.x, a.y, a.z]
}

fn row_vals(r: &ForceRow) -> [f64; 9] {
    [
        r.cf[0], r.cf[1], r.cf[2], r.cm[0], r.cm[1], r.cm[2], r.cl, r.cd, r.cy,
    ]
}

const NAMES: [&str; 9] = ["CFX", "CFY", "CFZ", "CMX", "CMY", "CMZ", "CL", "CD", "CY"];

/// Compares rows of nine values to `TOL` of each column's largest AVL
/// value. Returns the number of values compared.
fn compare(case: &str, block: &str, ours: &[[f64; 9]], avl: &[[f64; 9]]) -> usize {
    assert_eq!(ours.len(), avl.len(), "{case}: {block} rows");
    let mut n = 0;
    let peaks: Vec<f64> = (0..9)
        .map(|k| avl.iter().fold(0.0f64, |m, r| m.max(r[k].abs())))
        .collect();
    let largest = peaks.iter().fold(0.0f64, |m, p| m.max(*p));
    for k in 0..9 {
        let peak = peaks[k];
        // A column of rounding noise (h's side force) against the block's
        // largest column (Kaishi's T820 rule).
        let tol = noise_unit_floor(peak, largest).unwrap_or(rel(case) * peak);
        for (i, (x, y)) in ours.iter().zip(avl).enumerate() {
            assert!(
                (x[k] - y[k]).abs() <= tol,
                "{case}: {block} row {} {}: {:e} vs {:e} (peak {peak:e})",
                i + 1,
                NAMES[k],
                x[k],
                y[k]
            );
            n += 1;
        }
    }
    n
}

/// VOLAR's solve at the dump's second state.
/// One sample: its name, its dump, and VOLAR's solves at the second state
/// without and with the baseline drag [`CDREF`].
/// Also the mesh and the per-vortex forces at the second state
/// ([`Prepared::vortex_forces`]: what `Solution` does not keep, `DCP_U`
/// and the strip-local loads).
/// Last, the solve at the third state ([`third_point`], T832).
type Solved = (
    &'static str,
    SolverDump,
    Solution,
    Solution,
    Mesh,
    Vec<VortexForce>,
    Solution,
);

/// Every sample's [`Solved`], computed once for all tests and in parallel
/// over the samples (the solves are the slow part in a debug build). Both
/// solves share one [`Prepared`] setup, which equals `solve` bit for bit.
fn solved() -> &'static [Solved] {
    static CACHE: std::sync::OnceLock<Vec<Solved>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| {
        use rayon::prelude::*;
        all_cases()
            .into_par_iter()
            .map(|case| {
                let d = reference_solver(case).unwrap();
                let (file, m) = load(case);
                let point = point_second(case, &file, &d);
                let p = Prepared::new(&file, &m, point.mach, point.xyz_ref, point.xyz_ref)
                    .unwrap_or_else(|e| panic!("{case}: {e}"));
                let run = |cdref: f64| {
                    let point = OperatingPoint {
                        cdref,
                        ..point.clone()
                    };
                    p.solve(&file, &m, &point, &d.deldes)
                        .unwrap_or_else(|e| panic!("{case}: {e}"))
                };
                let (sol, sol_cdref) = (run(0.0), run(CDREF));
                let forces = p
                    .vortex_forces(&m, &point, &d.deldes)
                    .unwrap_or_else(|e| panic!("{case}: {e}"));
                let third = p
                    .solve(&file, &m, &third_point(&point), &d.deldes)
                    .unwrap_or_else(|e| panic!("{case}: {e}"));
                (case, d, sol, sol_cdref, m, forces, third)
            })
            .collect()
    })
}

/// The dump's third state (T832): alpha 15 deg, beta -10 deg, `WROT` =
/// (0.2, -0.15, 0.1), the second state's deflections, no baseline drag.
fn third_point(second: &OperatingPoint) -> OperatingPoint {
    let dtr = std::f64::consts::PI / 180.0;
    OperatingPoint {
        alpha: 15.0 * dtr,
        beta: -10.0 * dtr,
        wrot: Vec3::new(0.2, -0.15, 0.1),
        ..second.clone()
    }
}

/// The operating point of the dump's second state (no baseline drag).
fn point_second(case: &str, file: &AvlFile, d: &SolverDump) -> OperatingPoint {
    let s = d
        .second
        .as_ref()
        .unwrap_or_else(|| panic!("{case}: no S2STATE"));
    assert_eq!(file.header.mach, d.mach, "{case}");
    OperatingPoint {
        alpha: s.state.alpha,
        beta: s.state.beta,
        wrot: Vec3::new(s.state.wrot[0], s.state.wrot[1], s.state.wrot[2]),
        delcon: d.delcon.clone(),
        mach: d.mach,
        xyz_ref: d.xyzref,
        // The dump never runs EXEC, which sets CDREF from the run case;
        // it sets CDREF itself for the S3 rows only.
        cdref: 0.0,
    }
}

#[test]
fn prepared_equals_a_fresh_solve() {
    // The shared setup changes nothing: vanilla and bd (a body) against
    // `solve`, bit for bit.
    for (case, d, sol, _, _, _, _) in solved().iter().filter(|x| ["vanilla", "bd"].contains(&x.0)) {
        let (file, m) = load(case);
        let fresh = solve(&file, &m, &point_second(case, &file, d), &d.deldes).unwrap();
        assert!(fresh == *sol, "{case}");
    }
}

#[test]
fn the_second_state_is_gdcalcs_second() {
    for case in all_cases() {
        let d = reference_solver(case).unwrap();
        let s = d.second.as_ref().unwrap();
        assert_eq!(d.gdcalc.len(), 2, "{case}");
        assert_eq!(s.state, d.gdcalc[1].state, "{case}");
        let (ca, sa) = (s.state.alpha.cos(), s.state.alpha.sin());
        let (cb, sb) = (s.state.beta.cos(), s.state.beta.sin());
        let want = [ca * cb, -sb, sa * cb];
        for k in 0..3 {
            assert!((s.state.vinf[k] - want[k]).abs() <= 1e-15, "{case}");
        }
    }
}

#[test]
fn volars_solve_matches_aero_at_the_second_state() {
    let mut counts = Vec::new();
    for (case, d, sol, _, _, _, _) in solved() {
        let case = *case;
        let s = d.second.as_ref().unwrap();
        for (got, want) in v(sol.flow.vinf).iter().zip(s.state.vinf) {
            assert!((got - want).abs() <= 1e-15, "{case}");
        }
        let mut n = 0;
        // Strips.
        let ours: Vec<[f64; 9]> = sol
            .strips
            .iter()
            .map(|x| {
                let st = stability_force(x.cf, s.state.alpha);
                [
                    x.cf.x, x.cf.y, x.cf.z, x.cm.x, x.cm.y, x.cm.z, st.cl, st.cd, st.cy,
                ]
            })
            .collect();
        let avl: Vec<[f64; 9]> = s.strips.iter().map(row_vals).collect();
        n += compare(case, "S2STRIP", &ours, &avl);
        // Totals and their unit sensitivities.
        let t = &sol.totals;
        let l = &t.loads;
        let total = s.total.unwrap();
        n += compare(
            case,
            "S2TOT",
            &[[
                l.cf.x, l.cf.y, l.cf.z, l.cm.x, l.cm.y, l.cm.z, l.cl, l.cd, l.cy,
            ]],
            &[row_vals(&total.force)],
        );
        assert!(
            (t.cdv - total.cdv).abs() <= TOL * total.cdv.abs(),
            "{case}: CDVTOT {:e} vs {:e}",
            t.cdv,
            total.cdv
        );
        n += 1;
        let ours: Vec<[f64; 9]> = t
            .derivs
            .u
            .iter()
            .map(|x| {
                [
                    x.cf.x, x.cf.y, x.cf.z, x.cm.x, x.cm.y, x.cm.z, x.cl, x.cd, x.cy,
                ]
            })
            .collect();
        let avl: Vec<[f64; 9]> = s.total_u.iter().map(row_vals).collect();
        n += compare(case, "S2TOTU", &ours, &avl);
        // DCP on the sampled vortices.
        let peak = s.dcp.iter().fold(0.0f64, |m, r| m.max(r.1.abs()));
        for &(i, want, _) in &s.dcp {
            let got = sol.dcp[i - 1];
            assert!(
                (got - want).abs() <= rel(case) * peak,
                "{case}: S2DCP {i}: {got:e} vs {want:e}"
            );
            n += 1;
        }
        counts.push((case, n));
    }
    // Every sample: 9 values per strip, 9 + 1 totals, 54 unit values,
    // one DCP per sampled vortex.
    for ((case, n), (_, d, _, _, _, _, _)) in counts.iter().zip(solved()) {
        let s = d.second.as_ref().unwrap();
        assert_eq!(*n, 9 * s.strips.len() + 10 + 54 + s.dcp.len(), "{case}");
    }
    assert_eq!(counts.iter().map(|c| c.1).sum::<usize>(), PINNED_TOTAL);
    assert_eq!(counts.len(), 50);
}

/// A fresh chain at `flow` up to SFFORC's vortex forces, built from the
/// pieces (influence matrices, unit solutions, GAMSUM, VELSUM).
fn fresh_forces(file: &AvlFile, m: &Mesh, d: &SolverDump, flow: &Flow) -> Vec<VortexForce> {
    let beta = prandtl_glauert(file.header.mach).unwrap();
    let planes = image_planes(&file.header);
    let core = core_size(&file.header);
    let aic = normalwash_aic(m, beta, &planes, &core);
    let r = file.header.xyz_ref;
    let bv = body_velocities(m, beta, &planes, source_core(&file.header), v3(r));
    let bodies = (d.nbody > 0).then_some(&bv);
    let wc = bodies.map(|b| b.at_control.as_slice());
    let g0 = unit_solutions(m, &aic, r, wc).unwrap();
    let gd = control_unit_solutions(m, &aic, r, wc).unwrap();
    let gg = design_unit_solutions(m, &aic, r, wc).unwrap();
    let circ = gamsum(&g0, &gd, &gg, &d.delcon, &d.deldes, flow);
    let mats = velocity_matrices(m, beta, &planes, &core);
    let vel = velsum(&mats, &circ, bodies, flow);
    vortex_forces(m, &circ, &vel, flow, r)
}

#[test]
fn prepared_vortex_forces_equal_a_fresh_chain() {
    use rayon::prelude::*;
    let n: usize = solved()
        .par_iter()
        .map(|(case, d, sol, _, m, f, _)| {
            let (file, _) = load(case);
            let fresh = fresh_forces(&file, m, d, &sol.flow);
            assert!(fresh == *f, "{case}");
            f.len()
        })
        .sum();
    assert_eq!(n, solved().iter().map(|x| x.1.nvor).sum::<usize>());
}

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

#[test]
fn dcp_unit_sensitivities_at_the_second_state_are_avls() {
    let mut n = 0;
    let mut zero_units = Vec::new();
    for (case, d, _, _, _, f, _) in solved() {
        let avl = &d.second.as_ref().unwrap().dcp;
        let ours: Vec<[f64; UNITS]> = avl.iter().map(|x| f[x.0 - 1].dcp_u).collect();
        assert_eq!(ours.len(), avl.len(), "{case}");
        let largest = avl
            .iter()
            .flat_map(|x| x.2.iter())
            .fold(0.0f64, |a, x| a.max(x.abs()));
        for u in 0..UNITS {
            let peak = avl.iter().fold(0.0f64, |a, x| a.max(x.2[u].abs()));
            if peak == 0.0 {
                zero_units.push((*case, u));
            }
            // A unit of rounding noise (h's side velocity): Kaishi's floor.
            let tol = noise_unit_floor(peak, largest).unwrap_or(rel(case) * peak);
            for (got, want) in ours.iter().zip(avl) {
                assert!(
                    (got[u] - want.2[u]).abs() <= tol,
                    "{case}: S2DCP {} DCP_U({}): {:e} vs {:e} (peak {peak:e})",
                    want.0,
                    u + 1,
                    got[u],
                    want.2[u]
                );
                n += 1;
            }
        }
    }
    assert_eq!(n, PINNED_DCP_U);
    assert_eq!(zero_units, PINNED_ZERO_UNITS);
}

#[test]
fn hinge_moments_at_the_second_state_are_avls() {
    let mut n = 0;
    let mut with_controls = Vec::new();
    for case in all_cases() {
        let d = reference_solver(case).unwrap();
        let avl = &d.second.as_ref().unwrap().hinge;
        assert_eq!(avl.len(), d.ncontrol, "{case}");
        if avl.is_empty() {
            continue;
        }
        let sol = &solved().iter().find(|x| x.0 == case).unwrap().2;
        assert_eq!(sol.hinges.len(), avl.len(), "{case}");
        // Column 0 is CHINGE, 1..=6 CHINGE_U.
        let row = |v: f64, u: &[f64; UNITS]| -> [f64; 7] {
            std::array::from_fn(|k| if k == 0 { v } else { u[k - 1] })
        };
        let ours: Vec<[f64; 7]> = sol.hinges.iter().map(|h| row(h.value, &h.u)).collect();
        let want: Vec<[f64; 7]> = avl.iter().map(|h| row(h.0, &h.1)).collect();
        let largest = want
            .iter()
            .flat_map(|r| r.iter())
            .fold(0.0f64, |a, x| a.max(x.abs()));
        for k in 0..7 {
            let peak = want.iter().fold(0.0f64, |a, r| a.max(r[k].abs()));
            // A column of rounding noise (h's side velocity): Kaishi's floor.
            let tol = noise_unit_floor(peak, largest).unwrap_or(rel(case) * peak);
            for (l, (x, y)) in ours.iter().zip(&want).enumerate() {
                assert!(
                    (x[k] - y[k]).abs() <= tol,
                    "{case}: S2HINGE {} column {k}: {:e} vs {:e} (peak {peak:e})",
                    l + 1,
                    x[k],
                    y[k]
                );
                n += 1;
            }
        }
        with_controls.push(case);
    }
    assert_eq!(n, PINNED_HINGE);
    // 90 controls on 34 samples.
    assert_eq!(with_controls.len(), 34);
}

#[test]
fn trefftz_plane_at_the_second_state_is_avls() {
    let mut n = 0;
    for (case, d, sol, _, _, _, _) in solved() {
        let want = d.second.as_ref().unwrap().far_field.unwrap();
        let ff = sol.far_field.value;
        let ours = [ff.cl, ff.cy, ff.cd, ff.spanef];
        let avl = [want.cl, want.cy, want.cd, want.spanef];
        let peak = avl.iter().fold(0.0f64, |a, x| a.max(x.abs()));
        for (k, (x, y)) in ours.iter().zip(avl).enumerate() {
            assert!(
                (x - y).abs() <= rel(case) * peak,
                "{case}: S2TPFF {}: {x:e} vs {y:e} (peak {peak:e})",
                ["CLFF", "CYFF", "CDFF", "SPANEF"][k]
            );
            n += 1;
        }
    }
    assert_eq!(n, 4 * 50);
}

#[test]
fn control_and_design_sensitivities_at_the_second_state_are_avls() {
    let vals = |x: &volar_aero::LoadsDeriv| {
        [
            x.cf.x, x.cf.y, x.cf.z, x.cm.x, x.cm.y, x.cm.z, x.cl, x.cd, x.cy,
        ]
    };
    let (mut n, mut blocks) = (0, 0);
    for (case, d, sol, _, _, _, _) in solved() {
        let s = d.second.as_ref().unwrap();
        let t = &sol.totals.derivs;
        assert_eq!(t.d.len(), d.ncontrol, "{case}");
        assert_eq!(t.g.len(), d.ndesign, "{case}");
        for (block, ours, avl) in [("S2TOTD", &t.d, &s.total_d), ("S2TOTG", &t.g, &s.total_g)] {
            if avl.is_empty() {
                continue;
            }
            let ours: Vec<[f64; 9]> = ours.iter().map(vals).collect();
            let avl: Vec<[f64; 9]> = avl.iter().map(row_vals).collect();
            n += compare(case, block, &ours, &avl);
            blocks += 1;
        }
    }
    // 77 controls on 30 samples and 10 design variables on 6: 9 values each.
    assert_eq!((n, blocks), (900, 40));
}

#[test]
fn body_forces_at_the_second_state_are_avls() {
    let (mut n, mut with_bodies) = (0, Vec::new());
    for (case, d, sol, _, _, _, _) in solved() {
        let avl = &d.second.as_ref().unwrap().bodies;
        assert_eq!(avl.len(), d.nbody, "{case}");
        assert_eq!(sol.bodies.len(), d.nbody, "{case}");
        if avl.is_empty() {
            continue;
        }
        let ours: Vec<[f64; 9]> = sol
            .bodies
            .iter()
            .map(|b| {
                [
                    b.cf.x, b.cf.y, b.cf.z, b.cm.x, b.cm.y, b.cm.z, b.cl, b.cd, b.cy,
                ]
            })
            .collect();
        let avl: Vec<[f64; 9]> = avl.iter().map(row_vals).collect();
        n += compare(case, "S2FBODY", &ours, &avl);
        with_bodies.push(*case);
    }
    assert_eq!(with_bodies, ["bd", "supra", "sub", "supra-big"]);
    assert_eq!(n, 4 * 9);
}

#[test]
fn surface_forces_at_the_second_state_are_avls() {
    let mut n = 0;
    for (case, d, sol, _, _, _, _) in solved() {
        let avl = &d.second.as_ref().unwrap().surfaces;
        assert_eq!(avl.len(), d.surface_forces.len(), "{case}");
        let ours: Vec<[f64; 9]> = sol
            .surfaces
            .iter()
            .map(|l| {
                [
                    l.cf.x, l.cf.y, l.cf.z, l.cm.x, l.cm.y, l.cm.z, l.cl, l.cd, l.cy,
                ]
            })
            .collect();
        let avl: Vec<[f64; 9]> = avl.iter().map(row_vals).collect();
        n += compare(case, "S2SURF", &ours, &avl);
    }
    // 186 surfaces (images included), 9 values each.
    assert_eq!(n, 186 * 9);
}

#[test]
fn spanloading_at_the_second_state_is_avls() {
    let mut n = 0;
    for (case, d, sol, _, m, f, _) in solved() {
        let (flow, r) = (&sol.flow, &d.xyzref);
        let avl = &d.second.as_ref().unwrap().span;
        // SFFORC adds the polars' viscous drag to the strip forces before
        // the strip-local loads.
        let alpha = d.second.as_ref().unwrap().state.alpha;
        let mut sf = strip_forces(m, f, *r);
        let mut sd = strips_derivs(m, f, *r, alpha);
        strips_viscous(m, &mut sf, &mut sd, flow, *r, alpha, true).unwrap();
        let sl = strips_local(m, &sf, flow, *r);
        assert_eq!(sl.len(), avl.len(), "{case}");
        let ours: Vec<[f64; 9]> = sf
            .iter()
            .zip(&sl)
            .map(|(a, l)| {
                [
                    a.cnc, l.cl, l.cd, l.cm_c4, l.ca, l.cn, l.cl_perp, l.cl_local, l.cm_le,
                ]
            })
            .collect();
        let want: Vec<[f64; 9]> = avl
            .iter()
            .map(|x| {
                [
                    x.cnc, x.cl, x.cd, x.cm_c4, x.ca, x.cn, x.cl_perp, x.cl_local, x.cm_le,
                ]
            })
            .collect();
        for k in 0..9 {
            let peak = want.iter().fold(0.0f64, |a, r| a.max(r[k].abs()));
            for (j, (x, y)) in ours.iter().zip(&want).enumerate() {
                assert!(
                    (x[k] - y[k]).abs() <= rel(case) * peak,
                    "{case}: S2SPAN {} {}: {:e} vs {:e} (peak {peak:e})",
                    j + 1,
                    SPAN_NAMES[k],
                    x[k],
                    y[k]
                );
                n += 1;
            }
        }
    }
    // 3167 strips, 9 values each.
    assert_eq!(n, 3167 * 9);
}

const SPAN_NAMES: [&str; 9] = [
    "CNC",
    "CL_LSTRP",
    "CD_LSTRP",
    "CMC4_LSTRP",
    "CA_LSTRP",
    "CN_LSTRP",
    "CLT_LSTRP",
    "CLA_LSTRP",
    "CMLE_LSTRP",
];

#[test]
fn viscous_drag_at_the_second_state_is_avls() {
    let mut with_polars = Vec::new();
    let mut n = 0;
    for (case, d, sol, _, _, _, _) in solved() {
        let s = d.second.as_ref().unwrap();
        for (what, ours, avl) in [
            ("S2CDV", &sol.strip_cdv, &s.strip_cdv),
            ("S2CDVS", &sol.surface_cdv, &s.surface_cdv),
        ] {
            assert_eq!(ours.len(), avl.len(), "{case}: {what}");
            let peak = avl.iter().fold(0.0f64, |a, x| a.max(x.abs()));
            for (j, (x, y)) in ours.iter().zip(avl).enumerate() {
                assert!(
                    (x - y).abs() <= rel(case) * peak,
                    "{case}: {what} {}: {x:e} vs {y:e} (peak {peak:e})",
                    j + 1
                );
                n += 1;
            }
        }
        if s.strip_cdv.iter().any(|&x| x != 0.0) {
            with_polars.push(*case);
        }
    }
    assert_eq!(with_polars, ["testcdcl-section", "testcdcl_surface"]);
    assert_eq!(n, 3167 + 186);
}

/// AERO's baseline drag value.
const CDREF: f64 = 0.02;

#[test]
fn baseline_drag_at_the_second_state_is_avls() {
    let mut n = 0;
    for (case, d, _, sol, _, _, _) in solved() {
        let case = *case;
        let s = d.second.as_ref().unwrap();
        let t = &sol.totals;
        let l = &t.loads;
        let s3 = s.cdref_total.unwrap();
        n += compare(
            case,
            "S3TOT",
            &[[
                l.cf.x, l.cf.y, l.cf.z, l.cm.x, l.cm.y, l.cm.z, l.cl, l.cd, l.cy,
            ]],
            &[row_vals(&s3.force)],
        );
        assert!(
            (t.cdv - s3.cdv).abs() <= TOL * s3.cdv.abs(),
            "{case}: S3 CDVTOT {:e} vs {:e}",
            t.cdv,
            s3.cdv
        );
        let ours: Vec<[f64; 9]> = t
            .derivs
            .u
            .iter()
            .map(|x| {
                [
                    x.cf.x, x.cf.y, x.cf.z, x.cm.x, x.cm.y, x.cm.z, x.cl, x.cd, x.cy,
                ]
            })
            .collect();
        let avl: Vec<[f64; 9]> = s.cdref_total_u.iter().map(row_vals).collect();
        n += compare(case, "S3TOTU", &ours, &avl);
        n += avl_difference_is_cdrefs(case, s);
    }
    assert_eq!(n, 50 * (9 + 54 + 9 + 54 + 1));
}

/// AVL's S3 minus S2 rows against AERO's baseline-drag terms: returns the
/// number of values checked.
fn avl_difference_is_cdrefs(case: &str, s: &volar_testdata::SecondState) -> usize {
    let v = s.state.vinf;
    let vsq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    let vmag = vsq.sqrt();
    let (a, b) = (s.total.unwrap(), s.cdref_total.unwrap());
    let (ra, rb) = (row_vals(&a.force), row_vals(&b.force));
    // CFX, CFY, CFZ, CMX, CMY, CMZ, CL, CD, CY.
    let add = [
        CDREF * v[0] * vmag,
        CDREF * v[1] * vmag,
        CDREF * v[2] * vmag,
        0.0,
        0.0,
        0.0,
        0.0,
        CDREF * vsq,
        CDREF * v[1] * vmag,
    ];
    let check = |what: &str, x: f64, y: f64, add: f64| {
        if add == 0.0 {
            assert_eq!(x.to_bits(), y.to_bits(), "{case}: {what} changed");
        } else {
            // One rounding of the sum: a few units in the last place.
            let ulps = 4.0 * f64::EPSILON * x.abs().max(y.abs());
            assert!(
                (y - x - add).abs() <= ulps,
                "{case}: {what}: {:e} vs {add:e}",
                y - x
            );
        }
    };
    let mut n = 0;
    for k in 0..9 {
        check(&format!("S3TOT {k}"), ra[k], rb[k], add[k]);
        n += 1;
    }
    check("S3TOT CDVTOT", a.cdv, b.cdv, CDREF * vsq);
    n += 1;
    for (iu, (ua, ub)) in s.total_u.iter().zip(&s.cdref_total_u).enumerate() {
        let (ra, rb) = (row_vals(ua), row_vals(ub));
        for k in 0..9 {
            let add = match (k, iu) {
                (0..=2, 0..=2) => {
                    let diag = if k == iu { CDREF * vmag } else { 0.0 };
                    diag + CDREF * v[k] * v[iu] / vmag
                }
                (7, 0..=2) => CDREF * 2.0 * v[iu],
                _ => 0.0,
            };
            check(&format!("S3TOTU {} {k}", iu + 1), ra[k], rb[k], add);
            n += 1;
        }
    }
    n
}

#[test]
fn totals_at_the_third_state_are_avls() {
    let mut n = 0;
    for (case, d, _, _, _, _, sol) in solved() {
        let s = d.second.as_ref().unwrap();
        let t = &sol.totals;
        let l = &t.loads;
        let want = s.third_total.unwrap();
        n += compare(
            case,
            "S4TOT",
            &[[
                l.cf.x, l.cf.y, l.cf.z, l.cm.x, l.cm.y, l.cm.z, l.cl, l.cd, l.cy,
            ]],
            &[row_vals(&want.force)],
        );
        assert!(
            (t.cdv - want.cdv).abs() <= TOL * want.cdv.abs(),
            "{case}: S4 CDVTOT {:e} vs {:e}",
            t.cdv,
            want.cdv
        );
        let ours: Vec<[f64; 9]> = t
            .derivs
            .u
            .iter()
            .map(|x| {
                [
                    x.cf.x, x.cf.y, x.cf.z, x.cm.x, x.cm.y, x.cm.z, x.cl, x.cd, x.cy,
                ]
            })
            .collect();
        let avl: Vec<[f64; 9]> = s.third_total_u.iter().map(row_vals).collect();
        n += compare(case, "S4TOTU", &ours, &avl) + 1;
    }
    assert_eq!(n, 50 * (9 + 1 + 54));
}
