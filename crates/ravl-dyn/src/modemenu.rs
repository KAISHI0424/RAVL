//! MODE's menu text: the line MODE prints on entry, the run-case table
//! and command list it prints before each command (label 800), its
//! prompt, and the message for a command it does not know.

use ravl_io::run::tables::{IPTOT, Parameter, UnitNames};

use ravl_io::userio::getint_fields;

use crate::eigen::{EigData, read_eig_file};
use crate::listing::run_list;

/// MODE's command prompt (`ASKC(' .MODE^', ...)`), with the blank line
/// before it.
pub const MODE_PROMPT: &str = "\n .MODE   c>  ";

/// What MODE prints for a command it does not know (a blank line from the
/// prompt's own line end, then the message).
pub const OPTION_NOT_RECOGNIZED: &str = "\n * Option not recognized\n";

/// The line AVL 3.52's MODE prints on entry, a debugging statement left
/// in the source (`write(*,*) 3, parnam(ipixx), '  ', parunch(ipixx)`):
/// the number 3, `PARNAM` of Ixx (10 characters) and the inertia unit
/// (32 characters).
// Ported from AVL 3.52 amode.f: MODE (entry write)
pub fn mode_entry_line(units: &UnitNames) -> String {
    let name = Parameter::Ixx.name();
    let unit: String = format!("{:<32}", units.inertia).chars().take(32).collect();
    format!("           3 {}  {unit}\n", String::from_utf8_lossy(&name))
}

/// MODE's menu (label 800): the run-case table header (format 1050),
/// `RUNLST` of `parval` with `irune` marked (0 = all), and the command
/// list (format 1052) with the movie toggle `lsvmov` as `T` or `F`. The
/// prompt ([`MODE_PROMPT`]) follows it.
// Ported from AVL 3.52 amode.f: MODE (formats 1050, 1052)
pub fn mode_menu(parval: &[[f64; IPTOT]], units: &UnitNames, irune: usize, lsvmov: bool) -> String {
    let mut out = String::from("\n  Run-case parameters for eigenmode analyses ... \n");
    out.push_str(&run_list(parval, units, irune));
    out.push_str(" ==========================================================\n\n");
    out.push_str(" \"#\" select run case for eigenmode analysis (0 = all)\n\n");
    out.push_str("  M odify parameters\n\n");
    out.push_str("  N ew eigenmode calculation\n\n");
    out.push_str("  P lot root locus\n");
    out.push_str("  B lowup window\n");
    out.push_str("  R eset to normal size\n");
    out.push_str(" eX amine selected eigenmode\n\n");
    out.push_str("  A nnotate current plot\n");
    out.push_str("  H ardcopy current plot\n");
    out.push_str("  T ime-integration parameters\n");
    out.push_str("  G enerate hardcopy movie toggle  ");
    out.push(if lsvmov { 'T' } else { 'F' });
    out.push_str("\n\n");
    out.push_str("  S ystem matrix output\n");
    out.push_str("  W rite eigenvalues to file\n");
    out.push_str("  D ata file overlay toggle\n\n");
    out.push_str("  Z oom\n");
    out.push_str("  U nzoom\n");
    out
}

/// What MODE prints when a number selects no run case.
pub const CASE_NOT_DEFINED: &str = "\n * Selected new run case is not defined\n";

/// What a MODE command line does as a run-case selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseSelection {
    /// The command is not a number (or starts with `T` or `F`): MODE goes
    /// on to its commands.
    NotANumber,
    /// `IRUNE` becomes this (0 = all run cases).
    Selected(usize),
    /// The number is below 0 or past the last run case
    /// ([`CASE_NOT_DEFINED`]); `IRUNE` stays.
    Undefined,
}

/// MODE's `IINPUT(1)`: the first integer the last command line left.
///
/// A command made of an empty field (`,`) selects whatever this holds, as
/// AVL's `GETINT` leaves a null value's slot alone. AVL starts with an
/// undefined value there (the recorded build said "not defined"), so RAVL
/// starts with `None`, which selects nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LastInteger(pub Option<i32>);

/// MODE's run-case selection: `GETINT` of the 4-character command
/// (`askc_split`'s first part) with one number. A whole number from 0 to
/// `nrun` selects that run case (0 = all), others are undefined; a
/// command starting with `T` or `F`, or one `GETINT` refuses, is not a
/// selection. An empty field (`,`) selects [`LastInteger`].
// Ported from AVL 3.52 amode.f: MODE (run-case selection)
pub fn select_run_case(command: &str, nrun: usize, last: &mut LastInteger) -> CaseSelection {
    let Ok(fields) = getint_fields(command, 1) else {
        return CaseSelection::NotANumber;
    };
    let Some(field) = fields.first() else {
        return CaseSelection::NotANumber;
    };
    if command.starts_with('T') || command.starts_with('F') {
        return CaseSelection::NotANumber;
    }
    if let Some(v) = field.value {
        // getint_fields gives exact i32 values.
        #[allow(clippy::cast_possible_truncation)]
        let v = v as i32;
        last.0 = Some(v);
    }
    match last.0 {
        #[allow(clippy::cast_sign_loss)]
        Some(v) if v >= 0 && (v as usize) <= nrun => CaseSelection::Selected(v as usize),
        _ => CaseSelection::Undefined,
    }
}

/// `IINPUT(1)` after MODE reads a command's arguments (`GETINT` of
/// `COMARG` into a zeroed array): the first argument when the list read
/// takes it as an integer, even if a later one fails (`q 3 x` leaves 3),
/// else 0 (no argument, an empty field, `2.5`, a word).
///
/// Where AVL stops with a runtime error (`1 ,2`: its field count runs past
/// the line) RAVL reads the first number.
// Ported from AVL 3.52 amode.f: MODE (command arguments, GETINT)
pub fn arguments_first_integer(arg: &str, last: &mut LastInteger) {
    let first = getint_fields(arg, 1)
        .ok()
        .and_then(|f| f.first().and_then(|f| f.value));
    // getint_fields gives exact i32 values.
    #[allow(clippy::cast_possible_truncation)]
    let v = first.map_or(0, |v| v as i32);
    last.0 = Some(v);
}

/// MODE's eigenvalue overlay (`D` command): AVL's `OVERLAY` flag, the file
/// name `FEVDEF` and the data `EIGINP` read (`NEIGENDAT`, `EVALDAT`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Overlay {
    /// `OVERLAY`: the plots show the file's eigenvalues.
    pub on: bool,
    /// `FEVDEF`: the file name last used (blank until the first `D`).
    pub file: String,
    /// The eigenvalues read from it, kept even when the read failed part
    /// way (AVL leaves them in `EVALDAT`), `None` before any read.
    pub data: Option<EigData>,
}

/// The input ran out where MODE's `D` command reads the file name (AVL
/// stops with a Fortran end-of-file error).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameMissing;

/// The default eigenvalue file name from the configuration file name AVL
/// was given (`FILDEF`, as typed, e.g. `plane` or `plane.avl`): up to and
/// with its first `.`, then `eig`, or the whole name and `.eig`.
// Ported from AVL 3.52 amode.f: MODE (D command, default FEVDEF)
pub fn default_eig_name(fildef: &str) -> String {
    match fildef.find('.') {
        Some(k) => format!("{}eig", &fildef[..=k]),
        None => format!("{}.eig", fildef.trim_end_matches(' ')),
    }
}

/// MODE's `D` command: switch the eigenvalue overlay off, or ask for the
/// file name (the last one, or [`default_eig_name`] of `fildef`, is kept
/// on a blank answer), read it with `read` and [`read_eig_file`], and
/// switch it on when that worked. Returns the terminal text.
///
/// `read` opens a file by the name given (relative to where AVL runs); an
/// `Err` is AVL's "File OPEN error". A line that is not readable is "File
/// READ error" and leaves the overlay off. AVL replots a root-locus plot
/// after switching on; RAVL has no plots, so nothing follows. A file of
/// fewer than 3 lines stops AVL with a runtime error; RAVL prints "File
/// READ error" there.
///
/// # Errors
/// [`NameMissing`] when `input` has no line for the file name.
// Ported from AVL 3.52 amode.f: MODE (D command)
pub fn overlay_command<'i>(
    ov: &mut Overlay,
    fildef: &str,
    input: &mut impl Iterator<Item = &'i str>,
    read: impl FnOnce(&str) -> std::io::Result<String>,
) -> Result<String, NameMissing> {
    ov.on = !ov.on;
    if !ov.on {
        return Ok(" Overlay plotting disabled\n".to_string());
    }
    if ov.file.trim_matches(' ').is_empty() {
        ov.file = default_eig_name(fildef);
    }
    let shown = ov.file.trim_end_matches(' ');
    let shown = if shown.is_empty() { " " } else { shown };
    let mut out = format!(" Enter eigenvalue data filename: {shown}\n");
    let answer: String = input.next().ok_or(NameMissing)?.chars().take(256).collect();
    if !answer.trim_matches(' ').is_empty() {
        ov.file = answer;
    }
    // EIGINP clears the old data before it opens the file.
    ov.data = None;
    ov.on = false;
    let Ok(text) = read(ov.file.trim_end_matches(' ')) else {
        out.push_str(" File OPEN error\n");
        return Ok(out);
    };
    match read_eig_file(&text) {
        Ok(data) => {
            let failed = data.read_error;
            ov.data = Some(data);
            if failed {
                out.push_str(" File READ error\n");
            } else {
                ov.on = true;
                out.push_str(" Overlay plotting enabled\n");
            }
        }
        Err(_) => out.push_str(" File READ error\n"),
    }
    Ok(out)
}
