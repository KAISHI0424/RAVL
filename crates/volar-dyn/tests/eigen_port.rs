//! T106: the eigenvalues of SYSMAT's system against AVL's MODE output
//! (`reference/outputs/<case>/eig.txt`, written by its `N` command and
//! `W`). The system comes from `sysmat` fed `sys.txt`'s inputs (T338);
//! every eigenvalue AVL kept must be one of VOLAR's, to AVL's 8 printed
//! digits, and VOLAR keeps no other (AVL's ETOL filter).

use volar_dyn::eigen::eigenvalues;
use volar_dyn::sysmat::{SysInputs, ip, sysmat};
use volar_testdata::{SYS_CASES, SysState, outputs_dir, parse_eig, sys_dump};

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
fn eigenvalues_match_avls_eig_files() {
    let mut matched = 0;
    for name in SYS_CASES {
        let text = std::fs::read_to_string(outputs_dir().join(name).join("eig.txt")).unwrap();
        let avl = parse_eig(&text).unwrap();
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let sys = sysmat(&inp).unwrap();
            let got = eigenvalues(&sys.a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
            let want: Vec<_> = avl.iter().filter(|e| e.run_case == s.run).collect();
            assert_eq!(got.len(), want.len(), "{name} run {}: {got:?}", s.run);
            let mut used = vec![false; got.len()];
            for w in &want {
                let size = w.re.hypot(w.im);
                let k = (0..got.len())
                    .filter(|&k| !used[k])
                    .min_by(|&a, &b| {
                        let d = |k: usize| (got[k].re - w.re).hypot(got[k].im - w.im);
                        d(a).total_cmp(&d(b))
                    })
                    .unwrap();
                let d = (got[k].re - w.re).hypot(got[k].im - w.im);
                assert!(
                    d <= 1e-7 * size,
                    "{name} run {}: AVL {w:?}, nearest VOLAR {:?}",
                    s.run,
                    got[k]
                );
                used[k] = true;
                matched += 1;
            }
        }
    }
    // 312 eigenvalues of the 39 run cases of the 9 samples with eig.txt.
    assert_eq!(matched, 312);
}
