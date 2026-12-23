//! T095: the steady pitch rate (looping) flight setup (AVL's `C2`,
//! `TRMSET`).
//!
//! - Against the C2 TRMSET probe (`tools/probes/src/trmset_c2.f`): on all
//!   60 states (turn radius zero, positive and negative; load factor zero
//!   or set; CL and velocity zero or set; zero and negative mass; zero
//!   density and gravity; two length units; CL from a CL constraint) the
//!   run case after the setup (`ICON`, `CONVAL`, `PARVAL`) equals AVL's,
//!   and the messages equal AVL's text for text.
//! - Against AVL sessions (`tests/data/looping-flight/run.sh`): for plane
//!   and b737, `C2` on their run case, and `C2` followed by the menu's
//!   `R 500` and `L 2`, then `S`: VOLAR's saved run file equals AVL's byte
//!   for byte, and AVL's log prints the same messages.
//!
//! Parameters are compared bit for bit with glibc's libm (sqrt only, but
//! the saved files go through printf) and to 1e-12 of the array's peak
//! elsewhere (`exact_match_tol`).

use volar_io::case::{RunFile, load};
use volar_io::run::flight::{
    FlightReferences, LOOPING_FLIGHT_UNCONVERGED, looping_flight, looping_flight_recompute,
};
use volar_io::run::mass::MassValues;
use volar_io::run::tables::{IPTOT, Parameter, UnitNames};
use volar_io::run::write::write_run;
use volar_testdata::{exact_match_tol, looping_setup_states, workspace_root};

fn same(what: &str, got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{what}");
    match exact_match_tol() {
        None => {
            let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(got), bits(want), "{what}: {got:?} vs {want:?}");
        }
        Some(tol) => {
            let peak = want.iter().fold(0.0f64, |m, x| m.max(x.abs()));
            for (k, (a, b)) in got.iter().zip(want).enumerate() {
                assert!(
                    (a - b).abs() <= tol * peak,
                    "{what} {}: {a:e} vs {b:e}",
                    k + 1
                );
            }
        }
    }
}

#[test]
fn every_probe_state_is_set_up_as_avl_does() {
    let states = looping_setup_states().unwrap();
    assert_eq!(states.len(), 60);
    let mut counts = [0usize; 5];
    let kinds = [
        "     .. setting new turn radius for run case  1",
        "     .. setting new CL for run case  1",
        "     .. setting new load factor for run case  1",
        "     .. setting new velocity for run case  1",
        "        Setting trim CL from current CL constraint",
    ];
    for s in &states {
        let what = format!("state {}", s.k);
        let mut icon = s.icon_before.clone();
        let mut conval = s.conval_before.clone();
        let mut p = [0.0; IPTOT];
        for &(ip, v) in &s.before {
            p[ip - 1] = v;
        }
        let mut m = MassValues::from_file(None);
        m.length_unit = s.refs[0];
        [m.density, m.gravity, m.mass] = s.defaults;
        let refs = FlightReferences {
            sref: s.refs[1],
            cref: s.refs[2],
            bref: s.refs[3],
        };
        let messages = looping_flight(&mut icon, &mut conval, &mut p, 1, refs, &m);
        assert_eq!(messages, s.messages, "{what}");
        assert_eq!(icon, s.icon, "{what}: ICON");
        same(&format!("{what}: CONVAL"), &conval, &s.conval);
        same(&format!("{what}: PARVAL"), &p, &s.parval);
        assert_eq!(i64::from(LOOPING_FLIGHT_UNCONVERGED), s.itrim, "{what}");
        for (c, kind) in counts.iter_mut().zip(kinds) {
            *c += messages.iter().filter(|l| *l == kind).count();
        }
    }
    // Every branch of the C2 loop is taken several times.
    assert_eq!(counts, [15, 4, 9, 16, 10]);
}

/// AVL's `C2` menu commands as `TRMSET` runs them: the new value, the
/// parameters it clears, then the recompute (label 5).
#[allow(clippy::too_many_arguments)]
fn menu(
    t: &mut volar_io::run::read::RunTables,
    ir: usize,
    refs: FlightReferences,
    unitl: f64,
    set: Parameter,
    value: f64,
    clear: &[Parameter],
    out: &mut Vec<String>,
) {
    let k = ir - 1;
    t.parval[k][set as usize] = value;
    for c in clear {
        t.parval[k][*c as usize] = 0.0;
    }
    looping_flight_recompute(
        &mut t.icon[k],
        &mut t.conval[k],
        &mut t.parval[k],
        ir,
        refs,
        unitl,
        out,
    );
}

#[test]
fn saved_run_files_equal_avls() {
    let dir = workspace_root().join("tests/data/looping-flight");
    let runs = workspace_root().join("reference/avl-3.52/runs");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|n| n.strip_suffix(".run").map(str::to_string))
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["b737__1", "b737__1-loop", "plane__1", "plane__1-loop"]
    );
    for full in &names {
        let (name, rest) = full.split_once("__").unwrap();
        let (ir, looping_menu) = match rest.strip_suffix("-loop") {
            Some(i) => (i.parse::<usize>().unwrap(), true),
            None => (rest.parse::<usize>().unwrap(), false),
        };
        let case = load(&runs.join(format!("{name}.avl"))).unwrap();
        let RunFile::Read { mut tables, report } = case.run else {
            panic!("{full}: {:?}", case.run)
        };
        let m = MassValues::from_file(case.mass.as_ref());
        let h = &case.avl.header;
        let refs = FlightReferences {
            sref: h.sref_used(),
            cref: h.cref_used(),
            bref: h.bref_used(),
        };
        let mut messages = tables.looping_flight_setup(ir, refs, &m);
        if looping_menu {
            let u = m.length_unit;
            menu(
                &mut tables,
                ir,
                refs,
                u,
                Parameter::TurnRadius,
                500.0,
                &[Parameter::Cl, Parameter::LoadFactor],
                &mut messages,
            );
            menu(
                &mut tables,
                ir,
                refs,
                u,
                Parameter::LoadFactor,
                2.0,
                &[Parameter::Velocity],
                &mut messages,
            );
        }
        let units = case
            .mass
            .as_ref()
            .map_or_else(UnitNames::default, UnitNames::from_mass);
        let got = write_run(
            &tables,
            &case.avl.control_name_bytes(),
            &units,
            report.latin1,
        );
        let want: Vec<u8> = std::fs::read(dir.join(format!("{full}.run")))
            .unwrap()
            .into_iter()
            .filter(|&b| b != b'\r')
            .collect();
        if exact_match_tol().is_none() {
            assert!(
                got == want,
                "{full}:\n{}\nAVL:\n{}",
                String::from_utf8_lossy(&got),
                String::from_utf8_lossy(&want)
            );
        }
        // AVL's log shows each message as often as VOLAR gives it.
        let log = std::fs::read_to_string(dir.join(format!("{full}.log"))).unwrap();
        for msg in messages.iter().filter(|l| !l.is_empty()) {
            let ours = messages.iter().filter(|l| *l == msg).count();
            assert_eq!(log.matches(msg.as_str()).count(), ours, "{full}: '{msg}'");
        }
        assert!(messages.iter().any(|l| l.contains("turn radius")), "{full}");
    }
}
