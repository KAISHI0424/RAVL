//! T1229: `listing::sensitivity_report` for plane and b737, pinned in
//! `tests/data/sensitivity/{plane,b737}-report.txt` (`VOLAR_UPDATE_SNAPSHOTS=1`
//! writes them again), and every printed number read back equal to the
//! table's entry at its printed digits. T1230: `sensitivity_report_pairs`
//! prints each conjugate pair once.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{
    damping_change, eigenmodes, left_modes, sparse_sensitivity_table, top_sensitivities,
};
use volar_dyn::listing::{sensitivity_report, sensitivity_report_pairs};
use volar_dyn::names::mode_infos;
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::{GLIBC_MATH, sys_dump, workspace_root};

fn rounded(x: f64) -> f64 {
    format!("{x:.4e}").parse().unwrap()
}

#[test]
fn reports_read_back_and_match_snapshots() {
    for name in ["plane", "b737"] {
        let inp = inputs_of(&sys_dump(name).unwrap()[0].state);
        let vee = inp.parval[ip::VEE];
        let a = sysmat(&inp).unwrap().a;
        let modes = eigenmodes(&a, vee, inp.bref, inp.unitl).unwrap();
        let left = left_modes(&a, &modes).unwrap();
        let infos = mode_infos(&modes, vee);
        let table = sparse_sensitivity_table(&inp, &modes, &left).unwrap();
        let n = 4;
        let text = sensitivity_report(&modes, &infos, &table, n);
        // Read back: each mode block's rows, in order.
        let mut lines = text.lines();
        assert_eq!(
            lines.next().unwrap(),
            " Eigenvalue changes per unit derivative (top 4)"
        );
        for (k, m) in modes.iter().enumerate() {
            assert_eq!(lines.next().unwrap(), "");
            let head = lines.next().unwrap();
            assert!(
                head.starts_with(&format!(" mode {}: {} (", k + 1, infos[k].name.label())),
                "{head}"
            );
            let cols = lines.next().unwrap();
            let complex = m.value.im != 0.0;
            assert_eq!(
                cols.split_whitespace().count(),
                if complex { 9 } else { 5 },
                "{cols}"
            );
            for (d, e) in top_sensitivities(&table, k, n) {
                let row = lines.next().unwrap();
                let w: Vec<&str> = row.split_whitespace().collect();
                assert_eq!(w[0], d.name());
                let nums: Vec<f64> = w[1..].iter().map(|t| t.parse().unwrap()).collect();
                let mut want = vec![rounded(e.re), rounded(e.im)];
                if complex {
                    let c = damping_change(m.value, e).unwrap();
                    want.push(rounded(c.damping_ratio));
                    want.push(rounded(c.natural_frequency));
                }
                assert_eq!(nums, want, "{name} {row}");
                // Fixed width: 3 + 10 + 13 per number.
                assert_eq!(row.len(), 13 + 13 * want.len(), "{row}");
            }
        }
        assert_eq!(lines.next(), None);
        let path = workspace_root().join(format!("tests/data/sensitivity/{name}-report.txt"));
        if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
            std::fs::write(&path, &text).unwrap();
        }
        let want = std::fs::read_to_string(&path)
            .unwrap()
            .replace("\r\n", "\n");
        if GLIBC_MATH {
            assert_eq!(text, want, "{name}");
        } else {
            assert_eq!(text.lines().count(), want.lines().count(), "{name}");
        }
    }
}

#[test]
fn no_rows_and_no_modes() {
    let inp = inputs_of(&sys_dump("plane").unwrap()[0].state);
    let vee = inp.parval[ip::VEE];
    let a = sysmat(&inp).unwrap().a;
    let modes = eigenmodes(&a, vee, inp.bref, inp.unitl).unwrap();
    let left = left_modes(&a, &modes).unwrap();
    let infos = mode_infos(&modes, vee);
    let table = sparse_sensitivity_table(&inp, &modes, &left).unwrap();
    let text = sensitivity_report(&modes, &infos, &table, 0);
    // Title, then a blank, a heading and a column line per mode.
    assert_eq!(text.lines().count(), 1 + 3 * modes.len());
    assert_eq!(
        sensitivity_report(&[], &[], &[], 3),
        " Eigenvalue changes per unit derivative (top 3)\n"
    );
}

/// The blocks of a report: (heading line, whole block text).
fn blocks(text: &str) -> Vec<(String, String)> {
    text.split("\n\n")
        .skip(1)
        .map(|b| (b.lines().next().unwrap().to_string(), b.to_string()))
        .collect()
}

#[test]
fn pairs_once() {
    for name in ["plane", "b737"] {
        let inp = inputs_of(&sys_dump(name).unwrap()[0].state);
        let vee = inp.parval[ip::VEE];
        let a = sysmat(&inp).unwrap().a;
        let modes = eigenmodes(&a, vee, inp.bref, inp.unitl).unwrap();
        let left = left_modes(&a, &modes).unwrap();
        let infos = mode_infos(&modes, vee);
        let table = sparse_sensitivity_table(&inp, &modes, &left).unwrap();
        let all = sensitivity_report(&modes, &infos, &table, 3);
        let once = sensitivity_report_pairs(&modes, &infos, &table, 3);
        assert_eq!(all.lines().next(), once.lines().next());
        let (ball, bonce) = (blocks(&all), blocks(&once));
        let distinct = modes.iter().filter(|m| m.value.im >= 0.0).count();
        let pairs = modes.iter().filter(|m| m.value.im > 0.0).count();
        assert_eq!(bonce.len(), distinct, "{name}");
        assert_eq!(ball.len(), distinct + pairs, "{name}");
        assert!(pairs > 0, "{name}");
        // Each block of the short report is the full report's block of
        // that mode, in the same order.
        let mut it = ball.iter();
        for b in &bonce {
            assert!(it.any(|x| x == b), "{name}: {}", b.0);
            assert!(!b.0.contains(", -"), "{name}: {}", b.0);
        }
        let path = workspace_root().join(format!("tests/data/sensitivity/{name}-pairs.txt"));
        if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
            std::fs::write(&path, &once).unwrap();
        }
        let want = std::fs::read_to_string(&path)
            .unwrap()
            .replace("\r\n", "\n");
        if GLIBC_MATH {
            assert_eq!(once, want, "{name}");
        } else {
            assert_eq!(once.lines().count(), want.lines().count(), "{name}");
        }
    }
}
