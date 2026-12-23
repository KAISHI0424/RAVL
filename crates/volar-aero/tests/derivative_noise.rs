//! T1016: why the OPER session replay (`oper_reference.rs`) gives three
//! derivative numbers of AVL's ST files only to 1.1e-12 to 1.8e-12
//! relative: bd's CDq (case 4), sub's Cld* and suprad's ed*.
//!
//! Each is a small sum of large strip terms. bd's CDq is `CDTOT_U(5)`
//! times 2/Cref: SFFORC's `CDST_U = CFX_U cos(alpha) + CFZ_U sin(alpha)`
//! per strip, times the strip's area over Sref, summed over the 83
//! strips (AERO, `CDS_U`, `CDTOT_U`), plus the fuselage's term
//! (BDFORC's `CDBDY_U`). The products' magnitudes add to about 2600
//! times |CDq|, so one unit of round-off in them (or in the circulations
//! they come from: VOLAR's LU is `faer`'s, not AVL's LAPACK `LUDCMP`, see
//! `LUDCMP` in docs/porting-map.md, and its solutions match to 1e-13, not
//! bit for bit) moves CDq by about 6e-13 of its value. The gap between
//! AVL's number and VOLAR's (2.7e-16, 1.07e-12 of CDq) is 1.85 units of
//! round-off of that summed magnitude: the cancellation, not a different
//! formula, sets the floor. The test pins that on bd's CDq: the gap is
//! within 4 round-off units of the summed magnitude but above 1e-12 of
//! the value, and a fresh solve at the printed state lands within 4 units
//! of both.

mod common;

use common::{load_case, printed_point};
use volar_aero::{Prepared, references, strips_derivs};
use volar_testdata::reference_case;

/// AVL's CDq in bd's st-4.txt and VOLAR's from the session replay
/// (`oper_reference.rs`, which checks them to 1e-10 of each other).
const AVL_CDQ: f64 = -2.552353604651742E-04;
const VOLAR_CDQ: f64 = -2.552353604649008E-04;

#[test]
fn bd_cdq_gap_is_round_off_of_its_strip_sum() {
    let (case, mesh) = load_case("bd");
    let st = &reference_case("bd").unwrap().stability[3];
    let p = printed_point(&case, st, 3, "bd st-4");
    let h = &case.avl.header;
    let refs = references(h);
    let prep = Prepared::new(&case.avl, &mesh, p.mach, p.xyz_ref, p.xyz_ref).unwrap();
    let deldes = vec![0.0; mesh.n_designs];
    let forces = prep.vortex_forces(&mesh, &p, &deldes).unwrap();
    let derivs = strips_derivs(&mesh, &forces, p.xyz_ref, p.alpha);
    let (sina, cosa) = (p.alpha.sin(), p.alpha.cos());
    // q is the fifth unit component (WROT y).
    // Each strip's term and the magnitudes of its two products.
    let parts: Vec<(f64, f64)> = mesh
        .strips
        .iter()
        .zip(&derivs)
        .map(|(s, d)| {
            let cf = d.u[4].cf;
            let k = (s.chord * s.width / refs.sref) * 2.0 / refs.cref;
            (
                (cf.x * cosa + cf.z * sina) * k,
                ((cf.x * cosa).abs() + (cf.z * sina).abs()) * k,
            )
        })
        .collect();
    let terms: Vec<f64> = parts.iter().map(|t| t.0).collect();
    assert_eq!(terms.len(), 83);
    let strip_sum: f64 = terms.iter().sum();
    // AERO adds the body's term (BDFORC's `CDBDY_U`) to the strips'.
    let sol = prep.solve(&case.avl, &mesh, &p, &deldes).unwrap();
    assert_eq!(sol.bodies.len(), 1);
    let total = sol.totals.derivs.u[4].cd * 2.0 / refs.cref;
    let body = total - strip_sum;
    let magnitude: f64 = parts.iter().map(|t| t.1).sum::<f64>() + body.abs();
    // The products cancel: their magnitudes add to over 2000 times CDq.
    assert!(magnitude > 2000.0 * AVL_CDQ.abs(), "{magnitude:e}");
    let gap = (AVL_CDQ - VOLAR_CDQ).abs();
    let unit = f64::EPSILON * magnitude;
    eprintln!(
        "CDq {AVL_CDQ:e}: strip terms' magnitude {magnitude:e}, gap {gap:e} = {:.2} round-off units, {:.2e} relative",
        gap / unit,
        gap / AVL_CDQ.abs()
    );
    assert!(gap <= 4.0 * unit, "{gap:e} against {unit:e}");
    assert!(gap > 1e-12 * AVL_CDQ.abs());
    // A fresh solve at the printed state (not the session's) lands within
    // the same few units of round-off of both.
    for other in [AVL_CDQ, VOLAR_CDQ] {
        assert!(
            (total - other).abs() <= 4.0 * unit,
            "{total:e} against {other:e}"
        );
    }
}
