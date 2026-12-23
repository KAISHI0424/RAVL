//! T872: gust responses on every sample system with a `sys.txt` dump: a
//! step gust is `step_response` with the gust columns, and for the eight
//! dynamic states it obeys the relative-wind identity: after a step gust
//! `g` along a body axis the state equals `g` along that axis plus the
//! free response from minus `g` (the aircraft starts at rest in moving
//! air, which is the aircraft moving at `-g` in still air).

use volar_dyn::response::{gust_inputs, gust_response, initial_response, step_response};
use volar_dyn::sysmat::{NSYS, SysInputs, je, sysmat};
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

#[test]
fn gust_columns_and_the_relative_wind_identity() {
    let mut systems = 0;
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let a = sysmat(&inputs_of(&s.state)).unwrap().a;
            let cols = gust_inputs(&a);
            // Columns: minus A's u, v, w columns in the force and moment
            // rows, zero in the kinematic rows.
            for i in 0..NSYS {
                for (k, c) in [je::U, je::V, je::W].into_iter().enumerate() {
                    let want = if [je::TH, je::PH, je::X, je::Y, je::Z, je::PS].contains(&i) {
                        0.0
                    } else {
                        -a[i][c]
                    };
                    assert_eq!(cols[i][k], want, "{name} row {i} column {k}");
                }
            }
            for (k, axis) in [je::U, je::V, je::W].into_iter().enumerate() {
                let mut g = [0.0; 3];
                g[k] = 1.5;
                let times = [0.3, 1.0, 4.0];
                let x = gust_response(&a, g, &times);
                let st = step_response(&a, &cols, &g, &times);
                let mut x0 = [0.0; NSYS];
                x0[axis] = -1.5;
                let free = initial_response(&a, &x0, &times);
                for (j, &t) in times.iter().enumerate() {
                    assert_eq!(x[j], st[j], "{name} t {t}");
                    let peak = (0..8).map(|i| x[j][i].abs()).fold(1.5, f64::max);
                    for i in 0..8 {
                        let want = free[j][i] + if i == axis { 1.5 } else { 0.0 };
                        assert!(
                            (x[j][i] - want).abs() <= 1e-12 * peak,
                            "{name} run {} gust {k} t {t} state {i}: {} vs {want}",
                            s.run,
                            x[j][i]
                        );
                    }
                }
            }
            systems += 1;
        }
    }
    assert_eq!(systems, 39);
}
