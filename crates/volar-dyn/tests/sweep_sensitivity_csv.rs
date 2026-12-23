//! T1234: `sweep_sensitivity_csv` along `track_modes`' order on a b737
//! velocity sweep, read back by `read_sweep_sensitivity_csv` bit for bit
//! equal to each state's table at the tracked mode; refusals with lines.

#![allow(clippy::needless_range_loop)]

mod common;

use common::inputs_of;
use volar_dyn::eigen::{sensitivity_sweep, track_modes};
use volar_dyn::listing::{
    SWEEP_SENSITIVITY_CSV_HEADER, read_sweep_sensitivity_csv, sweep_sensitivity_csv,
};
use volar_dyn::names::mode_infos;
use volar_dyn::sysmat::ip;
use volar_testdata::sys_dump;

#[test]
fn csv_reads_back_along_the_tracks() {
    let base = inputs_of(&sys_dump("b737").unwrap()[0].state);
    let inputs: Vec<_> = (0..9)
        .map(|i| {
            let mut inp = base.clone();
            inp.parval[ip::VEE] *= 0.8 + 0.05 * f64::from(i);
            inp
        })
        .collect();
    let states = sensitivity_sweep(&inputs).unwrap();
    let modes: Vec<_> = states.iter().map(|s| s.modes.clone()).collect();
    let order = track_modes(&modes).unwrap();
    let infos: Vec<_> = states
        .iter()
        .zip(&inputs)
        .map(|(s, inp)| mode_infos(&s.modes, inp.parval[ip::VEE]))
        .collect();
    let text = sweep_sensitivity_csv(&states, &order, &infos);
    assert_eq!(text.lines().next(), Some(SWEEP_SENSITIVITY_CSV_HEADER));
    let rows = read_sweep_sensitivity_csv(&text).unwrap();
    let n = modes[0].len();
    assert_eq!(rows.len(), 9 * n * 36);
    let mut it = rows.iter();
    for (s, st) in states.iter().enumerate() {
        for k in 0..n {
            let j = order[s][k];
            for (d, row) in &st.table {
                let r = it.next().unwrap();
                assert_eq!((r.state, r.track), (s + 1, k + 1));
                assert_eq!(r.name, infos[s][j].name.label());
                assert_eq!(r.derivative, d.name());
                assert_eq!(r.change.re.to_bits(), row[j].re.to_bits());
                assert_eq!(r.change.im.to_bits(), row[j].im.to_bits());
            }
        }
    }
    // A track keeps its mode name along the sweep.
    for k in 1..=n {
        let mut names: Vec<_> = rows
            .iter()
            .filter(|r| r.track == k)
            .map(|r| &r.name)
            .collect();
        names.dedup();
        assert_eq!(names.len(), 1, "track {k}");
    }
    assert_eq!(
        read_sweep_sensitivity_csv(&text.replace('\n', "\r\n")).unwrap(),
        rows
    );
    assert_eq!(
        sweep_sensitivity_csv(&[], &[], &[]),
        format!("{SWEEP_SENSITIVITY_CSV_HEADER}\n")
    );
}

#[test]
fn refusals_name_the_line() {
    let h = SWEEP_SENSITIVITY_CSV_HEADER;
    let r = |t: &str| read_sweep_sensitivity_csv(t).unwrap_err().to_string();
    assert_eq!(r("state\n"), format!("line 1: expected the header {h}"));
    assert_eq!(r(""), format!("line 1: expected the header {h}"));
    assert!(
        read_sweep_sensitivity_csv(&format!("{h}\n"))
            .unwrap()
            .is_empty()
    );
    let good = "1,2,roll,Cl_p,-1.5,0";
    assert_eq!(
        read_sweep_sensitivity_csv(&format!("{h}\n{good}\n"))
            .unwrap()
            .len(),
        1
    );
    for (row, why) in [
        ("1,2,roll,Cl_p,-1.5", "expected 6 fields, found 5"),
        ("1,2,roll,Cl_p,-1.5,0,", "expected 6 fields, found 7"),
        ("0,2,roll,Cl_p,-1.5,0", "not a state number: \"0\""),
        ("1,x,roll,Cl_p,-1.5,0", "not a track number: \"x\""),
        ("1,2,,Cl_p,-1.5,0", "empty name"),
        ("1,2,roll,,-1.5,0", "empty name"),
        ("1,2,roll,Cl_p,y,0", "not a number: \"y\""),
        ("1,2,roll,Cl_p,1,", "not a number: \"\""),
    ] {
        assert_eq!(
            r(&format!("{h}\n{good}\n{row}\n")),
            format!("line 3: {why}"),
            "{row}"
        );
    }
}
