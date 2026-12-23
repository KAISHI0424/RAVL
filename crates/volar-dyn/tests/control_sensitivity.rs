//! T1227: `control_entries` (B's column change per unit of a control's
//! force or moment derivative) against the difference of two SYSMATs' B
//! at the derivative plus and minus one half, for every control, axis and
//! reference run case with controls, to 1e-12 of the largest entry; and
//! `control_sensitivity` against `w^H` times that difference.

#![allow(clippy::needless_range_loop)]

mod common;

use common::inputs_of;
use volar_dyn::eigen::{control_sensitivity, eigenmodes, left_modes};
use volar_dyn::sysmat::{Missing, NSYS, control_entries, ip, sysmat};
use volar_testdata::{SYS_CASES, sys_dump};

#[test]
fn entries_equal_sysmat_differences() {
    let (mut columns, mut systems) = (0, 0);
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let nc = inp.cftot_d.len();
            if nc == 0 {
                continue;
            }
            let a = sysmat(&inp).unwrap().a;
            let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
            let left = left_modes(&a, &modes).unwrap();
            for moment in [false, true] {
                for axis in 0..3 {
                    let entries = control_entries(&inp, moment, axis).unwrap();
                    let sens = control_sensitivity(&inp, &left, moment, axis).unwrap();
                    assert_eq!(sens.len(), modes.len());
                    for n in 0..nc {
                        let moved = |x: f64| {
                            let mut p = inp.clone();
                            let t = if moment {
                                &mut p.cmtot_d
                            } else {
                                &mut p.cftot_d
                            };
                            t[n][axis] += x;
                            sysmat(&p).unwrap().b
                        };
                        let (b1, b0) = (moved(0.5), moved(-0.5));
                        let db: Vec<f64> = (0..NSYS).map(|i| b1[i][n] - b0[i][n]).collect();
                        // Other columns do not move.
                        for i in 0..NSYS {
                            for m in (0..nc).filter(|&m| m != n) {
                                assert_eq!(b1[i][m], b0[i][m], "{name} column {m}");
                            }
                        }
                        let mut direct = [0.0; NSYS];
                        for &(i, x) in &entries {
                            direct[i] = x;
                        }
                        let big = db.iter().fold(0.0f64, |m, v| m.max(v.abs()));
                        assert!(big > 0.0, "{name} control {n}");
                        for i in 0..NSYS {
                            assert!(
                                (direct[i] - db[i]).abs() <= 1e-12 * big,
                                "{name} run {} control {n} moment {moment} axis {axis} row {i}: {} vs {}",
                                s.run,
                                direct[i],
                                db[i]
                            );
                        }
                        for (l, e) in left.iter().zip(&sens) {
                            let (mut re, mut im) = (0.0, 0.0);
                            for i in 0..NSYS {
                                re += l.vector[i].re * db[i];
                                im -= l.vector[i].im * db[i];
                            }
                            let size = l
                                .vector
                                .iter()
                                .map(|c| c.re.hypot(c.im))
                                .fold(0.0, f64::max)
                                * big;
                            assert!(
                                (e.re - re).abs() <= 1e-12 * size
                                    && (e.im - im).abs() <= 1e-12 * size,
                                "{name} control {n}: {e:?} vs ({re}, {im})"
                            );
                        }
                        columns += 1;
                    }
                }
            }
            systems += 1;
        }
    }
    assert!(systems >= 30, "{systems}");
    assert!(columns >= 6 * systems, "{columns}");
}

#[test]
fn refusals_are_sysmats() {
    let s = &sys_dump("plane").unwrap()[0];
    let mut inp = inputs_of(&s.state);
    inp.parval[ip::IXX] = -1.0;
    assert_eq!(
        control_entries(&inp, true, 0).unwrap_err(),
        vec![Missing::Ixx]
    );
    assert_eq!(
        control_sensitivity(&inp, &[], false, 2).unwrap_err(),
        vec![Missing::Ixx]
    );
    assert_eq!(sysmat(&inp).unwrap_err(), vec![Missing::Ixx]);
}
