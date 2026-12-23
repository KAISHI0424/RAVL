//! T851: MODE's run-case table (`RUNLST`) against every table in the
//! reference session logs of the 9 samples with a mass file. The session
//! runs OPER's `X` for every case, enters MODE (table 1), selects all
//! cases with `0` (table 2), runs `N` (table 3) and `W` (table 4); no case
//! was ever chosen in MODE, so every row is marked (`IRUNE = 0`). EXEC
//! writes alpha, beta, the rates and CL of each case into `PARVAL`, so
//! the tables show VOLAR's own trims: those of the `X` pass for tables 1
//! and 2, those of MODE's `EXEC` for tables 3 and 4.

mod common;

use common::load_case;
use volar_aero::{AxisOptions, Session, TRIM_ITERATIONS, Trimmed, case_constraints, references};
use volar_dyn::listing::run_list;
use volar_io::case::RunFile;
use volar_io::run::tables::{IPTOT, Parameter, UnitNames};
use volar_testdata::{SYS_CASES, outputs_dir};

/// Each table of `log`: from the blank line before its name line to the
/// line before the `=====` rule.
fn tables(log: &str) -> Vec<String> {
    let lines: Vec<&str> = log.split_inclusive('\n').collect();
    let mut out = Vec::new();
    for (k, l) in lines.iter().enumerate() {
        if l.starts_with("   run   alpha") {
            let end = (k..lines.len())
                .find(|&j| lines[j].starts_with(" ====="))
                .unwrap();
            out.push(lines[k - 1..end].concat());
        }
    }
    out
}

/// Below this size a printed number is round-off of a zero (the trim
/// tests' rule, `trim_loop.rs`): AVL's and VOLAR's need not agree.
const NOISE: f64 = 1e-9;

/// The fields (over all tables) where both sides print round-off.
const NOISE_FIELDS: usize = 58;

/// `g` equals AVL's line `w` byte for byte, except G10.3 fields where both
/// numbers are below [`NOISE`]; returns the number of such fields.
fn same_but_noise(g: &str, w: &str, what: &str) -> usize {
    if g == w {
        return 0;
    }
    assert_eq!(g.len(), w.len(), "{what}:\n{g}\n{w}");
    assert_eq!(g[..7], w[..7], "{what}:\n{g}\n{w}");
    let mut n = 0;
    for k in (7..g.len()).step_by(10) {
        let (a, b) = (&g[k..k + 10], &w[k..k + 10]);
        if a != b {
            let x: f64 = a.trim().parse().unwrap();
            let y: f64 = b.trim().parse().unwrap();
            assert!(x.abs() < NOISE && y.abs() < NOISE, "{what}:\n{g}\n{w}");
            n += 1;
        }
    }
    n
}

#[test]
fn every_reference_table_byte_for_byte() {
    let dtr = 4.0 * 1.0f64.atan() / 180.0;
    let (mut count, mut noise) = (0, 0);
    for name in SYS_CASES {
        let (case, mesh) = load_case(name);
        let RunFile::Read { tables: t, .. } = &case.run else {
            panic!("{name} has a .run file");
        };
        let units = case
            .mass
            .as_ref()
            .map_or_else(UnitNames::default, UnitNames::from_mass);
        let refs = references(&case.avl.header);
        let mut parval: Vec<[f64; IPTOT]> = t.parval[..t.nrun].to_vec();
        let deldes = vec![0.0; mesh.n_designs];
        let mut session = Session::new();
        let mut pass = |niter: usize, parval: &mut Vec<[f64; IPTOT]>| {
            for (ir, row) in parval.iter_mut().enumerate() {
                let run =
                    case_constraints(&case.run, &case.avl.header, mesh.n_controls, ir).unwrap();
                let tr: Trimmed = session
                    .exec(
                        &case.avl,
                        &mesh,
                        &run,
                        &deldes,
                        niter,
                        AxisOptions::default(),
                    )
                    .unwrap_or_else(|e| panic!("{name} case {}: {e}", ir + 1));
                // EXEC's PARVAL update (aoper.f, label 191).
                let w = tr.solution.flow.wrot;
                row[Parameter::Alpha as usize] = tr.point.alpha / dtr;
                row[Parameter::Beta as usize] = tr.point.beta / dtr;
                row[Parameter::RollRate as usize] = w.x * 0.5 * refs.bref;
                row[Parameter::PitchRate as usize] = w.y * 0.5 * refs.cref;
                row[Parameter::YawRate as usize] = w.z * 0.5 * refs.bref;
                row[Parameter::Cl as usize] = tr.solution.totals.loads.cl;
            }
        };
        let log = std::fs::read_to_string(outputs_dir().join(name).join("avl.log"))
            .unwrap()
            .replace("\r\n", "\n");
        let found = tables(&log);
        assert_eq!(found.len(), 4, "{name}");
        pass(TRIM_ITERATIONS, &mut parval);
        let after_x = run_list(&parval, &units, 0);
        pass(10, &mut parval);
        let after_n = run_list(&parval, &units, 0);
        for (k, (table, got)) in found
            .iter()
            .zip([&after_x, &after_x, &after_n, &after_n])
            .enumerate()
        {
            assert_eq!(got.lines().count(), table.lines().count(), "{name}");
            for (g, w) in got.lines().zip(table.lines()) {
                noise += same_but_noise(g, w, &format!("{name} table {}", k + 1));
            }
            count += 1;
        }
    }
    assert_eq!(count, 36);
    // Round-off zeros (beta of the body samples, about 1e-14 deg) that AVL
    // and VOLAR print with different digits: pinned with glibc's libm.
    if volar_testdata::GLIBC_MATH {
        assert_eq!(noise, NOISE_FIELDS);
    }
}

#[test]
fn the_selected_case_alone_is_marked() {
    let row = [0.0; IPTOT];
    let text = run_list(&[row, row, row], &UnitNames::default(), 2);
    let marks: Vec<char> = text
        .lines()
        .skip(3)
        .map(|l| l.chars().nth(1).unwrap())
        .collect();
    assert_eq!(marks, [' ', '>', ' ']);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "  ");
    assert_eq!(lines.len(), 6);
}
