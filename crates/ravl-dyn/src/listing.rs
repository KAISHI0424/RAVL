//! Text the MODE menu prints.

use ravl_io::fortran_fmt::{fortran_g, fortran_i};
use ravl_io::run::tables::{IPTOT, Parameter, UnitNames};

use crate::sysmat::{NSYS, je};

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

/// `text` in an `A12` field: its first 12 bytes, padded with blanks.
fn a12(text: &[u8]) -> String {
    let t = &text[..text.len().min(12)];
    format!("{:<12}", String::from_utf8_lossy(t))
}

/// The state-space matrices as MODE's `S` and `SC` commands print them
/// (`SYSSHO`): a blank line, the state and control names, then one row
/// per state of A and B in `G12.4`. The rows and columns of u, w, p, r, x
/// and z change sign (`USGN`), so AVL's x-aft, z-up states print as
/// forward and downward ones; R is not printed. `controls` are the
/// control names (`DNAME`), `b[i]` the row of B for state `i`.
// Ported from AVL 3.52 amode.f: SYSSHO
pub fn sys_text(a: &[[f64; NSYS]; NSYS], b: &[Vec<f64>], controls: &[&[u8]]) -> String {
    let mut usgn = [1.0f64; NSYS];
    for k in [je::U, je::W, je::P, je::R, je::X, je::Z] {
        usgn[k] = -1.0;
    }
    let mut out = String::from("\n ");
    out.push_str("     u         w         q        the   ");
    out.push_str("     v         p         r        phi   ");
    out.push_str("     x         y         z        psi   ");
    out.push_str(" |");
    if !controls.is_empty() {
        out.push_str("  ");
        for name in controls {
            out.push_str(&a12(name));
        }
    }
    out.push('\n');
    for i in 0..NSYS {
        out.push(' ');
        for j in 0..NSYS {
            out.push_str(&fortran_g(a[i][j] * usgn[i] * usgn[j], 12, 4));
        }
        if !controls.is_empty() {
            out.push_str("   ");
            for v in &b[i][..controls.len()] {
                out.push_str(&fortran_g(v * usgn[i], 12, 4));
            }
        }
        out.push('\n');
    }
    out
}
