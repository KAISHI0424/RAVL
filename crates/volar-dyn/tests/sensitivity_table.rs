//! T877: the sensitivity table of every mode to the 36 force and moment
//! derivatives: each entry is T865's single-derivative change, bit for
//! bit, on every sample system; plane's table is pinned in
//! `tests/data/sensitivity/plane.txt` (`VOLAR_UPDATE_SNAPSHOTS=1` writes
//! it again).

mod common;

use common::inputs_of;
use volar_dyn::eigen::{Derivative, eigenmodes, eigenvalue_change, left_modes, sensitivity_table};
use volar_dyn::names::mode_infos;
use volar_dyn::sysmat::{NSYS, SysInputs, ip, sysmat};
use volar_testdata::{GLIBC_MATH, SYS_CASES, sys_dump, workspace_root};

/// T865's way: dA from moving the derivative by plus and minus one half.
fn single(inp: &SysInputs, d: Derivative) -> [[f64; NSYS]; NSYS] {
    let c = if d.moment {
        inp.cmtot_u[d.component][d.axis]
    } else {
        inp.cftot_u[d.component][d.axis]
    };
    let moved = |x: f64| {
        let mut p = inp.clone();
        if d.moment {
            p.cmtot_u[d.component][d.axis] = c + x;
        } else {
            p.cftot_u[d.component][d.axis] = c + x;
        }
        sysmat(&p).unwrap().a
    };
    let (a1, a0) = (moved(0.5), moved(-0.5));
    std::array::from_fn(|i| std::array::from_fn(|j| a1[i][j] - a0[i][j]))
}

#[test]
fn entries_equal_single_derivative_changes() {
    let mut systems = 0;
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let a = sysmat(&inp).unwrap().a;
            let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
            let left = left_modes(&a, &modes).unwrap();
            let table = sensitivity_table(&inp, &modes, &left).unwrap();
            assert_eq!(table.len(), 36);
            for (d, row) in &table {
                let da = single(&inp, *d);
                for ((m, l), e) in modes.iter().zip(&left).zip(row) {
                    assert_eq!(
                        *e,
                        eigenvalue_change(m, l, &da),
                        "{name} run {} {}",
                        s.run,
                        d.name()
                    );
                }
            }
            systems += 1;
        }
    }
    assert_eq!(systems, 39);
}

#[test]
fn names_and_order() {
    let all = Derivative::all();
    assert_eq!(all.len(), 36);
    assert_eq!(all[0].name(), "CX_u");
    assert_eq!(all[14].name(), "CZ_w");
    assert_eq!(all[21].name(), "Cl_p");
    assert_eq!(all[28].name(), "Cm_q");
    assert_eq!(all[35].name(), "Cn_r");
    let mut names: Vec<String> = all.iter().map(|d| d.name()).collect();
    names.dedup();
    assert_eq!(names.len(), 36);
}

#[test]
fn plane_table_snapshot() {
    let inp = inputs_of(&sys_dump("plane").unwrap()[0].state);
    let vee = inp.parval[ip::VEE];
    let a = sysmat(&inp).unwrap().a;
    let modes = eigenmodes(&a, vee, inp.bref, inp.unitl).unwrap();
    let left = left_modes(&a, &modes).unwrap();
    let infos = mode_infos(&modes, vee);
    let table = sensitivity_table(&inp, &modes, &left).unwrap();
    let mut text = String::from("# derivative");
    for (m, i) in modes.iter().zip(&infos) {
        text.push_str(&format!(
            " | {} ({:.4e}, {:.4e})",
            i.name.label(),
            m.value.re,
            m.value.im
        ));
    }
    text.push('\n');
    // Round-off (below 1e-12 of the table's largest entry) prints as 0,
    // so the snapshot pins the physics, not the last bits.
    let big = table
        .iter()
        .flat_map(|(_, r)| r.iter().map(|e| e.re.abs().max(e.im.abs())))
        .fold(0.0, f64::max);
    let clean = |x: f64| if x.abs() < 1e-12 * big { 0.0 } else { x };
    for (d, row) in &table {
        text.push_str(&format!("{:<12}", d.name()));
        for e in row {
            text.push_str(&format!(" {:>12.4e} {:>12.4e}", clean(e.re), clean(e.im)));
        }
        text.push('\n');
    }
    let path = workspace_root().join("tests/data/sensitivity/plane.txt");
    if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    if GLIBC_MATH {
        assert_eq!(text, want);
    } else {
        assert_eq!(text.lines().count(), want.lines().count());
    }
    // The derivative that moves each mode most per unit: pitch stiffness
    // for the short period, Cm_u for the phugoid, roll damping for the
    // roll mode, weathercock stability for the Dutch roll and spiral.
    for (k, i) in infos.iter().enumerate() {
        let (d, _) = table
            .iter()
            .max_by(|x, y| {
                let s = |r: &Vec<volar_dyn::eigen::Eigenvalue>| r[k].re.hypot(r[k].im);
                s(&x.1).total_cmp(&s(&y.1))
            })
            .unwrap();
        let want = match i.name.label() {
            "short period" => "Cm_w",
            "phugoid" => "Cm_u",
            "roll" => "Cl_p",
            "Dutch roll" | "spiral" => "Cn_v",
            other => panic!("unexpected mode {other}"),
        };
        assert_eq!(d.name(), want, "{} {:?}", i.name.label(), modes[k].value);
    }
}
