//! T880: the mode summary table: snapshots for every run case of plane,
//! b737 and supra (`tests/data/mode-summary/<name>.txt`,
//! `VOLAR_UPDATE_SNAPSHOTS=1` writes them again), every number read back
//! equal to `mode_infos` to the printed digits, and the columns lined up.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{Eigenvalue, Mode, eigenmodes};
use volar_dyn::listing::mode_summary;
use volar_dyn::names::{ModeInfo, ModeName, mode_infos};
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::{GLIBC_MATH, sys_dump, workspace_root};

/// Each run case's modes and their infos.
type Cases = Vec<(Vec<Mode>, Vec<ModeInfo>)>;

fn summaries(name: &str) -> (String, Cases) {
    let mut text = String::new();
    let mut all = Vec::new();
    for s in sys_dump(name).unwrap() {
        let inp = inputs_of(&s.state);
        let vee = inp.parval[ip::VEE];
        let modes = eigenmodes(&sysmat(&inp).unwrap().a, vee, inp.bref, inp.unitl).unwrap();
        let infos = mode_infos(&modes, vee);
        text.push_str(&mode_summary(s.run, name, &modes, &infos));
        all.push((modes, infos));
    }
    (text, all)
}

/// Whether `printed` is `v` to its printed digits (`{:.4e}`: half a unit
/// of the fourth decimal of the mantissa; `{:.4}`: of the fourth decimal).
fn close(printed: &str, v: f64) -> bool {
    let p: f64 = printed.parse().unwrap();
    let half = if printed.contains('e') {
        5e-5 * 10f64
            .powi(v.abs().log10().floor() as i32)
            .max(f64::MIN_POSITIVE)
    } else {
        5e-5
    };
    (p - v).abs() <= half * (1.0 + 1e-9)
}

#[test]
fn snapshots_and_printed_numbers() {
    for name in ["plane", "b737", "supra"] {
        let (text, all) = summaries(name);
        let path = workspace_root().join(format!("tests/data/mode-summary/{name}.txt"));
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
        // Read the numbers back.
        let mut lines = text.lines();
        for (modes, infos) in &all {
            assert!(lines.next().unwrap().starts_with(" Run case "));
            let header = lines.next().unwrap();
            for (m, i) in modes.iter().zip(infos) {
                let l = lines.next().unwrap();
                assert_eq!(
                    l.len(),
                    header.len(),
                    "{name}: columns line up:\n{header}\n{l}"
                );
                assert_eq!(l[3..16].trim_end(), i.name.label());
                let f: Vec<&str> = l[16..].split_whitespace().collect();
                assert_eq!(f.len(), 7, "{l}");
                assert!(close(f[0], m.value.re) && close(f[1], m.value.im), "{l}");
                assert!(
                    close(f[2], i.natural_frequency) && close(f[3], i.damping_ratio),
                    "{l}"
                );
                for (t, v) in f[4..]
                    .iter()
                    .zip([i.period, i.time_to_half, i.time_to_double])
                {
                    match v {
                        Some(v) => assert!(close(t, v), "{l}"),
                        None => assert_eq!(*t, "-"),
                    }
                }
            }
        }
        assert!(lines.next().is_none());
    }
}

#[test]
fn real_and_complex_modes_line_up() {
    let mode = |re: f64, im: f64| Mode {
        value: Eigenvalue { re, im },
        vector: [volar_dyn::eigen::Complex { re: 0.0, im: 0.0 }; volar_dyn::sysmat::NSYS],
    };
    let modes = [mode(-1.5, 2.0), mode(0.03, 0.0), mode(-4.0, 0.0)];
    let info = |name, w: f64, z: f64, p: Option<f64>, h: Option<f64>, d: Option<f64>| ModeInfo {
        name,
        natural_frequency: w,
        damping_ratio: z,
        period: p,
        time_to_half: h,
        time_to_double: d,
        roll_sideslip: None,
    };
    let infos = [
        info(
            ModeName::DutchRoll,
            2.5,
            0.6,
            Some(std::f64::consts::PI),
            Some(0.4621),
            None,
        ),
        info(ModeName::Spiral, 0.03, -1.0, None, None, Some(23.1049)),
        info(ModeName::Roll, 4.0, 1.0, None, Some(0.1733), None),
    ];
    let text = mode_summary(7, "test", &modes, &infos);
    let want = " Run case 7: test
   mode                 real        imag  freq rad/s   damping    period s    t half s  t double s
   Dutch roll      -1.5000e0    2.0000e0    2.5000e0    0.6000    3.1416e0   4.6210e-1           -
   spiral          3.0000e-2    0.0000e0   3.0000e-2   -1.0000           -           -    2.3105e1
   roll            -4.0000e0    0.0000e0    4.0000e0    1.0000           -   1.7330e-1           -
";
    assert_eq!(text, want);
}

/// T1190: the summary with condition numbers is the plain summary with
/// one more column, `condition`, holding `condition_numbers` to the
/// printed digits, on every run case of plane, b737 and supra.
#[test]
fn condition_column_adds_to_the_summary() {
    use volar_dyn::eigen::condition_numbers;
    use volar_dyn::listing::mode_summary_with_conditions;
    let mut lines = 0;
    for name in ["plane", "b737", "supra"] {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let vee = inp.parval[ip::VEE];
            let a = sysmat(&inp).unwrap().a;
            let modes = eigenmodes(&a, vee, inp.bref, inp.unitl).unwrap();
            let infos = mode_infos(&modes, vee);
            let kappa = condition_numbers(&a, &modes).unwrap();
            let plain = mode_summary(s.run, name, &modes, &infos);
            let with = mode_summary_with_conditions(s.run, name, &modes, &infos, &kappa);
            let (p, w): (Vec<&str>, Vec<&str>) = (plain.lines().collect(), with.lines().collect());
            assert_eq!(p.len(), w.len());
            assert_eq!(p[0], w[0]);
            assert_eq!(w[1], format!("{}   condition", p[1]));
            for (k, (pl, wl)) in p[2..].iter().zip(&w[2..]).enumerate() {
                let extra = wl
                    .strip_prefix(pl)
                    .unwrap_or_else(|| panic!("{name}: {wl}"));
                assert_eq!(extra.len(), 12, "{name}: {wl}");
                assert!(
                    close(extra.trim(), kappa[k]),
                    "{name}: {extra} vs {}",
                    kappa[k]
                );
                assert!(kappa[k] >= 1.0 - 1e-12);
                lines += 1;
            }
        }
    }
    // The modes of the 7 run cases of the three samples, 8 each.
    assert_eq!(lines, 56);
}
