//! T1222: `sparse_sensitivity_table` (three products per entry, through
//! `entry_sensitivities` and the direct `derivative_pattern`) against the
//! dense `sensitivity_table` on the 39 reference run cases, to 1e-12 of
//! each mode's largest entry; its refusals; and its speed on b737.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{
    Derivative, eigenmodes, left_modes, sensitivity_table, sparse_sensitivity_table,
};
use volar_dyn::sysmat::{Missing, NSYS, derivative_entries, derivative_pattern, ip, sysmat};
use volar_testdata::{SYS_CASES, sys_dump};

#[test]
fn sparse_table_equals_the_dense_one() {
    let (mut systems, mut worst) = (0, 0.0f64);
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let a = sysmat(&inp).unwrap().a;
            let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
            let left = left_modes(&a, &modes).unwrap();
            let dense = sensitivity_table(&inp, &modes, &left).unwrap();
            let sparse = sparse_sensitivity_table(&inp, &modes, &left).unwrap();
            assert_eq!(sparse.len(), 36);
            for ((dd, drow), (sd, srow)) in dense.iter().zip(&sparse) {
                assert_eq!(dd, sd);
                assert_eq!(drow.len(), modes.len());
                assert_eq!(srow.len(), modes.len());
            }
            for m in 0..modes.len() {
                let big = dense
                    .iter()
                    .map(|(_, r)| r[m].re.hypot(r[m].im))
                    .fold(0.0f64, f64::max);
                assert!(big > 0.0, "{name} run {} mode {m}", s.run);
                for ((d, drow), (_, srow)) in dense.iter().zip(&sparse) {
                    let err = (drow[m].re - srow[m].re).hypot(drow[m].im - srow[m].im);
                    worst = worst.max(err / big);
                    assert!(
                        err <= 1e-12 * big,
                        "{name} run {} mode {m} {}: {:?} vs {:?}",
                        s.run,
                        d.name(),
                        drow[m],
                        srow[m]
                    );
                }
            }
            systems += 1;
        }
    }
    assert_eq!(systems, 39);
    eprintln!("worst difference {worst:e} of the mode's largest entry");
}

#[test]
fn entries_are_the_patterns() {
    let list: Vec<_> = Derivative::all()
        .iter()
        .map(|d| (d.moment, d.axis, d.component))
        .collect();
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let entries = derivative_entries(&inp, &list).unwrap();
            assert_eq!(entries.len(), 36);
            for (&(moment, axis, component), e) in list.iter().zip(&entries) {
                let mut a = [[0.0; NSYS]; NSYS];
                let mut seen = std::collections::HashSet::new();
                for &(i, j, x) in e {
                    assert!(seen.insert((i, j)), "{name} entry repeated");
                    a[i][j] = x;
                }
                assert_eq!(
                    a,
                    derivative_pattern(&inp, moment, axis, component).unwrap()
                );
            }
        }
    }
}

#[test]
fn refusals_are_sysmats() {
    let s = &sys_dump("plane").unwrap()[0];
    let mut inp = inputs_of(&s.state);
    let a = sysmat(&inp).unwrap().a;
    let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
    let left = left_modes(&a, &modes).unwrap();
    inp.parval[ip::VEE] = 0.0;
    assert_eq!(
        sparse_sensitivity_table(&inp, &modes, &left).unwrap_err(),
        vec![Missing::Velocity]
    );
    assert_eq!(sysmat(&inp).unwrap_err(), vec![Missing::Velocity]);
    assert_eq!(
        derivative_entries(&inp, &[(true, 1, 4)]).unwrap_err(),
        vec![Missing::Velocity]
    );
    // No modes: one empty row per derivative.
    let inp = inputs_of(&s.state);
    let empty = sparse_sensitivity_table(&inp, &[], &[]).unwrap();
    assert_eq!(empty.len(), 36);
    assert!(empty.iter().all(|(_, r)| r.is_empty()));
    let names: Vec<_> = empty.iter().map(|(d, _)| *d).collect();
    assert_eq!(names, Derivative::all());
}

#[test]
fn sparse_table_is_faster() {
    let s = &sys_dump("b737").unwrap()[0];
    let inp = inputs_of(&s.state);
    let a = sysmat(&inp).unwrap().a;
    let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
    let left = left_modes(&a, &modes).unwrap();
    let time = |f: &dyn Fn()| {
        let t = std::time::Instant::now();
        for _ in 0..20 {
            f();
        }
        t.elapsed().as_secs_f64()
    };
    // The best of many short turns, the two taking turns, so a spell in
    // which another program has the processor can't slow one of them alone.
    let (mut sparse, mut dense) = (f64::INFINITY, f64::INFINITY);
    for _ in 0..25 {
        sparse = sparse.min(time(&|| {
            std::hint::black_box(sparse_sensitivity_table(&inp, &modes, &left).unwrap());
        }));
        dense = dense.min(time(&|| {
            std::hint::black_box(sensitivity_table(&inp, &modes, &left).unwrap());
        }));
    }
    eprintln!(
        "sparse {sparse:e} s, dense {dense:e} s ({:.1}x)",
        dense / sparse
    );
    assert!(sparse * 5.0 < dense, "{sparse} vs {dense}");
}
