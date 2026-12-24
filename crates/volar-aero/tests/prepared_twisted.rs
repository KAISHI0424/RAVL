//! T2724: `Prepared::twisted`, a setup with the design variables' twist
//! built into its unit solutions. States solved on it with zero design
//! variables are the ones solved with them on the plain setup, to 1e-12 of
//! the case's largest total (the sums' order differs); a zero twist keeps
//! every bit; the fast solve sees the twist also when its velocities were
//! built before.

mod common;

use common::{N_STATE, ft_values, load_case};
use volar_aero::{AxisOptions, OperatingPoint, Prepared, Solution, operating_point};

fn numbers(ft: &[f64; 30], s: &Solution) -> Vec<f64> {
    let mut v: Vec<f64> = ft[N_STATE..].to_vec();
    v.extend(s.hinges.iter().map(|h| h.value));
    v.extend(&s.dcp);
    v
}

#[test]
fn a_twisted_setup_is_the_design_variables_at_every_state() {
    for (name, values) in [
        ("testdes", &[1.0, -2.0, 3.0, 0.5, -4.0][..]),
        ("supra", &[2.0, -1.5, 1.0, 0.75, -0.5, 3.0, 1.0, -2.0]),
    ] {
        let (case, mesh) = load_case(name);
        assert!((1..=values.len()).contains(&mesh.n_designs), "{name}");
        let deldes = &values[..mesh.n_designs];
        let zero = vec![0.0; mesh.n_designs];
        let axes = AxisOptions::default();
        let state = operating_point(&case.run, &case.avl.header, mesh.n_controls, 0, axes);
        let base = state.unwrap_or(OperatingPoint {
            alpha: 0.05,
            beta: 0.0,
            wrot: volar_geom::Vec3::ZERO,
            delcon: vec![1.0; mesh.n_controls],
            mach: 0.0,
            xyz_ref: case.avl.header.xyz_ref,
            cdref: 0.0,
        });
        let new = || Prepared::new(&case.avl, &mesh, base.mach, base.xyz_ref, base.xyz_ref);
        let plain = new().unwrap();
        let (_, early) = (plain.unit_velocities(), new().unwrap());
        let _ = early.unit_velocities();
        let twisted = early.twisted(deldes);
        for alpha in [-0.1, 0.0, 0.07] {
            let what = format!("{name} at {alpha}");
            let p = OperatingPoint {
                alpha,
                ..base.clone()
            };
            let list = |s: &Solution| numbers(&ft_values(&case, &p, s), s);
            let want = list(&plain.solve(&case.avl, &mesh, &p, deldes).unwrap());
            let flat = list(&plain.solve(&case.avl, &mesh, &p, &zero).unwrap());
            let size = want[..30 - N_STATE]
                .iter()
                .fold(1e-3f64, |a, x| a.max(x.abs()));
            let far = |a: &[f64]| -> f64 {
                assert_eq!(a.len(), want.len(), "{what}");
                let diff = a.iter().zip(&want).map(|(x, y)| (x - y).abs());
                diff.fold(0.0, f64::max) / size
            };
            assert!(far(&flat) > 1e-3, "{what}: the twist changes the state");
            let got = list(&twisted.solve(&case.avl, &mesh, &p, &zero).unwrap());
            assert!(far(&got) <= 1e-12, "{what}: {:e}", far(&got));
            let fast = list(&twisted.solve_fast(&case.avl, &mesh, &p, &zero).unwrap());
            assert!(far(&fast) <= 1e-12, "{what}: fast {:e}", far(&fast));
            let cl = twisted.strip_cl0(&mesh, &p, &zero);
            for (j, (a, b)) in cl
                .iter()
                .zip(plain.strip_cl0(&mesh, &p, deldes))
                .enumerate()
            {
                assert!((a - b).abs() <= 1e-12, "{what}: strip {j}: {a} vs {b}");
            }
        }
        let same = new().unwrap().twisted(&zero);
        for u in 0..6 {
            assert_eq!(same.unit_gamma(u), plain.unit_gamma(u), "{name} unit {u}");
        }
    }
}

#[test]
#[should_panic(expected = "one DELDES per design")]
fn too_few_values() {
    let (case, mesh) = load_case("testdes");
    let xyz = case.avl.header.xyz_ref;
    let prep = Prepared::new(&case.avl, &mesh, 0.0, xyz, xyz).unwrap();
    let _ = prep.twisted(&vec![0.0; mesh.n_designs - 1]);
}
