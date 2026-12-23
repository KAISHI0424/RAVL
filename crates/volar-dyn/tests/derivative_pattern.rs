//! T1221: `derivative_pattern` (SYSMAT's change per unit of one force or
//! moment derivative, built directly) against the difference of two
//! SYSMAT systems at the derivative plus and minus one half, on the 39
//! reference run cases and all 36 derivatives, to 1e-12 of the pattern's
//! largest entry; refusals as SYSMAT's; and the speed gain over the
//! SYSMAT differences.

use volar_dyn::eigen::{Derivative, eigenmodes, left_modes, sensitivity_table};
use volar_dyn::sysmat::{Missing, NSYS, SysInputs, derivative_pattern, ip, sysmat};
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

/// The two-SYSMAT difference (what `matrix_change` returns).
fn by_difference(inp: &SysInputs, d: Derivative) -> [[f64; NSYS]; NSYS] {
    let moved = |x: f64| {
        let mut p = inp.clone();
        let table = if d.moment {
            &mut p.cmtot_u
        } else {
            &mut p.cftot_u
        };
        table[d.component][d.axis] += x;
        sysmat(&p).unwrap().a
    };
    let (a1, a0) = (moved(0.5), moved(-0.5));
    std::array::from_fn(|i| std::array::from_fn(|j| a1[i][j] - a0[i][j]))
}

#[test]
fn patterns_equal_sysmat_differences() {
    let mut count = 0;
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            for d in Derivative::all() {
                let direct = derivative_pattern(&inp, d.moment, d.axis, d.component).unwrap();
                let old = by_difference(&inp, d);
                let big = direct.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
                assert!(big > 0.0, "{name} {}", d.name());
                for i in 0..NSYS {
                    for j in 0..NSYS {
                        assert!(
                            (direct[i][j] - old[i][j]).abs() <= 1e-12 * big,
                            "{name} {} A[{i}][{j}]: {} vs {}",
                            d.name(),
                            direct[i][j],
                            old[i][j]
                        );
                    }
                }
                assert_eq!(d.matrix_change(&inp).unwrap(), old);
                count += 1;
            }
        }
    }
    assert_eq!(count, 39 * 36);
}

#[test]
fn refusals_are_sysmats() {
    let s = &sys_dump("plane").unwrap()[0];
    let mut inp = inputs_of(&s.state);
    inp.parval[ip::VEE] = 0.0;
    inp.parval[ip::MASS] = -1.0;
    assert_eq!(
        derivative_pattern(&inp, true, 1, 4),
        Err(vec![Missing::Velocity, Missing::Mass])
    );
    assert_eq!(
        sysmat(&inp).unwrap_err(),
        vec![Missing::Velocity, Missing::Mass]
    );
}

#[test]
fn patterns_are_faster_than_sysmat_differences() {
    let s = &sys_dump("b737").unwrap()[0];
    let inp = inputs_of(&s.state);
    let a = sysmat(&inp).unwrap().a;
    let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
    let left = left_modes(&a, &modes).unwrap();
    let best = |f: &dyn Fn()| {
        (0..5)
            .map(|_| {
                let t = std::time::Instant::now();
                for _ in 0..20 {
                    f();
                }
                t.elapsed().as_secs_f64()
            })
            .fold(f64::INFINITY, f64::min)
    };
    let new = best(&|| {
        for d in Derivative::all() {
            std::hint::black_box(derivative_pattern(&inp, d.moment, d.axis, d.component).unwrap());
        }
    });
    let table = best(&|| {
        std::hint::black_box(sensitivity_table(&inp, &modes, &left).unwrap());
    });
    let old = best(&|| {
        for d in Derivative::all() {
            std::hint::black_box(by_difference(&inp, d));
        }
    });
    eprintln!("36 patterns {new:e} s, 72 SYSMATs {old:e} s, whole table {table:e} s");
    // Measured about 14x (release); 5x leaves room for debug builds and
    // busy CI machines.
    assert!(new * 5.0 < old, "{new} vs {old}");
}
