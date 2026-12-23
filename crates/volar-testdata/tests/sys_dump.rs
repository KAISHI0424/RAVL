//! T374: the system-matrix dumps of `tools/sysdump/run.sh` load, with the
//! run cases, states and controls of their samples, AVL's numbers to 17
//! digits, and APPMAT's matrices differ from SYSMAT's only where the
//! apparent mass enters.

use volar_testdata::{SYS_CASES, sys_dump};

#[test]
fn every_dump_loads_with_its_samples_sizes() {
    let mut sizes = Vec::new();
    for case in SYS_CASES {
        let d = sys_dump(case).unwrap_or_else(|e| panic!("{e}"));
        for (k, s) in d.iter().enumerate() {
            assert_eq!(s.run, k + 1);
            assert_eq!(s.nsys, 12, "{case}");
            for m in [&s.sysmat, &s.appmat] {
                assert_eq!(m.a.len(), 12);
                assert_eq!(m.b.len(), 12);
                assert_eq!(m.r.len(), 12);
                assert!(
                    m.a.iter()
                        .flatten()
                        .chain(m.b.iter().flatten())
                        .all(|x| x.is_finite())
                );
            }
        }
        sizes.push((case, d.len(), d[0].ncontrol));
    }
    assert_eq!(
        sizes,
        [
            ("plane", 1, 3),
            ("b737", 1, 5),
            ("supra", 5, 4),
            ("bd", 7, 2),
            ("bd2", 7, 2),
            ("bdc", 7, 2),
            ("supergee", 1, 4),
            ("supra0", 5, 4),
            ("suprad", 5, 4)
        ]
    );
}

/// One value of plane's run case 1 as AVL printed it, to the last digit
/// (row u of A: d(u-dot)/d(u)).
#[test]
fn plane_values_are_read_to_the_last_digit() {
    let d = sys_dump("plane").unwrap();
    assert_eq!(d[0].sysmat.a[0][0], -2.9766174247936483E-002);
    assert_eq!(d[0].sysmat.a[0][3], 32.18);
}

/// APPMAT adds the apparent mass: its A differs from SYSMAT's on every
/// sample, by less than the matrices' largest entry.
#[test]
fn appmat_changes_the_matrices() {
    for case in SYS_CASES {
        for s in sys_dump(case).unwrap() {
            let peak = s
                .sysmat
                .a
                .iter()
                .flatten()
                .fold(0.0f64, |p, x| p.max(x.abs()));
            let diff = s
                .sysmat
                .a
                .iter()
                .flatten()
                .zip(s.appmat.a.iter().flatten())
                .fold(0.0f64, |p, (x, y)| p.max((x - y).abs()));
            assert!(diff > 0.0 && diff < peak, "{case} {}: {diff} {peak}", s.run);
        }
    }
}
