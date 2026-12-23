//! T889: control participation `|w^H b_j|`: the modal coordinates of `B`'s
//! columns on exact families `S diag(d) S^-1`, and plane's controls (the
//! elevator moves only the longitudinal modes, aileron and rudder only the
//! lateral ones).

mod common;

use common::inputs_of;
use faer::linalg::solvers::DenseSolveCore;
use volar_dyn::eigen::{control_participation, eigenmodes, left_modes};
use volar_dyn::names::{ModeName, mode_infos};
use volar_dyn::sysmat::{NSYS, ip, sysmat};
use volar_testdata::sys_dump;

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(64))]

    #[test]
    fn modal_coordinates_of_b(
        r in proptest::collection::vec(-1.0f64..1.0, NSYS * NSYS),
        bv in proptest::collection::vec(-1.0f64..1.0, NSYS * 2),
    ) {
        // Eigenvalues -1 ... -12 with eigenvectors the columns of S.
        let s = faer::Mat::<f64>::from_fn(NSYS, NSYS, |i, j| {
            r[i * NSYS + j] + if i == j { 4.0 } else { 0.0 }
        });
        let si = s.partial_piv_lu().inverse();
        let a: [[f64; NSYS]; NSYS] = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                (0..NSYS).map(|k| s[(i, k)] * (-1.0 - k as f64) * si[(k, j)]).sum()
            })
        });
        let b: Vec<Vec<f64>> = (0..NSYS).map(|i| vec![bv[2 * i], bv[2 * i + 1]]).collect();
        let modes = eigenmodes(&a, 1.0, 1.0, 1.0).unwrap();
        proptest::prop_assert_eq!(modes.len(), NSYS);
        let left = left_modes(&a, &modes).unwrap();
        let got = control_participation(&left, &b);
        let mut peak = 0.0f64;
        let mut want = vec![[0.0; 2]; NSYS];
        for (m, row) in modes.iter().zip(&mut want) {
            let k = (-m.value.re - 1.0).round() as usize;
            // v = s_k / |s_k| (times a phase), so w^H = |s_k| row k of S^-1.
            let norm = (0..NSYS).map(|i| s[(i, k)] * s[(i, k)]).sum::<f64>().sqrt();
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = norm * (0..NSYS).map(|i| si[(k, i)] * b[i][j]).sum::<f64>().abs();
                peak = peak.max(*cell);
            }
        }
        for (g, w) in got.iter().zip(&want) {
            for j in 0..2 {
                proptest::prop_assert!(
                    (g[j] - w[j]).abs() <= 1e-12 * peak.max(1.0),
                    "{:?} vs {:?}", g, w
                );
            }
        }
    }
}

#[test]
fn plane_controls_split_by_motion() {
    let s = &sys_dump("plane").unwrap()[0];
    let inp = inputs_of(&s.state);
    let sys = sysmat(&inp).unwrap();
    let vee = inp.parval[ip::VEE];
    let modes = eigenmodes(&sys.a, vee, inp.bref, inp.unitl).unwrap();
    let left = left_modes(&sys.a, &modes).unwrap();
    let part = control_participation(&left, &sys.b);
    assert_eq!(part[0].len(), 3, "aileron, elevator, rudder");
    for (info, row) in mode_infos(&modes, vee).iter().zip(&part) {
        // Each mode's own scale: the spiral's left vector is large (an
        // ill-conditioned mode), so one peak over all modes hides the rest.
        let peak = row.iter().fold(0.0f64, |m, x| m.max(*x));
        let lon = matches!(info.name, ModeName::ShortPeriod | ModeName::Phugoid);
        let (moved, still) = if lon {
            (vec![1], vec![0, 2])
        } else {
            (vec![0, 2], vec![1])
        };
        for j in still {
            assert!(
                row[j] <= 1e-12 * peak,
                "{} control {j}: {:e}",
                info.name.label(),
                row[j]
            );
        }
        for j in moved {
            assert!(
                row[j] >= 1e-6 * peak,
                "{} control {j}: {:e}",
                info.name.label(),
                row[j]
            );
        }
    }
}
