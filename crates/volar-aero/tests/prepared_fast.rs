//! T790 (improvement plan B3a): `Prepared::solve_fast`, the solve from a
//! prepared model whose velocities come from the unit solutions'
//! velocities (T788, T789) instead of `VELSUM`'s O(N²) sums.
//!
//! - On every untrimmed reference case, every number of the FT output, the
//!   hinge moments and the loading across the surfaces equal
//!   `Prepared::solve`'s to 1e-12 of the case's largest total.
//! - `Prepared::solve` (the AVL-compatible path) is untouched: it equals
//!   `solve` bit for bit, before and after a fast solve built the unit
//!   velocities.
//! - The unit velocities are built once: a second fast solve reuses them.

mod common;

use common::{N_STATE, ft_values, load_case, untrimmed_cases};
use volar_aero::{AxisOptions, Prepared, Solution, operating_point, solve};

const TOL: f64 = 1e-12;

/// Every number of a solution that is compared, with the case's largest
/// total (at least 1e-3) as the scale.
fn numbers(ft: &[f64; 30], s: &Solution) -> Vec<f64> {
    let mut v: Vec<f64> = ft[N_STATE..].to_vec();
    for h in &s.hinges {
        v.push(h.value);
        v.extend(h.u);
        v.extend(&h.d);
    }
    v.extend(&s.dcp);
    v
}

fn bits(s: &Solution) -> String {
    format!("{s:?}")
}

#[test]
fn the_fast_solve_matches_the_solve_on_every_untrimmed_case() {
    let (mut cases, mut worst) = (0, 0.0f64);
    for (name, ir) in untrimmed_cases() {
        let what = format!("{name} {ir}");
        let (case, mesh) = load_case(&name);
        let p = operating_point(
            &case.run,
            &case.avl.header,
            mesh.n_controls,
            ir - 1,
            AxisOptions::default(),
        )
        .unwrap_or_else(|e| panic!("{what}: {e}"));
        let deldes = vec![0.0; mesh.n_designs];
        let prep = Prepared::new(&case.avl, &mesh, p.mach, p.xyz_ref, p.xyz_ref).unwrap();
        let fresh = solve(&case.avl, &mesh, &p, &deldes).unwrap();
        let exact = prep.solve(&case.avl, &mesh, &p, &deldes).unwrap();
        assert_eq!(bits(&exact), bits(&fresh), "{what}: Prepared::solve");
        let fast = prep.solve_fast(&case.avl, &mesh, &p, &deldes).unwrap();
        let uv: *const _ = prep.unit_velocities();
        let again = prep.solve_fast(&case.avl, &mesh, &p, &deldes).unwrap();
        assert!(
            std::ptr::eq(uv, prep.unit_velocities()),
            "{what}: built once"
        );
        assert_eq!(bits(&again), bits(&fast), "{what}: the second fast solve");
        let after = prep.solve(&case.avl, &mesh, &p, &deldes).unwrap();
        assert_eq!(bits(&after), bits(&fresh), "{what}: solve after solve_fast");

        let want = numbers(&ft_values(&case, &p, &exact), &exact);
        let got = numbers(&ft_values(&case, &p, &fast), &fast);
        assert_eq!(got.len(), want.len(), "{what}");
        let size = want[..30 - N_STATE]
            .iter()
            .fold(1e-3f64, |a, x| a.max(x.abs()));
        for (k, (a, b)) in got.iter().zip(&want).enumerate() {
            let err = (a - b).abs() / size;
            assert!(err <= TOL, "{what}: number {k}: {a:e} vs {b:e} ({err:e})");
            worst = worst.max(err);
        }
        cases += 1;
    }
    eprintln!("{cases} cases, worst {worst:e} of the largest total");
    assert_eq!(cases, 43);
}
