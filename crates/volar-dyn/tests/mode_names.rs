//! T108: mode names, frequencies, damping ratios and time scales on the 39
//! sample run cases (SYSMAT fed `sys.txt`'s inputs). Every case has the
//! five classical modes (short-period, phugoid and Dutch-roll pairs, a
//! roll and a spiral mode) when it flies straight and level (no bank, no
//! sideslip, no rotation: the longitudinal and lateral motions decouple),
//! the short period is faster than the phugoid, and the names of plane,
//! b737 and supra are pinned with their values. In banked turns the motions
//! couple and the names are the nearest classical ones.

use volar_dyn::eigen::{Complex, Eigenvalue, Mode, eigenmodes};
use volar_dyn::names::{ModeName, mode_info, mode_infos};
use volar_dyn::sysmat::{NSYS, SysInputs, ip, je, sysmat};
use volar_testdata::{SYS_CASES, SysState, sys_dump};

fn inputs_of(st: &SysState) -> SysInputs {
    let half = |v: &[f64; 6], m: usize| [v[3 * m], v[3 * m + 1], v[3 * m + 2]];
    SysInputs {
        parval: st.parval.clone().try_into().unwrap(),
        unitl: st.refs[0],
        sref: st.refs[1],
        cref: st.refs[2],
        bref: st.refs[3],
        amass: st.amass,
        ainer: st.ainer,
        vinf: st.vinf,
        wrot: st.wrot,
        cftot: half(&st.ftot, 0),
        cmtot: half(&st.ftot, 1),
        cftot_u: st.ftot_u.map(|r| half(&r, 0)),
        cmtot_u: st.ftot_u.map(|r| half(&r, 1)),
        cftot_d: st.ftot_d.iter().map(|r| half(r, 0)).collect(),
        cmtot_d: st.ftot_d.iter().map(|r| half(r, 1)).collect(),
    }
}

/// The named modes of every run case of `name`: (run case, name,
/// eigenvalue, straight and level).
fn named(name: &str) -> Vec<(usize, ModeName, Eigenvalue, bool)> {
    let mut out = Vec::new();
    for s in sys_dump(name).unwrap() {
        // Round-off (below 1e-9) of a zero counts as zero.
        let level = s.state.beta.abs() < 1e-9
            && s.state.wrot.iter().all(|w| w.abs() < 1e-9)
            && s.state.parval[ip::PHI].abs() < 1e-9;
        let inp = inputs_of(&s.state);
        let a = sysmat(&inp).unwrap().a;
        let vee = inp.parval[ip::VEE];
        let modes = eigenmodes(&a, vee, inp.bref, inp.unitl).unwrap();
        for (m, i) in modes.iter().zip(mode_infos(&modes, vee)) {
            out.push((s.run, i.name, m.value, level));
        }
    }
    out
}

#[test]
fn every_level_run_case_has_the_five_classical_modes() {
    use ModeName::*;
    let (mut cases, mut turns) = (0, 0);
    for name in SYS_CASES {
        let all = named(name);
        let runs: std::collections::BTreeSet<usize> = all.iter().map(|m| m.0).collect();
        for run in runs {
            let modes: Vec<_> = all.iter().filter(|m| m.0 == run).collect();
            let count = |n: ModeName| modes.iter().filter(|m| m.1 == n).count();
            let what = format!("{name} run {run}: {modes:?}");
            // Both modes of a conjugate pair get the same name.
            for m in &modes {
                if m.2.im != 0.0 {
                    let pair = modes.iter().find(|p| p.2.re == m.2.re && p.2.im == -m.2.im);
                    assert_eq!(pair.map(|p| p.1), Some(m.1), "{what}");
                }
            }
            if !modes[0].3 {
                turns += 1;
                continue;
            }
            assert_eq!(
                [ShortPeriod, Phugoid, DutchRoll, Roll, Spiral].map(count),
                [2, 2, 2, 1, 1],
                "{what}"
            );
            // The Dutch roll oscillates; the roll and spiral modes do not.
            // The short period and phugoid are a pair each, or (when
            // overdamped, as bd2's case 4) two real modes each.
            for m in &modes {
                match m.1 {
                    DutchRoll => assert_ne!(m.2.im, 0.0, "{what}"),
                    Roll | Spiral => assert_eq!(m.2.im, 0.0, "{what}"),
                    ShortPeriod | Phugoid => {}
                }
            }
            let sizes = |n: ModeName| {
                modes
                    .iter()
                    .filter(|m| m.1 == n)
                    .map(|m| m.2.re.hypot(m.2.im))
                    .fold((f64::INFINITY, 0.0f64), |(lo, hi), x| {
                        (lo.min(x), hi.max(x))
                    })
            };
            assert!(sizes(ShortPeriod).0 > sizes(Phugoid).1, "{what}");
            let size = |n: ModeName| sizes(n).1;
            assert!(size(Roll) > 10.0 * size(Spiral), "{what}");
            cases += 1;
        }
    }
    // 33 straight and level run cases and 6 turns (bd, bd2, bdc cases 4, 5).
    assert_eq!((cases, turns), (33, 6));
}

/// A mode name with AVL's eigenvalue (re, im).
type Named = (ModeName, f64, f64);

/// b737's run case 1 in eig.txt: short period, phugoid, Dutch roll (re,
/// im), roll, spiral.
const B737: [f64; 8] = [
    -0.69010101,
    1.6587398,
    -0.98895786e-3,
    0.51790617e-1,
    -0.29194212,
    1.8705108,
    -2.5698921,
    -0.17841780e-1,
];

/// supra's run case 1, in the same order.
const SUPRA: [f64; 8] = [
    -9.7225367,
    4.0133703,
    -0.15252555,
    1.0200592,
    -1.1031398,
    2.5795733,
    -17.421361,
    0.16770092e-1,
];

/// plane, b737 and supra run case 1: each name with AVL's eigenvalue (as
/// eig.txt prints it, positive imaginary part).
#[test]
fn names_of_plane_b737_and_supra() {
    use ModeName::*;
    let want: [(&str, [Named; 5]); 3] = [
        (
            "plane",
            [
                (ShortPeriod, -7.0555741, 6.7357809),
                (Phugoid, -0.64809432e-2, 0.52063909),
                (DutchRoll, -0.24925205, 2.0099451),
                (Roll, -12.903133, 0.0),
                (Spiral, 0.17024165e-1, 0.0),
            ],
        ),
        (
            "b737",
            [
                (ShortPeriod, B737[0], B737[1]),
                (Phugoid, B737[2], B737[3]),
                (DutchRoll, B737[4], B737[5]),
                (Roll, B737[6], 0.0),
                (Spiral, B737[7], 0.0),
            ],
        ),
        (
            "supra",
            [
                (ShortPeriod, SUPRA[0], SUPRA[1]),
                (Phugoid, SUPRA[2], SUPRA[3]),
                (DutchRoll, SUPRA[4], SUPRA[5]),
                (Roll, SUPRA[6], 0.0),
                (Spiral, SUPRA[7], 0.0),
            ],
        ),
    ];
    for (name, modes) in want {
        let got = named(name);
        for (n, re, im) in modes {
            let m = got
                .iter()
                .find(|m| m.0 == 1 && m.1 == n && m.2.im >= 0.0)
                .unwrap_or_else(|| panic!("{name}: no {n:?}"));
            let tol = 1e-6 * re.hypot(im);
            assert!(
                (m.2.re - re).abs() <= tol && (m.2.im - im).abs() <= tol,
                "{name} {n:?}: {:?}",
                m.2
            );
        }
    }
}

fn mode(re: f64, im: f64, states: &[(usize, f64)]) -> Mode {
    let mut vector = [Complex { re: 0.0, im: 0.0 }; NSYS];
    for &(j, x) in states {
        vector[j] = Complex { re: x, im: 0.0 };
    }
    Mode {
        value: Eigenvalue { re, im },
        vector,
    }
}

#[test]
fn frequencies_damping_and_time_scales() {
    let ln2 = std::f64::consts::LN_2;
    // A stable oscillation: -3 +- 4i (|lambda| = 5).
    let i = mode_info(&mode(-3.0, 4.0, &[(je::W, 10.0), (je::Q, 1.0)]), 20.0);
    assert_eq!(i.name, ModeName::ShortPeriod);
    assert_eq!(i.natural_frequency, 5.0);
    assert_eq!(i.damping_ratio, 0.6);
    assert_eq!(i.period, Some(2.0 * std::f64::consts::PI / 4.0));
    assert_eq!(i.time_to_half, Some(ln2 / 3.0));
    assert_eq!(i.time_to_double, None);
    // An unstable real lateral mode dominated by heading rate: spiral.
    let i = mode_info(&mode(0.02, 0.0, &[(je::R, 1.0), (je::PH, 0.01)]), 20.0);
    assert_eq!(i.name, ModeName::Spiral);
    assert_eq!(i.damping_ratio, -1.0);
    assert_eq!((i.period, i.time_to_half), (None, None));
    assert_eq!(i.time_to_double, Some(ln2 / 0.02));
    // Bank angle first: roll. Speed first: phugoid. Sideslip oscillation:
    // Dutch roll.
    let roll = mode_info(&mode(-8.0, 0.0, &[(je::PH, 1.0), (je::P, -8.0)]), 20.0);
    assert_eq!(roll.name, ModeName::Roll);
    let ph = mode_info(&mode(-0.01, 0.3, &[(je::U, 5.0), (je::TH, 0.1)]), 20.0);
    assert_eq!(ph.name, ModeName::Phugoid);
    let dr = mode_info(&mode(-0.3, 2.0, &[(je::V, 2.0), (je::R, 0.5)]), 20.0);
    assert_eq!(dr.name, ModeName::DutchRoll);
    assert_eq!(ModeName::DutchRoll.label(), "Dutch roll");
}
