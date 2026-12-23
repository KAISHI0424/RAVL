//! T1226: `top_sensitivities` ranks a mode's derivatives by the size of
//! their eigenvalue change: plane's leaders as T877's snapshot test names
//! them, and on the 39 reference run cases the list equals a full sort of
//! the row, with ties in table order.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{
    Derivative, Eigenvalue, eigenmodes, left_modes, sparse_sensitivity_table, top_sensitivities,
};
use volar_dyn::names::mode_infos;
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::{SYS_CASES, sys_dump};

fn size(e: &Eigenvalue) -> f64 {
    e.re.hypot(e.im)
}

#[test]
fn plane_leaders() {
    let inp = inputs_of(&sys_dump("plane").unwrap()[0].state);
    let vee = inp.parval[ip::VEE];
    let a = sysmat(&inp).unwrap().a;
    let modes = eigenmodes(&a, vee, inp.bref, inp.unitl).unwrap();
    let left = left_modes(&a, &modes).unwrap();
    let table = sparse_sensitivity_table(&inp, &modes, &left).unwrap();
    for (k, i) in mode_infos(&modes, vee).iter().enumerate() {
        let top = top_sensitivities(&table, k, 1);
        let want = match i.name.label() {
            "short period" => "Cm_w",
            "phugoid" => "Cm_u",
            "roll" => "Cl_p",
            "Dutch roll" | "spiral" => "Cn_v",
            other => panic!("unexpected mode {other}"),
        };
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].0.name(), want, "{}", i.name.label());
        assert_eq!(
            top[0].1,
            table.iter().find(|(d, _)| d.name() == want).unwrap().1[k]
        );
    }
}

#[test]
fn lists_equal_full_sorts() {
    let mut systems = 0;
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let a = sysmat(&inp).unwrap().a;
            let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
            let left = left_modes(&a, &modes).unwrap();
            let table = sparse_sensitivity_table(&inp, &modes, &left).unwrap();
            for k in 0..modes.len() {
                // Full sort by hand: selection by largest size, earliest first.
                let mut rest: Vec<(usize, Derivative, Eigenvalue)> = table
                    .iter()
                    .enumerate()
                    .map(|(i, (d, r))| (i, *d, r[k]))
                    .collect();
                let mut full = Vec::new();
                while !rest.is_empty() {
                    let mut best = 0;
                    for j in 1..rest.len() {
                        if size(&rest[j].2) > size(&rest[best].2) {
                            best = j;
                        }
                    }
                    let (_, d, e) = rest.remove(best);
                    full.push((d, e));
                }
                for n in [0, 1, 5, 36, 50] {
                    let top = top_sensitivities(&table, k, n);
                    assert_eq!(top.len(), n.min(36));
                    assert_eq!(top[..], full[..n.min(36)], "{name} mode {k} n {n}");
                }
            }
            systems += 1;
        }
    }
    assert_eq!(systems, 39);
}

#[test]
fn ties_keep_table_order() {
    let e = |re: f64, im: f64| Eigenvalue { re, im };
    let all = Derivative::all();
    // Sizes 1, 5, 5 (as 3-4i), 0, 1.
    let table = vec![
        (all[0], vec![e(1.0, 0.0)]),
        (all[1], vec![e(0.0, 5.0)]),
        (all[2], vec![e(3.0, -4.0)]),
        (all[3], vec![e(0.0, 0.0)]),
        (all[4], vec![e(-1.0, 0.0)]),
    ];
    let names: Vec<_> = top_sensitivities(&table, 0, 10)
        .iter()
        .map(|(d, _)| d.name())
        .collect();
    assert_eq!(names, ["CX_v", "CX_w", "CX_u", "CX_q", "CX_p"]);
    assert!(top_sensitivities(&[], 0, 3).is_empty());
}
