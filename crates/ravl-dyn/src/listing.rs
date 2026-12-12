//! Text the MODE menu prints.

use ravl_io::fortran_fmt::{fortran_f, fortran_g, fortran_i};
use ravl_io::run::tables::{IPTOT, Parameter, UnitNames};

use crate::eigen::Mode;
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

/// The eigenmodes of run case `ir` (from 1) as MODE prints them after `N`
/// (`EIGLST`): a blank line, `Run case`, the 40-byte run-case title, then
/// per mode a blank line, its eigenvalue (`G14.6`) and four lines of its
/// eigenvector (u v x, w p y, q r z, the phi psi; the first two columns
/// `F11.4`, the third `G12.4`). The vectors print as `modes` hold them, so
/// their scale is the caller's (AVL prints EISPACK's unscaled vectors).
// Ported from AVL 3.52 amode.f: EIGLST
pub fn mode_list(ir: usize, title: &[u8], modes: &[Mode]) -> String {
    let title = &title[..title.len().min(40)];
    let mut out = format!(
        "\n Run case{}:  {:<40}\n",
        fortran_i(ir as i64, 3),
        String::from_utf8_lossy(title)
    );
    let rows = [
        [("u  ", je::U), ("v  ", je::V), ("x  ", je::X)],
        [("w  ", je::W), ("p  ", je::P), ("y  ", je::Y)],
        [("q  ", je::Q), ("r  ", je::R), ("z  ", je::Z)],
        [("the", je::TH), ("phi", je::PH), ("psi", je::PS)],
    ];
    for (k, m) in modes.iter().enumerate() {
        out.push_str(&format!(
            "\n  mode{}:{}{}\n",
            fortran_i(k as i64 + 1, 2),
            fortran_g(m.value.re, 14, 6),
            fortran_g(m.value.im, 14, 6)
        ));
        for row in &rows {
            out.push(' ');
            for (c, (label, j)) in row.iter().enumerate() {
                let v = m.vector[*j];
                out.push_str(label);
                out.push(':');
                if c < 2 {
                    out.push_str(&fortran_f(v.re, 11, 4));
                    out.push_str(&fortran_f(v.im, 11, 4));
                    out.push_str("      ");
                } else {
                    out.push_str(&fortran_g(v.re, 12, 4));
                    out.push_str(&fortran_g(v.im, 12, 4));
                }
            }
            out.push('\n');
        }
    }
    out
}

/// A run case's modes as a table for people: one line per mode with its
/// name, eigenvalue, natural frequency, damping ratio, period and time to
/// half or double amplitude (`-` where a mode has none). Not in AVL; the
/// table `ravl modes` and the GUI show. `infos` are the modes' names and
/// time scales (as [`crate::names::mode_infos`] gives them), in the order
/// of `modes`.
///
/// # Panics
/// When `modes` and `infos` differ in length.
#[must_use]
pub fn mode_summary(
    ir: usize,
    title: &str,
    modes: &[Mode],
    infos: &[crate::names::ModeInfo],
) -> String {
    assert_eq!(modes.len(), infos.len(), "one info per mode");
    let mut out = format!(" Run case {ir}: {title}\n");
    out.push_str(&format!(
        "   {:<13}{:>12}{:>12}{:>12}{:>10}{:>12}{:>12}{:>12}\n",
        "mode", "real", "imag", "freq rad/s", "damping", "period s", "t half s", "t double s"
    ));
    let opt = |v: Option<f64>| v.map_or_else(|| format!("{:>12}", "-"), |x| format!("{x:>12.4e}"));
    for (m, i) in modes.iter().zip(infos) {
        out.push_str(&format!(
            "   {:<13}{:>12.4e}{:>12.4e}{:>12.4e}{:>10.4}{}{}{}\n",
            i.name.label(),
            m.value.re,
            m.value.im,
            i.natural_frequency,
            i.damping_ratio,
            opt(i.period),
            opt(i.time_to_half),
            opt(i.time_to_double)
        ));
    }
    out
}
