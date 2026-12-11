//! Text the MODE menu prints.

use ravl_io::fortran_fmt::{fortran_g, fortran_i};
use ravl_io::run::tables::{IPTOT, Parameter, UnitNames};

/// The parameters of MODE's run-case table, in its column order.
const COLUMNS: [Parameter; 15] = [
    Parameter::Alpha,
    Parameter::Beta,
    Parameter::Cl,
    Parameter::Cd0,
    Parameter::Bank,
    Parameter::Velocity,
    Parameter::Density,
    Parameter::TurnRadius,
    Parameter::LoadFactor,
    Parameter::XCg,
    Parameter::ZCg,
    Parameter::Mass,
    Parameter::Ixx,
    Parameter::Iyy,
    Parameter::Izz,
];

/// `text` in an `A9` field: its first 9 bytes, padded with blanks.
fn a9(text: &[u8]) -> String {
    let t = &text[..text.len().min(9)];
    format!("{:<9}", String::from_utf8_lossy(t))
}

/// MODE's run-case table (`RUNLST`): a blank line, the parameter names,
/// their units, then one row per run case of `parval` (`PARVAL(IP, IR)`
/// in [`Parameter::ALL`] order), marked `>` when it is run case
/// `selected` (from 1) or when `selected` is 0 (all cases).
// Ported from AVL 3.52 amode.f: RUNLST
pub fn run_list(parval: &[[f64; IPTOT]], units: &UnitNames, selected: usize) -> String {
    let mut out = String::from("  \n");
    let mut header = |first: &str, cell: &dyn Fn(Parameter) -> String| {
        out.push(' ');
        out.push_str(first);
        for p in COLUMNS {
            out.push(' ');
            out.push_str(&cell(p));
        }
        out.push('\n');
    };
    header("  run  ", &|p| a9(&p.name()));
    header("       ", &|p| a9(p.unit(units).as_bytes()));
    for (k, row) in parval.iter().enumerate() {
        let ir = k + 1;
        out.push(' ');
        out.push(if selected == ir || selected == 0 {
            '>'
        } else {
            ' '
        });
        out.push_str(&fortran_i(ir as i64, 3));
        out.push_str("  ");
        for p in COLUMNS {
            out.push_str(&fortran_g(row[p as usize], 10, 3));
        }
        out.push('\n');
    }
    out
}
