//! T1031 (plan P6): profile drag from polar tables in the solve. On the
//! two samples with `CDCL` (per section and per surface), at three
//! states each:
//! - a "polar" that is AVL's own `CDCL` gives `solve`'s solution bit for
//!   bit (the polar path adds the drag exactly as AVL does);
//! - tables built from AVL's polar (rows at each strip's lift coefficient
//!   and beside it) reproduce AVL's profile drag, every strip's and the
//!   total, to 1e-12, and the derivatives to 1e-10;
//! - the strips' drag weighted by area sums to the surfaces' and, with
//!   AVL's image doubling and `CDREF`, to the total (1e-12);
//! - no polar for any strip gives the inviscid solution's drag (0).

mod common;

use std::cell::RefCell;

use common::load_case;
use volar_aero::polar::lookup;
use volar_aero::{OperatingPoint, Prepared, cdcl, references};
use volar_geom::Vec3;
use volar_io::polar::PolarSet;

fn point(case: &volar_io::case::Case, n_controls: usize, alpha: f64, k: f64) -> OperatingPoint {
    let h = &case.avl.header;
    OperatingPoint {
        alpha: alpha.to_radians(),
        beta: (2.0 * k).to_radians(),
        wrot: Vec3::new(0.02 * k, -0.01 * k, 0.015 * k),
        delcon: vec![k; n_controls],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: h.cdp_used(),
    }
}

const SAMPLES: [&str; 2] = ["testcdcl-section", "testcdcl_surface"];
const STATES: [(f64, f64); 3] = [(2.0, 0.0), (6.0, 1.0), (-3.0, -1.0)];

#[test]
fn cdcl_through_the_polar_path_is_bit_for_bit() {
    for name in SAMPLES {
        let (case, mesh) = load_case(name);
        let h = &case.avl.header;
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        let deldes = vec![0.0; mesh.n_designs];
        let avl = |j: usize, cl: f64| {
            let s = &mesh.strips[j];
            s.viscous.then(|| cdcl(&s.polar, cl).unwrap())
        };
        for (alpha, k) in STATES {
            let p = point(&case, mesh.n_controls, alpha, k);
            let want = prep.solve(&case.avl, &mesh, &p, &deldes).unwrap();
            let got = prep
                .solve_with_polars(&case.avl, &mesh, &p, &deldes, &avl)
                .unwrap();
            assert_eq!(got, want, "{name} alpha {alpha}");
            assert!(want.totals.cdv > 0.0, "{name}: viscous drag");
        }
    }
}

/// A table whose rows sit at `cl` (with AVL's cd there) and 0.01 either
/// side on AVL's slope, so the lookup returns AVL's cd at `cl` exactly.
fn table_at(cl: f64, cd: f64, slope: f64) -> Vec<PolarSet> {
    let h = 0.01;
    vec![PolarSet {
        reynolds: 1e6,
        mach: 0.0,
        alpha: vec![-1.0, 0.0, 1.0],
        cl: vec![cl - h, cl, cl + h],
        cd: vec![cd - h * slope, cd, cd + h * slope],
        cm: vec![0.0; 3],
    }]
}

#[test]
fn tables_from_avls_polar_reproduce_its_drag() {
    for name in SAMPLES {
        let (case, mesh) = load_case(name);
        let h = &case.avl.header;
        let refs = references(h);
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        let deldes = vec![0.0; mesh.n_designs];
        for (alpha, k) in STATES {
            let what = format!("{name} alpha {alpha}");
            let p = point(&case, mesh.n_controls, alpha, k);
            let want = prep.solve(&case.avl, &mesh, &p, &deldes).unwrap();
            // The strips' lift coefficients as AVL's CDCL call sees them.
            let seen = RefCell::new(vec![f64::NAN; mesh.strips.len()]);
            let record = |j: usize, cl: f64| {
                seen.borrow_mut()[j] = cl;
                let s = &mesh.strips[j];
                s.viscous.then(|| cdcl(&s.polar, cl).unwrap())
            };
            prep.solve_with_polars(&case.avl, &mesh, &p, &deldes, &record)
                .unwrap();
            let seen = seen.into_inner();
            let tables: Vec<Option<Vec<PolarSet>>> = mesh
                .strips
                .iter()
                .zip(&seen)
                .map(|(s, &cl)| {
                    s.viscous.then(|| {
                        let (cd, slope) = cdcl(&s.polar, cl).unwrap();
                        table_at(cl, cd, slope)
                    })
                })
                .collect();
            let from_tables = |j: usize, cl: f64| {
                tables[j].as_ref().map(|t| {
                    let l = lookup(t, cl, 1e6, 0.0);
                    (l.cd, l.dcd_dcl)
                })
            };
            let got = prep
                .solve_with_polars(&case.avl, &mesh, &p, &deldes, &from_tables)
                .unwrap();
            let tol = |w: f64, peak: f64| 1e-12 * peak.max(w.abs());
            let peak = want.strip_cdv.iter().fold(0.0f64, |m, x| m.max(x.abs()));
            for (j, (g, w)) in got.strip_cdv.iter().zip(&want.strip_cdv).enumerate() {
                assert!(
                    (g - w).abs() <= tol(*w, peak),
                    "{what} strip {j}: {g} vs {w}"
                );
            }
            let (g, w) = (got.totals.cdv, want.totals.cdv);
            assert!((g - w).abs() <= 1e-12 * w.abs(), "{what}: CDv {g} vs {w}");
            let (g, w) = (got.totals.loads.cd, want.totals.loads.cd);
            assert!((g - w).abs() <= 1e-12 * w.abs(), "{what}: CD {g} vs {w}");
            // Derivatives: the tables' slopes are AVL's to round-off.
            for n in 0..6 {
                let (g, w) = (got.totals.derivs.u[n].cd, want.totals.derivs.u[n].cd);
                assert!(
                    (g - w).abs() <= 1e-10 * w.abs().max(1e-3),
                    "{what}: CD_u{n} {g} vs {w}"
                );
            }
            // Bookkeeping: strips weighted by area sum to the total.
            let sum: f64 = mesh
                .strips
                .iter()
                .zip(&got.strip_cdv)
                .map(|(s, c)| c * s.chord * s.width / refs.sref)
                .sum();
            let surfaces: f64 = got.surface_cdv.iter().sum();
            assert!(
                (sum - surfaces).abs() <= 1e-12 * sum.abs(),
                "{what}: {sum} vs {surfaces}"
            );
            // AERO doubles CDV with a y symmetry plane and adds CDREF |V|^2
            // (|V| = 1).
            let images = if volar_aero::aic::image_planes(h).iysym == 1 {
                2.0
            } else {
                1.0
            };
            let total = images * surfaces + p.cdref;
            assert!(
                (got.totals.cdv - total).abs() <= 1e-12 * total.abs(),
                "{what}: {} vs {total}",
                got.totals.cdv
            );
        }
    }
}

#[test]
fn no_polar_gives_no_profile_drag() {
    let (case, mesh) = load_case(SAMPLES[0]);
    let h = &case.avl.header;
    let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let p = point(&case, mesh.n_controls, 4.0, 0.0);
    let deldes = vec![0.0; mesh.n_designs];
    let got = prep
        .solve_with_polars(&case.avl, &mesh, &p, &deldes, &|_, _| None)
        .unwrap();
    // Only the header's CDREF |V|^2 is left.
    assert_eq!(got.totals.cdv, p.cdref);
    assert!(got.strip_cdv.iter().all(|&c| c == 0.0));
}
