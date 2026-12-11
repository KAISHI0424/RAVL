//! T338: `sysmat` against AVL's own SYSMAT. `reference/outputs/<case>/sys.txt`
//! (tools/sysdump, T374 and T839) holds, per run case of plane, b737 and
//! supra, what SYSMAT read (PARVAL, UNITL, the references, AMASS, AINER,
//! VINF, WROT, CFTOT, CMTOT and their derivatives, all at 17 digits) and
//! the ASYS, BSYS and RSYS it built. Fed the same inputs, `sysmat` must
//! give the same matrices: bit for bit with glibc's math library, else to
//! 1e-12 of each matrix's largest entry.

use ravl_dyn::sysmat::{Missing, SysInputs, ip, sysmat};
use ravl_testdata::{SYS_CASES, SystemMatrices, sys_dump};

fn inputs(s: &SystemMatrices) -> SysInputs {
    let st = &s.state;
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

fn assert_close(what: &str, got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{what}");
    let peak = want.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    for (k, (x, y)) in got.iter().zip(want).enumerate() {
        let ok = if ravl_testdata::GLIBC_MATH {
            x.to_bits() == y.to_bits()
        } else {
            (x - y).abs() <= 1e-12 * peak
        };
        assert!(ok, "{what} entry {k}: {x:e} vs AVL {y:e}");
    }
}

#[test]
fn sysmat_equals_avls_on_every_run_case() {
    let mut runs = 0;
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let what = format!("{name} run {}", s.run);
            let sys = sysmat(&inputs(&s)).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            let a: Vec<f64> = sys.a.iter().flatten().copied().collect();
            let want: Vec<f64> = s.sysmat.a.iter().flatten().copied().collect();
            assert_close(&format!("{what} ASYS"), &a, &want);
            let b: Vec<f64> = sys.b.iter().flatten().copied().collect();
            let want: Vec<f64> = s.sysmat.b.iter().flatten().copied().collect();
            assert_close(&format!("{what} BSYS"), &b, &want);
            assert_close(&format!("{what} RSYS"), &sys.r, &s.sysmat.r);
            runs += 1;
        }
    }
    assert_eq!(runs, 7);
}

/// Without speed, mass or a principal inertia AVL builds nothing and
/// lists every missing parameter in its order.
#[test]
fn missing_parameters_are_listed_in_avls_order() {
    let s = &sys_dump("plane").unwrap()[0];
    let base = inputs(s);
    let mut inp = base.clone();
    inp.parval[ip::VEE] = 0.0;
    inp.parval[ip::IXX + 1] = -1.0;
    assert_eq!(sysmat(&inp).unwrap_err(), [Missing::Velocity, Missing::Iyy]);
    let mut inp = base.clone();
    inp.parval[ip::MASS] = 0.0;
    inp.parval[ip::IXX] = 0.0;
    inp.parval[ip::IXX + 2] = 0.0;
    assert_eq!(
        sysmat(&inp).unwrap_err(),
        [Missing::Mass, Missing::Ixx, Missing::Izz]
    );
    assert_eq!(
        Missing::Velocity.message(),
        "** Zero Velocity.  Specify with run file or M menu"
    );
}

/// The kinematic rows (phi, theta, psi, x, y, z) do not depend on the
/// aerodynamics: doubling every aerodynamic total leaves them unchanged and
/// changes the force rows' residuals.
#[test]
fn kinematic_rows_ignore_the_aerodynamics() {
    use ravl_dyn::sysmat::je;
    let s = &sys_dump("supra").unwrap()[2];
    let base = inputs(s);
    let mut inp = base.clone();
    for v in inp.cftot.iter_mut().chain(&mut inp.cmtot) {
        *v *= 2.0;
    }
    let (a0, a1) = (sysmat(&base).unwrap(), sysmat(&inp).unwrap());
    for row in [je::PH, je::TH, je::PS, je::X, je::Y, je::Z] {
        assert_eq!(a0.a[row], a1.a[row]);
        assert_eq!(a0.r[row], a1.r[row]);
    }
    assert_ne!(a0.r[je::U], a1.r[je::U]);
}

/// The run case's extra derivatives (`CL_a`, `CL_u`, `CM_a`, `CM_u`
/// parameters; zero in every sample) act like changes of the totals'
/// derivatives: `CL_a` adds to d(CFz)/dw, `CL_u` subtracts from d(CFz)/du,
/// `CM_a` adds to d(CMy)/dw and `CM_u` subtracts from d(CMy)/du.
#[test]
fn extra_derivatives_act_like_total_derivatives() {
    let s = &sys_dump("supra").unwrap()[1];
    let base = inputs(s);
    let d = 0.37;
    let check = |param: usize, change: &dyn Fn(&mut SysInputs)| {
        let mut with_param = base.clone();
        with_param.parval[param] = d;
        let mut with_total = base.clone();
        change(&mut with_total);
        let (x, y) = (sysmat(&with_param).unwrap(), sysmat(&with_total).unwrap());
        let peak = y.a.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
        for (p, q) in x.a.iter().flatten().zip(y.a.iter().flatten()) {
            assert!(
                (p - q).abs() <= 1e-13 * peak,
                "parameter {param}: {p:e} vs {q:e}"
            );
        }
        assert_ne!(x.a, sysmat(&base).unwrap().a, "parameter {param}");
    };
    check(ip::CLA, &|i| i.cftot_u[2][2] += d);
    check(ip::CLU, &|i| i.cftot_u[0][2] -= d);
    check(ip::CMA, &|i| i.cmtot_u[2][1] += d);
    check(ip::CMU, &|i| i.cmtot_u[0][1] -= d);
}
