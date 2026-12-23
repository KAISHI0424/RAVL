//! T949: `inputs_locus_with` takes the system builder. With SYSMAT it is
//! `inputs_locus` bit for bit; the row helpers `level_speed_inputs` and
//! `mass_inputs` fed to `inputs_locus` give `level_speed_locus` and
//! `mass_locus` bit for bit, and `sweep_inputs` gives `root_locus`; with
//! APPMAT every row holds that row's APPMAT eigenvalues bit for bit (each
//! sample state of the reference dumps), and a refused row is
//! `LocusError::Refused` with APPMAT's missing parameters.

use volar_dyn::eigen::eigenvalues;
use volar_dyn::locus::{
    LocusError, LocusRow, inputs_locus, inputs_locus_with, level_speed_inputs, level_speed_locus,
    mass_inputs, mass_locus, root_locus, sweep_inputs,
};
use volar_dyn::sysmat::{Missing, NSYS, SysInputs, appmat, ip, sysmat};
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

/// A row's value and eigenvalues as bits.
type RowBits = (u64, Vec<Option<(u64, u64)>>);

fn bits(rows: &[LocusRow]) -> Vec<RowBits> {
    rows.iter()
        .map(|r| {
            (
                r.value.to_bits(),
                r.eigenvalues
                    .iter()
                    .map(|e| e.map(|e| (e.re.to_bits(), e.im.to_bits())))
                    .collect(),
            )
        })
        .collect()
}

fn sorted(mut v: Vec<(u64, u64)>) -> Vec<(u64, u64)> {
    v.sort_unstable();
    v
}

#[test]
fn sysmat_builder_and_row_helpers_equal_the_old_entries() {
    let mut states = 0;
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let v = inp.parval[ip::VEE];
            let speeds = [0.8 * v, v, 1.3 * v];
            let rows = sweep_inputs(&inp, ip::VEE, &speeds);
            assert_eq!(
                bits(&inputs_locus_with(&rows, sysmat).unwrap()),
                bits(&inputs_locus(&rows).unwrap()),
                "{name}"
            );
            assert_eq!(
                bits(&inputs_locus(&rows).unwrap()),
                bits(&root_locus(&inp, ip::VEE, &speeds).unwrap()),
                "{name}"
            );
            let m = inp.parval[ip::MASS];
            let masses = [0.5 * m, m, 2.0 * m];
            assert_eq!(
                bits(&inputs_locus(&mass_inputs(&inp, &masses)).unwrap()),
                bits(&mass_locus(&inp, &masses).unwrap()),
                "{name}"
            );
            if inp.parval[ip::CL] > 0.0 {
                assert_eq!(
                    bits(&inputs_locus(&level_speed_inputs(&inp, &speeds).unwrap()).unwrap()),
                    bits(&level_speed_locus(&inp, &speeds).unwrap()),
                    "{name}"
                );
            }
            states += 1;
        }
    }
    assert!(states >= 9, "{states}");
}

#[test]
fn appmat_rows_hold_appmat_eigenvalues() {
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let r = sysmat(&inp).unwrap().r;
            let v = inp.parval[ip::VEE];
            let rows = sweep_inputs(&inp, ip::VEE, &[0.9 * v, v, 1.1 * v]);
            let locus = inputs_locus_with(&rows, |p| appmat(p, r)).unwrap();
            assert_ne!(bits(&locus), bits(&inputs_locus(&rows).unwrap()), "{name}");
            for ((value, p), row) in rows.iter().zip(&locus) {
                assert_eq!(row.value.to_bits(), value.to_bits());
                let want: Vec<(u64, u64)> =
                    eigenvalues(&appmat(p, r).unwrap().a, p.parval[ip::VEE], p.bref, p.unitl)
                        .unwrap()
                        .iter()
                        .map(|e| (e.re.to_bits(), e.im.to_bits()))
                        .collect();
                let got: Vec<(u64, u64)> = row
                    .eigenvalues
                    .iter()
                    .flatten()
                    .map(|e| (e.re.to_bits(), e.im.to_bits()))
                    .collect();
                assert_eq!(sorted(got), sorted(want), "{name} at {value}");
            }
        }
    }
}

#[test]
fn a_refused_appmat_row_stops_the_locus() {
    let s = &sys_dump("plane").unwrap()[0];
    let inp = inputs_of(&s.state);
    let rows = sweep_inputs(&inp, ip::MASS, &[inp.parval[ip::MASS], 0.0]);
    let e = inputs_locus_with(&rows, |p| appmat(p, [0.0; NSYS])).unwrap_err();
    assert_eq!(e, LocusError::Refused(0.0, vec![Missing::Mass]));
}
