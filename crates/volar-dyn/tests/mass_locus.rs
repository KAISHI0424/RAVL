//! T875: eigenvalues over the mass with the radii of gyration kept: the
//! row at the run case's own mass is T377's one-point sweep bit for bit,
//! every row is the system with the mass and the six inertias scaled
//! together, and plane keeps its phugoid and spiral over 0.7 to 1.3 times
//! its mass.

use volar_dyn::eigen::{Eigenvalue, eigenmodes, eigenvalues};
use volar_dyn::locus::{LocusError, mass_locus, root_locus};
use volar_dyn::names::{ModeName, mode_infos};
use volar_dyn::sysmat::{Missing, SysInputs, ip, sysmat};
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

/// The run case with mass `m` and the inertias scaled by `m / m0`.
fn scaled(inp: &SysInputs, m: f64) -> SysInputs {
    let mut p = inp.clone();
    let f = m / inp.parval[ip::MASS];
    p.parval[ip::MASS] = m;
    for k in ip::IXX..ip::IXX + 6 {
        p.parval[k] = inp.parval[k] * f;
    }
    p
}

fn bits(mut v: Vec<Eigenvalue>) -> Vec<(u64, u64)> {
    let mut k: Vec<(u64, u64)> = v
        .drain(..)
        .map(|e| (e.re.to_bits(), e.im.to_bits()))
        .collect();
    k.sort_unstable();
    k
}

#[test]
fn rows_are_the_scaled_systems_on_every_sample() {
    let mut systems = 0;
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let m0 = inp.parval[ip::MASS];
            let own = mass_locus(&inp, &[m0]).unwrap();
            assert_eq!(
                own,
                root_locus(&inp, ip::MASS, &[m0]).unwrap(),
                "{name} run {}",
                s.run
            );
            let masses: Vec<f64> = [0.7, 0.85, 1.0, 1.15, 1.3].iter().map(|f| f * m0).collect();
            let rows = mass_locus(&inp, &masses).unwrap();
            for (r, &m) in rows.iter().zip(&masses) {
                let p = scaled(&inp, m);
                for k in ip::IXX..ip::IXX + 6 {
                    let (a, b) = (p.parval[k] / m, inp.parval[k] / m0);
                    assert!(
                        (a - b).abs() <= 1e-15 * b.abs().max(1e-300) || a == b,
                        "{name}: radius of gyration {k}"
                    );
                }
                let want = eigenvalues(&sysmat(&p).unwrap().a, p.parval[ip::VEE], p.bref, p.unitl)
                    .unwrap();
                let got: Vec<Eigenvalue> = r.eigenvalues.iter().flatten().copied().collect();
                assert_eq!(bits(got), bits(want), "{name} run {} mass {m}", s.run);
            }
            systems += 1;
        }
    }
    assert_eq!(systems, 39);
}

#[test]
fn plane_keeps_its_phugoid_and_spiral() {
    let inp = inputs_of(&sys_dump("plane").unwrap()[0].state);
    let m0 = inp.parval[ip::MASS];
    for k in 0..=12 {
        let m = m0 * (0.7 + 0.05 * f64::from(k));
        let p = scaled(&inp, m);
        let vee = p.parval[ip::VEE];
        let modes = eigenmodes(&sysmat(&p).unwrap().a, vee, p.bref, p.unitl).unwrap();
        let names: Vec<ModeName> = mode_infos(&modes, vee).iter().map(|i| i.name).collect();
        let count = |n: ModeName| names.iter().filter(|&&x| x == n).count();
        assert_eq!(count(ModeName::Phugoid), 2, "mass {m}: {names:?}");
        assert_eq!(count(ModeName::Spiral), 1, "mass {m}: {names:?}");
    }
}

#[test]
fn a_zero_mass_is_refused() {
    let inp = inputs_of(&sys_dump("plane").unwrap()[0].state);
    let e = mass_locus(&inp, &[inp.parval[ip::MASS], 0.0]).unwrap_err();
    assert!(
        matches!(e, LocusError::Refused(v, ref m) if v == 0.0 && m.contains(&Missing::Mass)),
        "{e:?}"
    );
}
