//! T1233: `track_modes` follows b737's modes along a velocity sweep (the
//! reference inputs with VEE scaled 0.8 to 1.2 in 9 steps): the mode names
//! stay on their tracks, overlaps stay high, and a shuffled state's modes
//! are put back on their tracks; a changed mode count is refused.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{Mode, ModeCountChanged, eigenmodes, track_modes};
use volar_dyn::names::mode_infos;
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::sys_dump;

fn sweep() -> (Vec<Vec<Mode>>, Vec<f64>) {
    let base = inputs_of(&sys_dump("b737").unwrap()[0].state);
    let mut states = Vec::new();
    let mut vees = Vec::new();
    for i in 0..9 {
        let mut inp = base.clone();
        inp.parval[ip::VEE] *= 0.8 + 0.05 * f64::from(i);
        let a = sysmat(&inp).unwrap().a;
        states.push(eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap());
        vees.push(inp.parval[ip::VEE]);
    }
    (states, vees)
}

fn overlap(a: &Mode, b: &Mode) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (x, y) in a.vector.iter().zip(&b.vector) {
        re += x.re * y.re + x.im * y.im;
        im += x.re * y.im - x.im * y.re;
    }
    re.hypot(im)
}

#[test]
fn names_stay_on_their_tracks() {
    let (states, vees) = sweep();
    let order = track_modes(&states).unwrap();
    assert_eq!(order.len(), 9);
    let n = states[0].len();
    assert!(n >= 8, "{n}");
    let names: Vec<Vec<String>> = states
        .iter()
        .zip(&vees)
        .map(|(m, &v)| {
            mode_infos(m, v)
                .iter()
                .map(|i| i.name.label().to_string())
                .collect()
        })
        .collect();
    let mut worst = 1.0f64;
    for k in 0..n {
        // Each state's order is a permutation.
        for o in &order {
            let mut seen = o.clone();
            seen.sort_unstable();
            assert_eq!(seen, (0..n).collect::<Vec<_>>());
        }
        for s in 1..9 {
            let (j, p) = (order[s][k], order[s - 1][k]);
            assert_eq!(names[s][j], names[0][k], "track {k} state {s}");
            // Conjugate pairs: the sign of the imaginary part stays.
            assert_eq!(
                states[s][j].value.im.signum(),
                states[0][k].value.im.signum(),
                "track {k} state {s}"
            );
            worst = worst.min(overlap(&states[s - 1][p], &states[s][j]));
        }
    }
    assert!(worst > 0.9, "worst overlap {worst}");
}

#[test]
fn a_shuffled_state_is_put_back() {
    let (mut states, _) = sweep();
    let plain = track_modes(&states).unwrap();
    let n = states[4].len();
    // Reverse state 4's modes: the tracks find them at the mirrored places.
    states[4].reverse();
    let order = track_modes(&states).unwrap();
    for k in 0..n {
        assert_eq!(order[4][k], n - 1 - plain[4][k], "track {k}");
        for s in [0, 1, 2, 3, 5, 6, 7, 8] {
            assert_eq!(order[s][k], plain[s][k], "track {k} state {s}");
        }
    }
}

#[test]
fn counts_must_stay() {
    let (mut states, _) = sweep();
    states[6].pop();
    let e = track_modes(&states).unwrap_err();
    let n = states[0].len();
    assert_eq!(
        e,
        ModeCountChanged {
            index: 6,
            found: n - 1,
            expected: n
        }
    );
    assert_eq!(
        e.to_string(),
        format!("state 7 has {} modes, the first state {n}", n - 1)
    );
    assert!(track_modes(&[]).unwrap().is_empty());
    assert_eq!(
        track_modes(&states[..1]).unwrap(),
        vec![(0..n).collect::<Vec<_>>()]
    );
}
