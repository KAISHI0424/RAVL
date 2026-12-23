//! T971: OPER's `O` menu `S` reaches `X` (`tests/data/operspan`, see its
//! README): supra with the spanwise axis moved to half chord, `X` and
//! `FS`. AVL's text apart from round-off numbers.

mod common;

use volar_aero::oper::{OperContext, oper_session};
use volar_aero::operx::OperSolver;
use volar_aero::options::OperOptions;
use volar_io::case::RunFile;
use volar_io::run::mass::MassValues;
use volar_io::run::tables::UnitNames;
use volar_testdata::workspace_root;

fn data(name: &str) -> Vec<u8> {
    std::fs::read(workspace_root().join("tests/data/operspan").join(name)).unwrap()
}

/// supra's fin strips (FS rows with zero loads).
const NOISE_STRIPS: usize = 12;

/// Masks the C.P. (last 9 columns) of FS strip rows whose `cl_norm` and
/// `cl` print as zero; returns the text and how many rows it masked.
fn mask_noise_cp(text: &[u8]) -> (Vec<u8>, usize) {
    let text = String::from_utf8_lossy(text);
    let mut n = 0;
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches('\n');
        let f: Vec<&str> = body.split_whitespace().collect();
        let strip = body.len() == 6 + 13 * 9 + 9 && f.len() == 15 && f[0].parse::<usize>().is_ok();
        let zero = |x: &str| x.parse::<f64>().is_ok_and(|v| v == 0.0);
        if strip && zero(f[8]) && zero(f[9]) {
            out += &body[..body.len() - 9];
            out += "  (noise)";
            out += &line[body.len()..];
            n += 1;
        } else {
            out += line;
        }
    }
    (out.into_bytes(), n)
}

#[test]
fn supra_span_axis() {
    let keys = String::from_utf8(data("supra-s.keys")).unwrap();
    let (case, mesh) = common::load_case("supra");
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("supra has a .run file");
    };
    let units = case
        .mass
        .as_ref()
        .map_or_else(UnitNames::default, UnitNames::from_mass);
    let mass = MassValues::from_file(case.mass.as_ref());
    let mut options = OperOptions::new(&case.avl);
    let (mut irun, mut irune) = (1, 0);
    let before = mesh.clone();
    let mut solver = OperSolver::new(case.clone(), mesh);
    let mut lines = keys.lines();
    assert_eq!(lines.next(), Some("oper"));
    let (text, end) = {
        let mut cx = OperContext {
            file: &case.avl,
            tables: &mut tables,
            irun: &mut irun,
            irune: &mut irune,
            units: &units,
            latin1: false,
            files: None,
            mass: Some(&mass),
            options: Some(&mut options),
            references: None,
            solver: Some(&mut solver),
        };
        oper_session(&mut cx, lines.by_ref())
    };
    assert_eq!(end, Ok(()));
    assert_eq!(lines.collect::<Vec<_>>(), ["quit"]);
    // Strip lines whose loads print as zero (the fin at zero sideslip):
    // their C.P. is round-off over round-off, so it is masked on both
    // sides (the rest of the line must agree).
    let (log, masked_avl) = mask_noise_cp(&data("supra-s.log"));
    let (ours, masked) = mask_noise_cp(&text);
    assert_eq!(masked, masked_avl);
    assert_eq!(masked, NOISE_STRIPS);
    let noise = common::compare_replay(&log, &ours);
    eprintln!("{noise} round-off numbers differ");
    assert_eq!(solver.span_axis, 0.5);
    assert_ne!(solver.mesh, before);
    assert_eq!(solver.mesh.vortices.len(), before.vortices.len());
    let text = String::from_utf8(text).unwrap();
    assert_eq!(
        text.matches("  Building normalwash AIC matrix...\n")
            .count(),
        1
    );
}
