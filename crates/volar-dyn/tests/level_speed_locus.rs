//! T864: eigenvalues over the flight speed in level flight: the density
//! follows the speed so lift equals weight at the run case's CL, the
//! modes are followed without swaps, and the phugoid's frequency falls
//! with speed, approaching Lanchester's `g sqrt(2) / V` from below.

use volar_dyn::eigen::eigenmodes;
use volar_dyn::locus::{LocusError, level_density, level_speed_locus};
use volar_dyn::names::{ModeName, mode_infos};
use volar_dyn::sysmat::{SysInputs, ip, sysmat};
use volar_testdata::{SysState, sys_dump};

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
fn plane_in_level_flight_over_ten_speeds() {
    let inp = inputs_of(&sys_dump("plane").unwrap()[0].state);
    let (v0, cl) = (inp.parval[ip::VEE], inp.parval[ip::CL]);
    assert!(cl > 0.0);
    // plane's run case is trimmed level: its own density is the level one.
    let own = level_density(&inp, v0, cl);
    assert!(
        (own - inp.parval[ip::RHO]).abs() <= 1e-6 * own,
        "{own} vs {}",
        inp.parval[ip::RHO]
    );
    let speeds: Vec<f64> = (0..10).map(|k| v0 * (0.7 + 0.1 * f64::from(k))).collect();
    let rows = level_speed_locus(&inp, &speeds).unwrap();
    assert_eq!(rows.len(), 10);
    let srefd = inp.sref * inp.unitl * inp.unitl;
    let weight = inp.parval[ip::MASS] * inp.parval[ip::GEE];
    for r in &rows {
        let rho = level_density(&inp, r.value, cl);
        let lift = 0.5 * rho * r.value * r.value * srefd * cl;
        assert!(
            (lift - weight).abs() <= 1e-12 * weight,
            "lift {lift} weight {weight}"
        );
        assert!(r.eigenvalues.iter().all(Option::is_some));
    }
    // No swaps: each column's step is smaller than its distance to any
    // other mode of the next row.
    for w in rows.windows(2) {
        let (a, b) = (&w[0].eigenvalues, &w[1].eigenvalues);
        for (c, x) in a.iter().enumerate() {
            let (x, y) = (x.unwrap(), b[c].unwrap());
            let step = (x.re - y.re).hypot(x.im - y.im);
            for (d, z) in b.iter().enumerate().filter(|&(d, _)| d != c) {
                let z = z.unwrap();
                assert!(
                    step < (x.re - z.re).hypot(x.im - z.im),
                    "column {c} swapped with {d}"
                );
            }
        }
    }
    // The phugoid's column, named from the first row's modes.
    let mut p0 = inp.clone();
    p0.parval[ip::RHO] = level_density(&inp, speeds[0], cl);
    p0.parval[ip::VEE] = speeds[0];
    let modes = eigenmodes(&sysmat(&p0).unwrap().a, speeds[0], inp.bref, inp.unitl).unwrap();
    let infos = mode_infos(&modes, speeds[0]);
    let ph = modes
        .iter()
        .zip(&infos)
        .find(|(m, i)| i.name == ModeName::Phugoid && m.value.im > 0.0)
        .map(|(m, _)| m.value)
        .unwrap();
    let col = rows[0]
        .eigenvalues
        .iter()
        .position(|e| e.unwrap() == ph)
        .expect("the phugoid is in the first row");
    // Lanchester's phugoid has omega V = g sqrt(2). On plane the phugoid
    // couples with the pitch motion, so omega V / (g sqrt 2) is 0.61 at 0.7
    // times the run case's speed and rises towards 1 as the speed grows
    // (0.87 at 1.6 times): the frequency falls with speed, the ratio rises
    // and stays below 1.
    let g = inp.parval[ip::GEE];
    let (mut last_w, mut last_ratio) = (f64::INFINITY, 0.0);
    for r in &rows {
        let e = r.eigenvalues[col].unwrap();
        let ratio = e.re.hypot(e.im) * r.value / (g * 2f64.sqrt());
        let w = e.re.hypot(e.im);
        assert!(
            w < last_w,
            "at {}: the phugoid frequency {w} does not fall",
            r.value
        );
        assert!(
            ratio > last_ratio && ratio < 1.0,
            "at {}: omega V / (g sqrt 2) = {ratio}",
            r.value
        );
        (last_w, last_ratio) = (w, ratio);
    }
}

#[test]
fn no_lift_is_refused() {
    let mut inp = inputs_of(&sys_dump("plane").unwrap()[0].state);
    inp.parval[ip::CL] = 0.0;
    assert_eq!(
        level_speed_locus(&inp, &[10.0]).unwrap_err(),
        LocusError::NoLift(0.0)
    );
    inp.parval[ip::CL] = -0.2;
    let e = level_speed_locus(&inp, &[10.0]).unwrap_err();
    assert_eq!(e.to_string(), "level flight needs a positive CL, not -0.2");
    inp.parval[ip::CL] = f64::NAN;
    assert!(matches!(level_speed_locus(&inp, &[10.0]), Err(LocusError::NoLift(c)) if c.is_nan()));
}
