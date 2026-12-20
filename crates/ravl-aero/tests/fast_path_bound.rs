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
//! strip's loads within the strip bound column. T1328: the hinge
//! moments at the deflected states within the hinge bound column, and the
//! Trefftz-plane forces bit for bit equal. T1329: the bodies' loads bit
//! for bit equal on the 4 samples with bodies. T1330 (Kaishi's choice,
//! 2026-12-20): the page's bounds were measured with glibc's libm; off
//! glibc (Windows, macOS, musl) each is allowed one more power of ten,
//! and at least 1e-15 ([`page_bound`]), the 1e-10 ceiling unchanged.

use ravl_aero::exec::{OperatingPoint, Prepared, Solution, solve};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_testdata::{EXTRA_SOLVER_CASES, GLIBC_MATH, SOLVER_CASES};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// T1330: a bound from docs/sweeps.md as checked here: as listed with
/// glibc's libm (where it was measured); off glibc ten times it, and at
/// least 1e-15 (Kaishi's choice, option A "1e-15 off glibc").
fn page_bound(listed: f64) -> f64 {
    if GLIBC_MATH {
        listed
    } else {
        (10.0 * listed).max(1e-15)
    }
}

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

/// `solve_batch`'s and the fresh `exec::solve`'s solutions, in that
/// order, at the 3 states (deflected: every control at 3 degrees, every
/// design variable at 0.5).
fn solutions(name: &str, deflected: bool) -> Arc<Vec<(Solution, Solution)>> {
    type Cache = Mutex<HashMap<(String, bool), Arc<Vec<(Solution, Solution)>>>>;
    // Solved once per sample and state set, shared by the tests.
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let cache = CACHE.get_or_init(Mutex::default);
    let key = (name.to_string(), deflected);
    if let Some(v) = cache.lock().unwrap().get(&key) {
        return Arc::clone(v);
    }
    let v = Arc::new(solve_both(name, deflected));
    Arc::clone(cache.lock().unwrap().entry(key).or_insert(v))
}

fn solve_both(name: &str, deflected: bool) -> Vec<(Solution, Solution)> {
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
    batch
        .into_iter()
        .zip(&points)
        .map(|(b, p)| (b.unwrap(), solve(&case.avl, &mesh, p, &deldes).unwrap()))
        .collect()
}

/// The largest gap between `a` and `b` over `b`'s peak (0 when empty).
fn rel_gap(name: &str, a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len(), "{name}");
    assert!(b.iter().all(|x| x.is_finite()), "{name}: not finite");
    let peak = b.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    a.iter()
        .zip(b)
        .fold(0.0f64, |m, (x, y)| m.max((x - y).abs() / peak))
}

/// T1328: at the deflected states, the largest gap in the hinge moments
/// (`Solution::hinges`: value and the unit, control and design columns)
/// over their peak, and in the Trefftz-plane forces (`Solution::far_field`:
/// CL, CY, CD of the value and every column) over theirs. The hinge gap is
/// `None` without controls.
fn hinge_far_gaps_of(name: &str) -> (Option<f64>, f64) {
    let mut hinge: Option<f64> = None;
    let mut far = 0.0f64;
    for (b, f) in solutions(name, true).iter() {
        let hv = |s: &Solution| {
            s.hinges
                .iter()
                .flat_map(|h| {
                    std::iter::once(h.value)
                        .chain(h.u)
                        .chain(h.d.iter().copied())
                        .chain(h.g.iter().copied())
                })
                .collect::<Vec<f64>>()
        };
        if !f.hinges.is_empty() {
            let g = rel_gap(name, &hv(b), &hv(f));
            hinge = Some(hinge.map_or(g, |h| h.max(g)));
        }
        let fv = |s: &Solution| {
            let t = &s.far_field;
            std::iter::once(&t.value)
                .chain(&t.u)
                .chain(&t.d)
                .chain(&t.g)
                .flat_map(|v| [v.cl, v.cy, v.cd])
                .collect::<Vec<f64>>()
        };
        far = far.max(rel_gap(name, &fv(b), &fv(f)));
    }
    (hinge, far)
}

/// T1329: the largest gap in the bodies' loads (`Solution::bodies`: CF,
/// CM, CL, CD, CY, the panel loads and the unit derivatives) over their
/// peak at the undeflected states, `None` without bodies.
fn body_gap_of(name: &str) -> Option<f64> {
    let mut worst: Option<f64> = None;
    for (b, f) in solutions(name, false).iter() {
        if f.bodies.is_empty() {
            return None;
        }
        let bv = |s: &Solution| {
            s.bodies
                .iter()
                .flat_map(|d| {
                    let mut v = vec![
                        d.cf.x, d.cf.y, d.cf.z, d.cm.x, d.cm.y, d.cm.z, d.cl, d.cd, d.cy,
                    ];
                    v.extend(d.dcp.iter().flat_map(|p| [p.x, p.y, p.z]));
                    v.extend(d.u.iter().flat_map(|l| {
                        [
                            l.cf.x, l.cf.y, l.cf.z, l.cm.x, l.cm.y, l.cm.z, l.cl, l.cd, l.cy,
                        ]
                    }));
                    v
                })
                .collect::<Vec<f64>>()
        };
        let g = rel_gap(name, &bv(b), &bv(f));
        worst = Some(worst.map_or(g, |w| w.max(g)));
    }
    worst
}

/// The totals' and their derivatives' (`Totals::derivs`: the six unit,
/// control and design columns) largest gaps over the fresh solve's peaks,
/// the surfaces' (see [`surface_gap_of`]) and the strips' (see
/// [`strip_gap_of`]).
fn gaps_of(name: &str, deflected: bool) -> (f64, f64, f64, f64) {
    let solved = solutions(name, deflected);
    let mut worst = 0.0f64;
    let mut worst_d = 0.0f64;
    let mut worst_s = 0.0f64;
    let mut worst_t = 0.0f64;
    for (bs, fs) in solved.iter() {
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
        let (bsv, fsv) = (sv(bs), sv(fs));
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
        let (btv, ftv) = (tv(bs), tv(fs));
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
        assert!(g <= page_bound(bound), "{name}: {g:e} over {bound:e}");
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
        assert!(g <= page_bound(bound), "{name}: {g:e} over {bound:e}");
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
        assert!(g <= page_bound(bound), "{name}: {g:e} over {bound:e}");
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
        assert!(g <= page_bound(bound), "{name}: {g:e} over {bound:e}");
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
        assert!(g <= page_bound(bound), "{name}: {g:e} over {bound:e}");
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
        assert!(g <= page_bound(bound), "{name}: {g:e} over {bound:e}");
        n += 1;
    }
    assert_eq!(n, 50);
}

#[test]
fn hinges_and_far_field_stay_within_their_bounds() {
    let page = std::fs::read_to_string(ravl_testdata::workspace_root().join("docs/sweeps.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let (mut n, mut with_hinges) = (0, 0);
    for name in SOLVER_CASES
        .iter()
        .chain(&VISCOUS_CASES)
        .chain(&EXTRA_SOLVER_CASES)
    {
        let (hinge, far) = hinge_far_gaps_of(name);
        // The far field comes from the circulation alone, shared bit for bit.
        assert!(far == 0.0, "{name}: far field {far:e}");
        let row = page
            .lines()
            .find(|l| l.starts_with(&format!("| {name} | ")))
            .unwrap_or_else(|| panic!("{name} not on the page"));
        let cell = row.split('|').nth(14).unwrap().trim();
        match hinge {
            None => assert_eq!(cell, "none", "{name}"),
            Some(g) => {
                assert!(g <= 1e-10, "{name}: {g:e}");
                let bound: f64 = cell.parse().unwrap();
                assert!(g <= page_bound(bound), "{name}: {g:e} over {bound:e}");
                with_hinges += 1;
            }
        }
        n += 1;
    }
    assert_eq!(n, 50);
    assert_eq!(with_hinges, 34);
}

#[test]
fn body_loads_are_bit_for_bit() {
    let page = std::fs::read_to_string(ravl_testdata::workspace_root().join("docs/sweeps.md"))
        .unwrap()
        .replace("\r\n", "\n");
    assert!(page.contains("bodies' loads"));
    let mut with_bodies = Vec::new();
    for name in SOLVER_CASES
        .iter()
        .chain(&VISCOUS_CASES)
        .chain(&EXTRA_SOLVER_CASES)
    {
        if let Some(g) = body_gap_of(name) {
            // The bodies' loads come from the source strengths and the
            // freestream, which the fast path shares.
            assert!(g == 0.0, "{name}: {g:e}");
            with_bodies.push(*name);
        }
    }
    assert_eq!(with_bodies, ["bd", "supra", "sub", "supra-big"]);
}

/// T1489: each sample's seven largest gaps (totals, deflected,
/// derivatives, derivatives deflected, surfaces, strips, hinges), as the
/// page writes them (`1.2e-16`, `none` for no hinge).
fn seven_gaps(name: &str) -> [String; 7] {
    let f = |g: f64| format!("{g:.1e}");
    [
        f(gap_of(name, false)),
        f(gap_of(name, true)),
        f(gaps_of(name, false).1),
        f(gaps_of(name, true).1),
        f(surface_gap_of(name)),
        f(strip_gap_of(name)),
        hinge_far_gaps_of(name).0.map_or("none".to_string(), f),
    ]
}

/// T1489: docs/sweeps.md's table of the gaps measured under musl's libm
/// (the off-glibc CI job) lists every sample, each gap within its
/// column's off-glibc bound (T1330's `page_bound`); under musl the
/// measured gaps are the listed ones, to the two digits printed.
#[test]
fn musl_gaps_are_listed() {
    let page = std::fs::read_to_string(ravl_testdata::workspace_root().join("docs/sweeps.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let at = page
        .find("\n### Largest gaps under musl\n")
        .expect("the musl table");
    let musl = &page[at..];
    let musl = &musl[..musl[4..].find("\n#").map_or(musl.len(), |e| e + 4)];
    let names: Vec<&str> = SOLVER_CASES
        .iter()
        .chain(&VISCOUS_CASES)
        .chain(&EXTRA_SOLVER_CASES)
        .copied()
        .collect();
    let mut want = String::new();
    let mut wrong = false;
    for name in &names {
        let row = |text: &str| {
            text.lines()
                .find(|l| l.starts_with(&format!("| {name} | ")))
                .map(|l| {
                    l.split('|')
                        .map(str::trim)
                        .filter(|c| !c.is_empty())
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                })
        };
        let bounds = row(&page).unwrap_or_else(|| panic!("{name} not on the page"));
        let listed = row(musl).unwrap_or_else(|| panic!("{name} not in the musl table"));
        assert_eq!(listed.len(), 8, "{name}");
        // Each listed gap within its column's off-glibc bound.
        for (c, cell) in listed[1..].iter().enumerate() {
            let bound = &bounds[1 + 2 * c];
            if cell == "none" || bound == "none" {
                assert_eq!(cell, bound, "{name} column {c}");
                continue;
            }
            let (g, b): (f64, f64) = (cell.parse().unwrap(), bound.parse().unwrap());
            assert!(
                g <= (10.0 * b).max(1e-15),
                "{name} column {c}: {g:e} over {b:e}"
            );
        }
        if cfg!(target_env = "musl") {
            let got = seven_gaps(name);
            want.push_str(&format!("| {name} | {} |\n", got.join(" | ")));
            wrong |= got[..] != listed[1..];
        }
    }
    assert!(!wrong, "the musl table should read:\n{want}");
}

/// T1494: the sentence under the musl table counts its gaps above their
/// Linux bound and names the furthest (largest ratio), from the two
/// tables.
#[test]
fn musl_sentence_counts_the_tables() {
    let page = std::fs::read_to_string(ravl_testdata::workspace_root().join("docs/sweeps.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let cells = |l: &str| -> Vec<String> {
        l.trim()
            .trim_matches('|')
            .split('|')
            .map(|c| c.trim().to_string())
            .collect()
    };
    let at = page.find("\n### Largest gaps under musl\n").unwrap();
    let (main, musl) = page.split_at(at);
    let bounds: HashMap<String, Vec<String>> = main
        .lines()
        .filter(|l| l.starts_with("| "))
        .map(cells)
        .filter(|c| c.len() == 15)
        .map(|c| (c[0].clone(), c))
        .collect();
    let (mut over, mut total) = (0, 0);
    let mut furthest = (0.0f64, String::new(), String::new(), String::new());
    for c in musl.lines().filter(|l| l.starts_with("| ")).map(cells) {
        let Some(b) = bounds.get(&c[0]).filter(|_| c[0] != "Sample") else {
            continue;
        };
        for k in 0..7 {
            if c[1 + k] == "none" {
                continue;
            }
            total += 1;
            let (g, lim): (f64, f64) = (c[1 + k].parse().unwrap(), b[1 + 2 * k].parse().unwrap());
            if g > lim {
                over += 1;
            }
            if g / lim > furthest.0 {
                furthest = (
                    g / lim,
                    c[0].clone(),
                    c[1 + k].clone(),
                    b[1 + 2 * k].clone(),
                );
            }
        }
    }
    let (_, name, g, lim) = furthest;
    let want = format!(
        "Under musl {over} of the {total} gaps are above their Linux bound (the furthest, \
         {name}'s totals: {g} against {lim})"
    );
    assert!(page.replace('\n', " ").contains(&want), "{want}");
}
