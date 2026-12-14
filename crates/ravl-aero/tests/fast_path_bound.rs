//! T1322: the fast path's distance from the fresh solve on every sample
//! with a solver dump (`SOLVER_CASES`, `VISCOUS_CASES`,
//! `EXTRA_SOLVER_CASES`). At 3 states each (alpha, beta, rates; the
//! file's Mach number and reference point, controls and designs at zero)
//! `Prepared::solve_batch`'s totals are within 1e-10 of the fresh
//! `exec::solve`'s peak, and within the per-sample bound docs/sweeps.md
//! lists (ten times the largest gap measured on Linux, as a power of
//! ten). T1323: states with every control at 3 degrees and every design variable
//! at 0.5 stay within the page's deflected bound column. T1324: the
//! totals' derivatives (unit, control and design columns) stay within the
//! page's derivative bound column at the undeflected states, T1325 at
//! the deflected ones. T1326: every surface's loads stay within the
//! page's surface bound column at the undeflected states, T1327 every
//! strip's loads within the strip bound column.

use ravl_aero::exec::{OperatingPoint, Prepared, solve};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_testdata::{EXTRA_SOLVER_CASES, SOLVER_CASES};

/// ravl-testdata's `VISCOUS_CASES` (not exported).
const VISCOUS_CASES: [&str; 2] = ["testcdcl-section", "testcdcl_surface"];

fn gap_of(name: &str, deflected: bool) -> f64 {
    gaps_of(name, deflected).0
}

/// The largest gap in every surface's loads (`Solution::surfaces`: CF,
/// CM, CL, CD, CY, images included) over the fresh solve's peak across
/// all surfaces.
fn surface_gap_of(name: &str) -> f64 {
    gaps_of(name, false).2
}

/// The largest gap in every strip's loads (`Solution::strips`: CF, the
/// moments about the quarter chord and the reference point, and the
/// spanloading CNC) over the fresh solve's peak across all strips.
fn strip_gap_of(name: &str) -> f64 {
    gaps_of(name, false).3
}

/// The totals' and their derivatives' (`Totals::derivs`: the six unit,
/// control and design columns) largest gaps over the fresh solve's peaks,
/// the surfaces' (see [`surface_gap_of`]) and the strips' (see
/// [`strip_gap_of`]).
fn gaps_of(name: &str, deflected: bool) -> (f64, f64, f64, f64) {
    let dir = ravl_testdata::solver_case_dir(name);
    let path = dir.join(format!("{name}.avl"));
    let case = ravl_io::case::load(&path).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let latin1 = ravl_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(&case.avl, &dir, latin1).unwrap();
    let h = &case.avl.header;
    let dtr = std::f64::consts::PI / 180.0;
    let points: Vec<OperatingPoint> = [
        (3.0, 0.0, [0.0, 0.0, 0.0]),
        (6.0, -2.0, [0.02, 0.0, -0.01]),
        (-1.0, 4.0, [0.0, 0.03, 0.01]),
    ]
    .iter()
    .map(|&(a, b, w)| OperatingPoint {
        alpha: a * dtr,
        beta: b * dtr,
        wrot: Vec3::new(w[0], w[1], w[2]),
        delcon: vec![if deflected { 3.0 } else { 0.0 }; mesh.n_controls],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: h.cdp_used(),
    })
    .collect();
    let deldes = vec![if deflected { 0.5 } else { 0.0 }; mesh.n_designs];
    let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let batch = prep.solve_batch(&case.avl, &mesh, &points, &deldes);
    let mut worst = 0.0f64;
    let mut worst_d = 0.0f64;
    let mut worst_s = 0.0f64;
    let mut worst_t = 0.0f64;
    for (b, p) in batch.iter().zip(&points) {
        let bs = b.as_ref().unwrap();
        let fs = solve(&case.avl, &mesh, p, &deldes).unwrap();
        let sv = |s: &ravl_aero::exec::Solution| {
            s.surfaces
                .iter()
                .flat_map(|l| {
                    [
                        l.cf.x, l.cf.y, l.cf.z, l.cm.x, l.cm.y, l.cm.z, l.cl, l.cd, l.cy,
                    ]
                })
                .collect::<Vec<f64>>()
        };
        let (bsv, fsv) = (sv(bs), sv(&fs));
        assert_eq!(bsv.len(), fsv.len());
        assert!(!fsv.is_empty(), "{name}: no surfaces");
        let peak = fsv.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        for (x, y) in bsv.iter().zip(&fsv) {
            worst_s = worst_s.max((x - y).abs() / peak);
        }
        let tv = |s: &ravl_aero::exec::Solution| {
            s.strips
                .iter()
                .flat_map(|t| {
                    [
                        t.cf.x, t.cf.y, t.cf.z, t.cm_c4.x, t.cm_c4.y, t.cm_c4.z, t.cm.x, t.cm.y,
                        t.cm.z, t.cnc,
                    ]
                })
                .collect::<Vec<f64>>()
        };
        let (btv, ftv) = (tv(bs), tv(&fs));
        assert_eq!(btv.len(), ftv.len());
        assert!(
            ftv.iter().all(|x| x.is_finite()),
            "{name}: strip not finite"
        );
        let peak = ftv.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        for (x, y) in btv.iter().zip(&ftv) {
            worst_t = worst_t.max((x - y).abs() / peak);
        }
        let b = &bs.totals;
        let f = &fs.totals;
        let v = |t: &ravl_aero::totals::Totals| {
            let l = &t.loads;
            [
                l.cf.x, l.cf.y, l.cf.z, l.cm.x, l.cm.y, l.cm.z, l.cl, l.cd, l.cy,
            ]
        };
        let (bv, fv) = (v(b), v(f));
        let peak = fv.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        for (x, y) in bv.iter().zip(&fv) {
            worst = worst.max((x - y).abs() / peak);
        }
        let dv = |t: &ravl_aero::totals::Totals| {
            let d = &t.derivs;
            d.u.iter()
                .chain(&d.d)
                .chain(&d.g)
                .flat_map(|l| {
                    [
                        l.cf.x, l.cf.y, l.cf.z, l.cm.x, l.cm.y, l.cm.z, l.cl, l.cd, l.cy,
                    ]
                })
                .collect::<Vec<f64>>()
        };
        let (bd, fd) = (dv(b), dv(f));
        assert_eq!(bd.len(), fd.len());
        let peak = fd.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        for (x, y) in bd.iter().zip(&fd) {
            worst_d = worst_d.max((x - y).abs() / peak);
        }
    }
    (worst, worst_d, worst_s, worst_t)
}

#[test]
fn every_solver_sample_is_within_its_bound() {
    let page = std::fs::read_to_string(ravl_testdata::workspace_root().join("docs/sweeps.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let names: Vec<&str> = SOLVER_CASES
        .iter()
        .chain(&VISCOUS_CASES)
        .chain(&EXTRA_SOLVER_CASES)
        .copied()
        .collect();
    assert_eq!(names.len(), 50);
    let mut listed = 0;
    for name in names {
        let g = gap_of(name, false);
        assert!(g <= 1e-10, "{name}: {g:e}");
        let row = page
            .lines()
            .find(|l| l.starts_with(&format!("| {name} | ")))
            .unwrap_or_else(|| panic!("{name} not on the page"));
        let bound: f64 = row.split('|').nth(2).unwrap().trim().parse().unwrap();
        assert!(g <= bound, "{name}: {g:e} over {bound:e}");
        listed += 1;
    }
    assert_eq!(listed, 50);
    assert!(page.contains("`fast_path_bound.rs`"));
}

#[test]
fn deflected_states_stay_within_the_bounds() {
    let page = std::fs::read_to_string(ravl_testdata::workspace_root().join("docs/sweeps.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut with_deflections = 0;
    for name in SOLVER_CASES
        .iter()
        .chain(&VISCOUS_CASES)
        .chain(&EXTRA_SOLVER_CASES)
    {
        let g = gap_of(name, true);
        let row = page
            .lines()
            .find(|l| l.starts_with(&format!("| {name} | ")))
            .unwrap_or_else(|| panic!("{name} not on the page"));
        let bound: f64 = row.split('|').nth(4).unwrap().trim().parse().unwrap();
        assert!(g <= bound, "{name}: {g:e} over {bound:e}");
        with_deflections += 1;
    }
    assert_eq!(with_deflections, 50);
}

#[test]
fn derivatives_stay_within_their_bounds() {
    let page = std::fs::read_to_string(ravl_testdata::workspace_root().join("docs/sweeps.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut n = 0;
    for name in SOLVER_CASES
        .iter()
        .chain(&VISCOUS_CASES)
        .chain(&EXTRA_SOLVER_CASES)
    {
        let g = gaps_of(name, false).1;
        assert!(g <= 1e-10, "{name}: {g:e}");
        let row = page
            .lines()
            .find(|l| l.starts_with(&format!("| {name} | ")))
            .unwrap_or_else(|| panic!("{name} not on the page"));
        let bound: f64 = row.split('|').nth(6).unwrap().trim().parse().unwrap();
        assert!(g <= bound, "{name}: {g:e} over {bound:e}");
        n += 1;
    }
    assert_eq!(n, 50);
}

#[test]
fn deflected_derivatives_stay_within_their_bounds() {
    let page = std::fs::read_to_string(ravl_testdata::workspace_root().join("docs/sweeps.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut n = 0;
    for name in SOLVER_CASES
        .iter()
        .chain(&VISCOUS_CASES)
        .chain(&EXTRA_SOLVER_CASES)
    {
        let g = gaps_of(name, true).1;
        assert!(g <= 1e-10, "{name}: {g:e}");
        let row = page
            .lines()
            .find(|l| l.starts_with(&format!("| {name} | ")))
            .unwrap_or_else(|| panic!("{name} not on the page"));
        let bound: f64 = row.split('|').nth(8).unwrap().trim().parse().unwrap();
        assert!(g <= bound, "{name}: {g:e} over {bound:e}");
        n += 1;
    }
    assert_eq!(n, 50);
}

#[test]
fn surface_loads_stay_within_their_bounds() {
    let page = std::fs::read_to_string(ravl_testdata::workspace_root().join("docs/sweeps.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut n = 0;
    for name in SOLVER_CASES
        .iter()
        .chain(&VISCOUS_CASES)
        .chain(&EXTRA_SOLVER_CASES)
    {
        let g = surface_gap_of(name);
        assert!(g <= 1e-10, "{name}: {g:e}");
        let row = page
            .lines()
            .find(|l| l.starts_with(&format!("| {name} | ")))
            .unwrap_or_else(|| panic!("{name} not on the page"));
        let bound: f64 = row.split('|').nth(10).unwrap().trim().parse().unwrap();
        assert!(g <= bound, "{name}: {g:e} over {bound:e}");
        n += 1;
    }
    assert_eq!(n, 50);
}

#[test]
fn strip_loads_stay_within_their_bounds() {
    let page = std::fs::read_to_string(ravl_testdata::workspace_root().join("docs/sweeps.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut n = 0;
    for name in SOLVER_CASES
        .iter()
        .chain(&VISCOUS_CASES)
        .chain(&EXTRA_SOLVER_CASES)
    {
        let g = strip_gap_of(name);
        assert!(g <= 1e-10, "{name}: {g:e}");
        let row = page
            .lines()
            .find(|l| l.starts_with(&format!("| {name} | ")))
            .unwrap_or_else(|| panic!("{name} not on the page"));
        let bound: f64 = row.split('|').nth(12).unwrap().trim().parse().unwrap();
        assert!(g <= bound, "{name}: {g:e} over {bound:e}");
        n += 1;
    }
    assert_eq!(n, 50);
}
