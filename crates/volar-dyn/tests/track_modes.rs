//! T1233: `track_modes` follows b737's modes along a velocity sweep (the
//! reference inputs with VEE scaled 0.8 to 1.2 in 9 steps): the mode names
//! stay on their tracks, overlaps stay high, and a shuffled state's modes
//! are put back on their tracks; a changed mode count is refused. T2819:
//! conjugate pairs stay together along CG sweeps in which they split into
//! two real modes and meet again.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{Eigenvalue, Mode, ModeCountChanged, eigenmodes, track_modes};
use volar_dyn::names::mode_infos;
use volar_dyn::sysmat::{SysInputs, ip, sysmat};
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

/// The moving modes with the CG `x` of `CREF` further aft, trimmed by a couple.
fn cg_aft(base: &SysInputs, x: f64) -> Vec<Mode> {
    let p = base
        .with_cg_moved([x * base.cref, 0.0, 0.0])
        .with_moments_held(base.cmtot);
    let mut modes = eigenmodes(&sysmat(&p).unwrap().a, 0.0, p.bref, p.unitl).unwrap();
    modes.retain(|m| (m.value.re, m.value.im) != (0.0, 0.0));
    modes
}

/// The value on each track at each state.
fn tracked(states: &[Vec<Mode>]) -> Vec<Vec<Eigenvalue>> {
    let order = track_modes(states).unwrap();
    let values = states.iter().zip(&order);
    values
        .map(|(m, o)| o.iter().map(|&j| m[j].value).collect())
        .collect()
}

/// T2819: plane's phugoid splits at 0.442 of the chord, and its short period
/// at 0.4325. The two real roots leave from where the pair was: the steps of
/// their tracks fall with the sweep's (as its square root), and every other
/// track hardly moves.
#[test]
fn the_real_roots_of_a_split_leave_from_the_pair() {
    let base = inputs_of(&sys_dump("plane").unwrap()[0].state);
    // The largest step of the phugoid's tracks and of the other slow ones.
    let largest = |step: f64, count: i32| {
        let at = |i: i32| cg_aft(&base, 0.4 + step * f64::from(i));
        let tracks = tracked(&(0..=count).map(at).collect::<Vec<_>>());
        let start = &tracks[0];
        let phugoid: Vec<usize> = (0..8)
            .filter(|&k| start[k].im != 0.0 && start[k].im.abs() < 0.5)
            .collect();
        let [a, b] = phugoid[..] else {
            panic!("{phugoid:?}")
        };
        let (plus, minus) = if start[a].im > 0.0 { (a, b) } else { (b, a) };
        for now in &tracks {
            let (p, m) = (now[plus], now[minus]);
            assert!(p.im > 0.0 && p.im == -m.im || p.im == 0.0 && m.im == 0.0 && p.re > m.re);
        }
        let (p, m) = (tracks[count as usize][plus], tracks[count as usize][minus]);
        assert!(p.im == 0.0 && p.re > 0.1 && m.re < -0.2, "{p:?} {m:?}");
        let moved = |k: usize| {
            let steps = tracks.windows(2).map(|w| (w[0][k], w[1][k]));
            steps
                .map(|(x, y)| (x.re - y.re).hypot(x.im - y.im))
                .fold(0.0, f64::max)
        };
        let others = (0..8).filter(|&k| start[k].re > -6.0 && k != plus && k != minus);
        (
            moved(plus).max(moved(minus)),
            others.map(moved).fold(0.0, f64::max),
        )
    };
    let runs =
        [(0.02, 4), (0.005, 16), (0.00125, 64), (0.0003125, 256)].map(|(s, n)| largest(s, n));
    for (w, n) in runs.windows(2).zip(1..) {
        // Four times the steps: half the gap at the split, a quarter elsewhere.
        assert!(w[1].0 < 0.75 * w[0].0, "{n}: {runs:?}");
        assert!(w[1].1 < 0.3 * w[0].1, "{n}: {runs:?}");
    }
    assert!(runs[3].0 < 0.05, "{runs:?}");
}

/// T2819: whatever the step, a pair goes on to a pair, with the signs of its
/// imaginary parts, or to two real modes, the larger one on the track that
/// was above the axis; two real tracks meet the same way round. The modes'
/// order in a state changes nothing. (By the overlaps alone, a half of
/// b737's short period went to a real root of the phugoid with steps of 0.05
/// while the other half met the phugoid.)
#[test]
fn a_pair_stays_together() {
    let mut splits = 0;
    let mut meetings = 0;
    for name in ["plane", "b737", "bd", "supra"] {
        for dump in sys_dump(name).unwrap() {
            let base = inputs_of(&dump.state);
            for step in [0.01, 0.02, 0.05, 0.1, 0.2, -0.05, -0.2] {
                let count = (1.0 / f64::abs(step)).round() as i32;
                let mut states: Vec<_> = (0..=count)
                    .map(|i| cg_aft(&base, step * f64::from(i)))
                    .collect();
                // A mode at zero to the last digit has no place to follow.
                let full = states.iter().take_while(|m| m.len() == 8).count();
                states.truncate(full);
                let tracks = tracked(&states);
                for (s, w) in tracks.windows(2).enumerate() {
                    let (old, new) = (&w[0], &w[1]);
                    let partner = |v: &[Eigenvalue], k: usize| {
                        (0..8)
                            .find(|&j| v[k].im != 0.0 && v[j].re == v[k].re && v[j].im == -v[k].im)
                    };
                    for k in (0..8).filter(|&k| old[k].im > 0.0) {
                        let k2 = partner(old, k).unwrap();
                        let what = format!("{name} step {step} state {s} tracks {k} {k2}");
                        if new[k].im == 0.0 {
                            assert!(new[k2].im == 0.0 && new[k].re >= new[k2].re, "{what}");
                            splits += 1;
                        } else {
                            assert_eq!(partner(new, k), Some(k2), "{what}");
                            assert!(new[k].im > 0.0, "{what}");
                        }
                    }
                    for k in (0..8).filter(|&k| new[k].im > 0.0 && old[k].im == 0.0) {
                        let k2 = partner(new, k).unwrap();
                        assert!(old[k2].im == 0.0 && old[k].re >= old[k2].re);
                        meetings += 1;
                    }
                }
                for m in states.iter_mut().skip(1).step_by(2) {
                    m.reverse();
                }
                assert_eq!(tracked(&states), tracks, "{name} step {step}");
            }
        }
    }
    assert!(splits > 100 && meetings > 40, "{splits} {meetings}");
}

/// T2819, by hand: vectors along axes, so that every overlap is known.
#[test]
fn pairs_and_real_modes_by_hand() {
    let mode = |re: f64, im: f64, along: [f64; 3]| {
        let mut m = sweep().0[0][0].clone();
        m.value = Eigenvalue { re, im };
        for (k, v) in m.vector.iter_mut().enumerate() {
            v.re = along.get(k).copied().unwrap_or(0.0);
            v.im = 0.0;
        }
        m
    };
    let pair = [
        mode(-1.0, 2.0, [1.0, 0.0, 0.0]),
        mode(-1.0, -2.0, [1.0, 0.0, 0.0]),
    ];
    let real = mode(-3.0, 0.0, [0.0, 1.0, 0.0]);
    let before = vec![pair[0].clone(), pair[1].clone(), real.clone()];
    // The best overlap of all is the real track's with one half: but no
    // second real track could meet it there, so it takes the real mode.
    let after = vec![
        mode(-1.1, -1.0, [0.3, 0.95, 0.0]),
        mode(-3.1, 0.0, [0.6, 0.1, 0.0]),
        mode(-1.1, 1.0, [0.3, 0.95, 0.0]),
    ];
    let order = track_modes(&[before.clone(), after]).unwrap();
    assert_eq!(order[1], [2, 0, 1]);
    // The pair splits into the two real modes nearest it, larger one first.
    let after = vec![
        mode(-2.0, 0.0, [0.9, 0.1, 0.0]),
        mode(-3.1, 0.0, [0.2, 0.9, 0.0]),
        mode(-0.5, 0.0, [0.8, 0.1, 0.0]),
    ];
    let order = track_modes(&[before.clone(), after.clone()]).unwrap();
    assert_eq!(order[1], [2, 0, 1]);
    // And the other way: the real tracks 2 and 0 meet, the larger above.
    let order = track_modes(&[after, before]).unwrap();
    assert_eq!(order[1], [1, 2, 0]);
}
