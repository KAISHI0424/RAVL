//! T896: the Dutch roll's roll-to-sideslip ratio `|phi/beta|` from the
//! eigenvector against the free motion: the pure-mode responses to
//! `Re(v)` and `Re(i v)` give the complex amplitude of every state at any
//! time, and their bank-to-sideslip ratio is the same number, on every
//! sample run case with a named Dutch roll; plane's value is pinned.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{Complex, eigenmodes};
use volar_dyn::names::{ModeName, mode_infos, roll_sideslip_ratio};
use volar_dyn::response::{initial_response, mode_initial_state};
use volar_dyn::sysmat::{ip, je, sysmat};
use volar_testdata::{SYS_CASES, sys_dump};

#[test]
fn ratio_equals_the_free_motion_on_every_case() {
    let (mut checked, mut plane) = (0, None);
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let vee = inp.parval[ip::VEE];
            let a = sysmat(&inp).unwrap().a;
            let modes = eigenmodes(&a, vee, inp.bref, inp.unitl).unwrap();
            let infos = mode_infos(&modes, vee);
            for (m, i) in modes.iter().zip(&infos) {
                if i.name != ModeName::DutchRoll || m.value.im <= 0.0 {
                    continue;
                }
                let ratio = roll_sideslip_ratio(m, vee);
                // Two pure-mode motions a quarter cycle apart.
                let t = [0.7 / m.value.im];
                let x1 =
                    initial_response(&a, &mode_initial_state(m, Complex { re: 1.0, im: 0.0 }), &t)
                        [0];
                let x2 =
                    initial_response(&a, &mode_initial_state(m, Complex { re: 0.0, im: 1.0 }), &t)
                        [0];
                let amp = |j: usize| x1[j].hypot(x2[j]);
                let motion = amp(je::PH) / (amp(je::V) / vee);
                assert!(
                    (motion - ratio).abs() <= 1e-9 * ratio,
                    "{name} run {}: {ratio} vs motion {motion}",
                    s.run
                );
                if name == "plane" && s.run == 1 {
                    plane = Some(ratio);
                }
                checked += 1;
            }
        }
    }
    eprintln!("{checked} Dutch rolls");
    assert_eq!(checked, 39, "one Dutch roll per run case");
    let plane = plane.unwrap();
    eprintln!("plane |phi/beta| = {plane}");
    assert!((plane - PLANE).abs() <= 1e-9 * PLANE, "{plane}");
}

/// plane's run case 1 (Linux value; the 1e-9 above covers other libms).
const PLANE: f64 = 0.487_502_166_009_332_6;
