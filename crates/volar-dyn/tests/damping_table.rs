//! T1225: `damping_table` over the sparse sensitivity table, against
//! `damping_change` of the dense table's entries on the 39 reference run
//! cases (to 1e-12 of the mode's largest change), real modes left out,
//! and plane's table pinned in `tests/data/sensitivity/plane-damping.txt`
//! (`VOLAR_UPDATE_SNAPSHOTS=1` writes it again).

mod common;

use common::inputs_of;
use volar_dyn::eigen::{
    damping_change, damping_table, eigenmodes, left_modes, sensitivity_table,
    sparse_sensitivity_table,
};
use volar_dyn::names::mode_infos;
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::{GLIBC_MATH, SYS_CASES, sys_dump, workspace_root};

#[test]
fn entries_are_damping_changes_of_the_dense_table() {
    let (mut systems, mut complex, mut real) = (0, 0, 0);
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let a = sysmat(&inp).unwrap().a;
            let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
            let left = left_modes(&a, &modes).unwrap();
            let dense = sensitivity_table(&inp, &modes, &left).unwrap();
            let sparse = sparse_sensitivity_table(&inp, &modes, &left).unwrap();
            let table = damping_table(&modes, &sparse);
            assert_eq!(table.len(), 36);
            for (k, m) in modes.iter().enumerate() {
                if m.value.im == 0.0 {
                    real += 1;
                    assert!(table.iter().all(|(_, r)| r[k].is_none()), "{name}");
                    continue;
                }
                complex += 1;
                let want: Vec<_> = dense
                    .iter()
                    .map(|(_, r)| damping_change(m.value, r[k]).unwrap())
                    .collect();
                let big_z = want
                    .iter()
                    .map(|c| c.damping_ratio.abs())
                    .fold(0.0, f64::max);
                let big_w = want
                    .iter()
                    .map(|c| c.natural_frequency.abs())
                    .fold(0.0, f64::max);
                assert!(big_z > 0.0 && big_w > 0.0, "{name} run {} mode {k}", s.run);
                for ((d, row), w) in table.iter().zip(&want) {
                    assert_eq!(row.len(), modes.len());
                    let got = row[k].unwrap();
                    assert!(
                        (got.damping_ratio - w.damping_ratio).abs() <= 1e-12 * big_z
                            && (got.natural_frequency - w.natural_frequency).abs() <= 1e-12 * big_w,
                        "{name} run {} mode {k} {}: {got:?} vs {w:?}",
                        s.run,
                        d.name()
                    );
                }
            }
            systems += 1;
        }
    }
    assert_eq!(systems, 39);
    assert!(complex > 0 && real > 0, "{complex} complex, {real} real");
    // An empty table stays empty.
    assert!(damping_table(&[], &[]).is_empty());
}

#[test]
fn plane_damping_snapshot() {
    let inp = inputs_of(&sys_dump("plane").unwrap()[0].state);
    let vee = inp.parval[ip::VEE];
    let a = sysmat(&inp).unwrap().a;
    let modes = eigenmodes(&a, vee, inp.bref, inp.unitl).unwrap();
    let left = left_modes(&a, &modes).unwrap();
    let infos = mode_infos(&modes, vee);
    let table = damping_table(
        &modes,
        &sparse_sensitivity_table(&inp, &modes, &left).unwrap(),
    );
    // Only the complex modes have columns: dzeta and domega_n each.
    let cols: Vec<usize> = (0..modes.len())
        .filter(|&k| modes[k].value.im != 0.0)
        .collect();
    let mut text = String::from("# derivative");
    for &k in &cols {
        text.push_str(&format!(
            " | {} ({:.4e}, {:.4e})",
            infos[k].name.label(),
            modes[k].value.re,
            modes[k].value.im
        ));
    }
    text.push('\n');
    let big = table
        .iter()
        .flat_map(|(_, r)| r.iter().flatten())
        .map(|c| c.damping_ratio.abs().max(c.natural_frequency.abs()))
        .fold(0.0, f64::max);
    let clean = |x: f64| if x.abs() < 1e-12 * big { 0.0 } else { x };
    for (d, row) in &table {
        text.push_str(&format!("{:<12}", d.name()));
        for &k in &cols {
            let c = row[k].unwrap();
            text.push_str(&format!(
                " {:>12.4e} {:>12.4e}",
                clean(c.damping_ratio),
                clean(c.natural_frequency)
            ));
        }
        text.push('\n');
    }
    let path = workspace_root().join("tests/data/sensitivity/plane-damping.txt");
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
    assert_eq!(cols.len(), 6);
    assert_eq!(text.lines().count(), 37);
    // Raising Cm_q (less pitch damping) lowers the short period's damping
    // ratio, raising Cm_w (less pitch stiffness) lowers its frequency, and
    // Cl_p leaves the longitudinal modes alone.
    let row = |n: &str| &table.iter().find(|(d, _)| d.name() == n).unwrap().1;
    let sp = cols
        .iter()
        .copied()
        .find(|&k| infos[k].name.label() == "short period")
        .unwrap();
    assert!(row("Cm_q")[sp].unwrap().damping_ratio < 0.0);
    assert!(row("Cm_w")[sp].unwrap().natural_frequency < 0.0);
    assert_eq!(clean(row("Cl_p")[sp].unwrap().damping_ratio), 0.0);
}
