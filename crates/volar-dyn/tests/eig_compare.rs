//! T862: computed eigenvalues paired with eigenvalue data (MODE's `D`
//! overlay data, read by `read_eig_file`). Each of plane, b737 and supra,
//! computed from SYSMAT fed `sys.txt`'s inputs, pairs every value with its
//! own eig.txt at distances under 1e-7 of the value; other samples' data
//! pair by nearest value and the leftovers are reported.

use volar_dyn::eigen::{Eigenvalue, eigenvalues, pair_with_data, read_eig_file};
use volar_dyn::sysmat::{SysInputs, ip, sysmat};
use volar_testdata::{SysState, outputs_dir, sys_dump};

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

/// The computed eigenvalues of run case 1 of `name`.
fn computed(name: &str) -> Vec<Eigenvalue> {
    let s = &sys_dump(name).unwrap()[0];
    let inp = inputs_of(&s.state);
    let a = sysmat(&inp).unwrap().a;
    eigenvalues(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap()
}

/// Run case 1's eigenvalues in `name`'s eig.txt, as EIGINP reads them.
fn data(name: &str) -> Vec<Eigenvalue> {
    let text = std::fs::read_to_string(outputs_dir().join(name).join("eig.txt")).unwrap();
    read_eig_file(&text.replace("\r\n", "\n")).unwrap().runs[0].clone()
}

#[test]
fn own_data_pairs_every_value_closely() {
    for name in ["plane", "b737", "supra"] {
        let (c, d) = (computed(name), data(name));
        let p = pair_with_data(&c, &d);
        assert_eq!(p.pairs.len(), 8, "{name}");
        assert!(p.unpaired_computed.is_empty() && p.unpaired_data.is_empty());
        for &(i, j, dist) in &p.pairs {
            assert!(
                dist <= 1e-7 * d[j].re.hypot(d[j].im),
                "{name}: {:?} vs {:?}",
                c[i],
                d[j]
            );
        }
        // Closest first.
        assert!(p.pairs.windows(2).all(|w| w[0].2 <= w[1].2));
        // Each index once.
        let mut is: Vec<usize> = p.pairs.iter().map(|x| x.0).collect();
        let mut js: Vec<usize> = p.pairs.iter().map(|x| x.1).collect();
        is.sort_unstable();
        js.sort_unstable();
        assert_eq!(is, (0..8).collect::<Vec<_>>());
        assert_eq!(js, (0..8).collect::<Vec<_>>());
    }
}

#[test]
fn other_data_pairs_by_nearest_value_and_reports_leftovers() {
    let c = computed("plane");
    // supra's first 5 values: 3 computed values are left over.
    let d: Vec<Eigenvalue> = data("supra")[..5].to_vec();
    let p = pair_with_data(&c, &d);
    assert_eq!((p.pairs.len(), p.unpaired_computed.len()), (5, 3));
    assert!(p.unpaired_data.is_empty());
    // The first pair is the globally closest one.
    let best = c
        .iter()
        .flat_map(|x| d.iter().map(move |y| (x.re - y.re).hypot(x.im - y.im)))
        .fold(f64::INFINITY, f64::min);
    assert_eq!(p.pairs[0].2, best);
    // No data: every computed value is left over; no computed values:
    // every data value is.
    let none = pair_with_data(&c, &[]);
    assert_eq!(none.unpaired_computed, (0..8).collect::<Vec<_>>());
    let none = pair_with_data(&[], &d);
    assert_eq!(none.unpaired_data, (0..5).collect::<Vec<_>>());
}
