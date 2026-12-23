//! T897: the mode table over a sweep: for plane's speed sweep every row's
//! names and numbers, read back from the text, equal `mode_infos` of that
//! row's own system to the printed digits; `sweep_inputs` makes the same
//! rows as `root_locus`; the text is pinned in
//! `tests/data/locus/plane-velocity-modes.txt` (`VOLAR_UPDATE_SNAPSHOTS=1`
//! writes it again).

mod common;

use common::inputs_of;
use volar_dyn::eigen::eigenmodes;
use volar_dyn::locus::{LocusError, inputs_locus, root_locus, sweep_inputs, sweep_mode_table};
use volar_dyn::names::mode_infos;
use volar_dyn::sysmat::{Missing, ip, sysmat};
use volar_testdata::{GLIBC_MATH, sys_dump, workspace_root};

/// Whether `printed` (Rust `{:.Ne}` or `{:.N}`) is `v` to half a unit of
/// its last digit.
fn close(printed: &str, v: f64) -> bool {
    let p: f64 = printed.parse().unwrap();
    let digits = printed
        .split(['e', 'E'])
        .next()
        .unwrap()
        .split('.')
        .nth(1)
        .map_or(0, str::len) as i32;
    let unit = if printed.contains('e') && p != 0.0 {
        10f64.powi(p.abs().log10().floor() as i32 - digits)
    } else {
        10f64.powi(-digits)
    };
    (p - v).abs() <= 0.5 * unit * (1.0 + 1e-9) + 1e-300
}

#[test]
fn plane_speed_sweep() {
    let inp = inputs_of(&sys_dump("plane").unwrap()[0].state);
    let v0 = inp.parval[ip::VEE];
    let values: Vec<f64> = (0..=8).map(|k| v0 * (0.8 + 0.05 * f64::from(k))).collect();
    let rows = sweep_inputs(&inp, ip::VEE, &values);
    // The same rows as root_locus's own.
    assert_eq!(
        inputs_locus(&rows).unwrap(),
        root_locus(&inp, ip::VEE, &values).unwrap()
    );
    let text = sweep_mode_table("velocity", &rows).unwrap();
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("# modes over velocity"));
    assert!(lines.next().unwrap().starts_with("#      velocity  mode"));
    for (v, p) in &rows {
        let vee = p.parval[ip::VEE];
        let modes = eigenmodes(&sysmat(p).unwrap().a, vee, p.bref, p.unitl).unwrap();
        for (m, i) in modes.iter().zip(mode_infos(&modes, vee)) {
            let l = lines.next().unwrap();
            assert_eq!(l[17..30].trim_end(), i.name.label(), "{l}");
            let f: Vec<&str> = l[..17]
                .split_whitespace()
                .chain(l[30..].split_whitespace())
                .collect();
            assert_eq!(f.len(), 5, "{l}");
            for (t, x) in f.iter().zip([
                *v,
                m.value.re,
                m.value.im,
                i.natural_frequency,
                i.damping_ratio,
            ]) {
                assert!(close(t, x), "{l}: {t} vs {x}");
            }
        }
    }
    assert!(lines.next().is_none());
    let path = workspace_root().join("tests/data/locus/plane-velocity-modes.txt");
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
}

#[test]
fn a_refused_row_stops_the_table() {
    let inp = inputs_of(&sys_dump("plane").unwrap()[0].state);
    let rows = sweep_inputs(&inp, ip::MASS, &[inp.parval[ip::MASS], 0.0]);
    assert_eq!(
        sweep_mode_table("mass", &rows),
        Err(LocusError::Refused(0.0, vec![Missing::Mass]))
    );
}
