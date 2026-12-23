//! T839: the state and totals AVL's SYSMAT reads (`sys.txt`'s STATE,
//! REF, DELCON, PARVAL, FTOT, FTOTU and FTOTD rows, after MODE's EXEC) are
//! VOLAR's: solving at the printed state, with the session's body setup
//! (MODE runs the cases 1, 2, ... in order), gives `VINF`, `CFTOT`,
//! `CMTOT` and their `_U` and `_D` derivatives to 1e-12 of the run case's
//! largest value, on all 39 run cases of the 9 samples in `SYS_CASES`.

mod common;

use common::load_case;
use volar_aero::{OperatingPoint, references, session_body_reference, solve_with_body_setup};
use volar_geom::Vec3;
use volar_io::run::tables::Parameter;
use volar_testdata::{SYS_CASES, sys_dump};

fn v3(v: [f64; 3]) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}

#[test]
fn sysmat_totals_are_volars_at_the_printed_state() {
    let (mut runs, mut exact) = (0, 0);
    for name in SYS_CASES {
        let (case, mesh) = load_case(name);
        let refs = references(&case.avl.header);
        for s in sys_dump(name).unwrap() {
            let st = &s.state;
            let ir = s.run - 1;
            assert_eq!(st.refs[1..], [refs.sref, refs.cref, refs.bref], "{name}");
            let p = OperatingPoint {
                alpha: st.alfa,
                beta: st.beta,
                wrot: v3(st.wrot),
                delcon: st.delcon.clone(),
                mach: st.parval[Parameter::Mach as usize],
                xyz_ref: st.xyzref,
                cdref: st.parval[Parameter::Cd0 as usize],
            };
            let body_ref = session_body_reference(&case.run, &case.avl.header, ir).unwrap();
            let sol =
                solve_with_body_setup(&case.avl, &mesh, &p, &vec![0.0; mesh.n_designs], body_ref)
                    .unwrap_or_else(|e| panic!("{name} {}: {e}", s.run));
            let t = &sol.totals;
            let row = |cf: Vec3, cm: Vec3| [cf.x, cf.y, cf.z, cm.x, cm.y, cm.z];
            let mut got = vec![row(t.loads.cf, t.loads.cm)];
            got.extend(t.derivs.u.iter().map(|d| row(d.cf, d.cm)));
            got.extend(t.derivs.d.iter().map(|d| row(d.cf, d.cm)));
            let mut want = vec![st.ftot];
            want.extend(st.ftot_u);
            want.extend(st.ftot_d.iter().copied());
            assert_eq!(got.len(), want.len(), "{name} {}", s.run);
            let peak = want.iter().flatten().fold(0.0f64, |m, x| m.max(x.abs()));
            for (k, (g, w)) in got.iter().zip(&want).enumerate() {
                for (x, y) in g.iter().zip(w) {
                    assert!(
                        (x - y).abs() <= 1e-12 * peak,
                        "{name} run {} row {k}: {x:e} vs AVL {y:e}",
                        s.run
                    );
                }
            }
            let vinf = sol.flow.vinf;
            for (x, y) in [vinf.x, vinf.y, vinf.z].iter().zip(st.vinf) {
                assert!((x - y).abs() <= 1e-15, "{name} {}: VINF", s.run);
            }
            if got == want {
                exact += 1;
            }
            runs += 1;
        }
    }
    assert_eq!(runs, 39);
    eprintln!("{exact} of {runs} run cases bit for bit");
}
