//! T701: what the baseline drag `CDREF` (the `.avl` file's `CDp`, a run
//! case's `CDo`) does to a solution, and what it leaves alone.
//!
//! AERO adds it last, along the freestream `V` (per unit speed):
//! `CDREF*V*|V|` to the body-axis force, `CDREF*|V|^2` to the drag and
//! the viscous drag, `CDREF*V(2)*|V|` to the side force, and the matching
//! terms to the force's and the drag's sensitivities to (u, v, w). The
//! lift, the moments, the side force's and the lift's sensitivities, the
//! Trefftz-plane values, the hinge moments, the strips and the bodies
//! stay as they are, bit for bit.

mod common;

use common::{load_case, printed_point};
use proptest::prelude::*;
use std::sync::OnceLock;
use volar_aero::{OperatingPoint, Solution, references, solve, vinfab};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::case::Case;
use volar_testdata::{SOLVER_CASES, reference_case};

/// The limit on each changed value, absolute (the coefficients are of
/// order one).
const TOL: f64 = 1e-13;

fn run(case: &Case, mesh: &Mesh, p: &OperatingPoint, cdref: f64) -> Solution {
    let mut q = p.clone();
    q.cdref = cdref;
    solve(&case.avl, mesh, &q, &vec![0.0; mesh.n_designs]).unwrap()
}

/// The values the baseline drag may change, in a fixed order with their
/// names, and the solution with those values set to zero.
fn split(sol: &Solution) -> (Vec<(String, f64)>, Solution) {
    let mut rest = sol.clone();
    let mut changed = Vec::new();
    let t = &mut rest.totals;
    for (l, x) in [&mut t.loads.cf.x, &mut t.loads.cf.y, &mut t.loads.cf.z]
        .into_iter()
        .enumerate()
    {
        changed.push((format!("CF({})", l + 1), std::mem::take(x)));
    }
    changed.push(("CD".to_string(), std::mem::take(&mut t.loads.cd)));
    changed.push(("CY".to_string(), std::mem::take(&mut t.loads.cy)));
    changed.push(("CDV".to_string(), std::mem::take(&mut t.cdv)));
    for (k, u) in t.derivs.u.iter_mut().enumerate().take(3) {
        changed.push((format!("CD_U({})", k + 1), std::mem::take(&mut u.cd)));
        for (l, x) in [&mut u.cf.x, &mut u.cf.y, &mut u.cf.z]
            .into_iter()
            .enumerate()
        {
            changed.push((format!("CF_U({},{})", l + 1, k + 1), std::mem::take(x)));
        }
    }
    (changed, rest)
}

/// What a baseline drag `cdref` adds to the values of [`split`], in its
/// order, at the freestream of `p`.
fn additions(p: &OperatingPoint, cdref: f64) -> Vec<f64> {
    let fs = vinfab(p.alpha, p.beta).v;
    let v = [fs.x, fs.y, fs.z];
    let vsq: f64 = v.iter().map(|x| x * x).sum();
    let vmag = vsq.sqrt();
    let mut out: Vec<f64> = v.iter().map(|x| cdref * x * vmag).collect();
    out.extend([cdref * vsq, cdref * v[1] * vmag, cdref * vsq]);
    for k in 0..3 {
        out.push(cdref * 2.0 * v[k]);
        for (l, vl) in v.iter().enumerate() {
            let same = if l == k { vmag } else { 0.0 };
            out.push(cdref * (same + vl * v[k] / vmag));
        }
    }
    out
}

/// Compares a solution `with` a baseline drag against the one `without`;
/// returns the worst error of the changed values.
fn compare(
    without: &Solution,
    with: &Solution,
    p: &OperatingPoint,
    cdref: f64,
) -> Result<f64, String> {
    let ((a, rest_a), (b, rest_b)) = (split(without), split(with));
    if rest_a != rest_b {
        return Err("a value the baseline drag has no part in changed".to_string());
    }
    let mut worst = 0.0f64;
    for (((name, x), (_, y)), add) in a.iter().zip(&b).zip(additions(p, cdref)) {
        let err = (y - x - add).abs();
        if err.is_nan() || err > TOL {
            return Err(format!(
                "{name}: {y:e} - {x:e} is not {add:e} (off by {err:e})"
            ));
        }
        worst = worst.max(err);
    }
    Ok(worst)
}

/// A change of one value of a solution.
type Leak = fn(&mut Solution);

/// The six solver samples at the state AVL printed, with a baseline drag
/// of 0.0125 and with the run case's own.
#[test]
fn the_six_solver_samples() {
    let mut worst = 0.0f64;
    for name in SOLVER_CASES {
        let (case, mesh) = load_case(name);
        let st = &reference_case(name).unwrap().stability[0];
        let p = printed_point(&case, st, 0, name);
        let without = run(&case, &mesh, &p, 0.0);
        for cdref in [0.0125, p.cdref] {
            let with = run(&case, &mesh, &p, cdref);
            let w = compare(&without, &with, &p, cdref).unwrap_or_else(|e| panic!("{name}: {e}"));
            worst = worst.max(w);
        }
        // What the comparison would say to a baseline drag that leaked
        // into the lift, a moment, the Trefftz plane, a hinge moment, a
        // strip or a sensitivity, or that had another size or direction.
        let with = run(&case, &mesh, &p, 0.0125);
        let leaks: [(&str, Leak); 7] = [
            ("lift", |s| s.totals.loads.cl += 1e-12),
            ("pitching moment", |s| s.totals.loads.cm.y += 1e-12),
            ("yawing moment", |s| s.totals.loads.cm.z += 1e-12),
            ("Trefftz drag", |s| s.far_field.value.cd += 1e-12),
            ("lift by w", |s| s.totals.derivs.u[2].cl += 1e-12),
            ("side force by v", |s| s.totals.derivs.u[1].cy += 1e-12),
            ("drag by pitch rate", |s| s.totals.derivs.u[4].cd += 1e-12),
        ];
        for (what, leak) in leaks {
            let mut off = with.clone();
            leak(&mut off);
            assert_eq!(
                compare(&without, &off, &p, 0.0125).unwrap_err(),
                "a value the baseline drag has no part in changed",
                "{name}: {what}"
            );
        }
        if let Some(h) = with.hinges.first() {
            let mut off = with.clone();
            off.hinges[0].value = h.value + 1e-12;
            assert!(
                compare(&without, &off, &p, 0.0125).is_err(),
                "{name}: hinge"
            );
        }
        let mut off = with.clone();
        off.totals.loads.cd += 1e-12;
        let e = compare(&without, &off, &p, 0.0125).unwrap_err();
        assert!(e.starts_with("CD: "), "{name}: {e}");
        assert!(
            compare(&without, &with, &p, 0.0125 * (1.0 + 1e-10)).is_err(),
            "{name}"
        );
    }
    eprintln!("worst error of a changed value: {worst:e}");
}

fn sample(with_bodies: bool) -> &'static (Case, Mesh) {
    static VANILLA: OnceLock<(Case, Mesh)> = OnceLock::new();
    static BD: OnceLock<(Case, Mesh)> = OnceLock::new();
    if with_bodies {
        BD.get_or_init(|| load_case("bd"))
    } else {
        VANILLA.get_or_init(|| load_case("vanilla"))
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    /// At any angles, rotation and deflections, on vanilla and on bd
    /// (bodies and a drag polar).
    #[test]
    fn at_any_state(
        alpha in -15.0f64..15.0,
        beta in -15.0f64..15.0,
        rates in prop::array::uniform3(-0.2f64..0.2),
        deflections in prop::array::uniform4(-10.0f64..10.0),
        cdref in 0.001f64..0.1,
        with_bodies in any::<bool>(),
    ) {
        let (case, mesh) = sample(with_bodies);
        let h = &case.avl.header;
        let refs = references(h);
        let dtr = std::f64::consts::PI / 180.0;
        let p = OperatingPoint {
            alpha: alpha * dtr,
            beta: beta * dtr,
            wrot: Vec3::new(
                rates[0] * 2.0 / refs.bref,
                rates[1] * 2.0 / refs.cref,
                rates[2] * 2.0 / refs.bref,
            ),
            delcon: deflections[..mesh.n_controls].to_vec(),
            mach: h.mach,
            xyz_ref: h.xyz_ref,
            cdref: 0.0,
        };
        let without = run(case, mesh, &p, 0.0);
        let with = run(case, mesh, &p, cdref);
        let checked = compare(&without, &with, &p, cdref);
        prop_assert!(checked.is_ok(), "{:?}", checked);
        // Twice the baseline drag adds twice as much.
        let twice = run(case, mesh, &p, 2.0 * cdref);
        prop_assert!(compare(&without, &twice, &p, 2.0 * cdref).is_ok());
        prop_assert!(compare(&without, &twice, &p, cdref).is_err());
    }
}
