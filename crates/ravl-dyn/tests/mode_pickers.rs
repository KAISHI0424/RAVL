//! T1154: `dutch_roll`, `roll_mode` and `lateral_share` on the 39 sample
//! run cases (SYSMAT fed `sys.txt`'s inputs). Where `mode_infos` names
//! the five classical modes unambiguously (two Dutch-roll modes, one
//! roll mode), the pickers give the same modes; `lateral_share` is in
//! [0, 1], above one half for the lateral modes and below for the
//! longitudinal ones there.

use ravl_dyn::eigen::eigenmodes;
use ravl_dyn::names::{ModeName, dutch_roll, lateral_share, mode_infos, roll_mode};
use ravl_dyn::sysmat::{SysInputs, ip, sysmat};
use ravl_testdata::{SYS_CASES, SysState, sys_dump};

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

#[test]
fn pickers_agree_with_the_classical_names() {
    let (mut checked, mut cases) = (0, 0);
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            cases += 1;
            let inp = inputs_of(&s.state);
            let a = sysmat(&inp).unwrap().a;
            let vee = inp.parval[ip::VEE];
            let modes = eigenmodes(&a, vee, inp.bref, inp.unitl).unwrap();
            let infos = mode_infos(&modes, vee);
            for m in &modes {
                let l = lateral_share(m, vee);
                assert!((0.0..=1.0).contains(&l), "{name} {}: {l}", s.run);
            }
            let named = |n: ModeName| {
                (0..modes.len())
                    .filter(|&k| infos[k].name == n)
                    .collect::<Vec<_>>()
            };
            let (dr, roll) = (named(ModeName::DutchRoll), named(ModeName::Roll));
            if dr.len() != 2 || roll.len() != 1 {
                continue;
            }
            checked += 1;
            let what = format!("{name} run {}", s.run);
            let up = *dr.iter().find(|&&k| modes[k].value.im > 0.0).unwrap();
            assert_eq!(dutch_roll(&modes, vee), Some(up), "{what}");
            if modes[roll[0]].value.re < 0.0 {
                assert_eq!(roll_mode(&modes, vee), Some(roll[0]), "{what}");
            }
            for (k, i) in infos.iter().enumerate() {
                let lateral = matches!(
                    i.name,
                    ModeName::DutchRoll | ModeName::Roll | ModeName::Spiral
                );
                let l = lateral_share(&modes[k], vee);
                if modes[k].value.re.hypot(modes[k].value.im) > 1e-9 {
                    assert_eq!(l > 0.5, lateral, "{what} mode {k} ({:?}): {l}", i.name);
                }
            }
        }
    }
    eprintln!("{checked} of {cases} run cases checked");
    assert_eq!(cases, 39);
    assert!(checked >= 30, "{checked}");
}
