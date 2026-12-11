//! MODE's menu text: the line MODE prints on entry, the run-case table
//! and command list it prints before each command (label 800), its
//! prompt, and the message for a command it does not know.

use ravl_io::run::tables::{IPTOT, Parameter, UnitNames};

use ravl_io::userio::getint_fields;

use crate::eigen::{EigData, read_eig_file};
use crate::listing::run_list;
use crate::modetime::{TimeMenu, time_menu};
use crate::parmod::{ParmodState, ParmodStop, parmod};
use ravl_io::run::read::RunTables;
use ravl_io::userio::askc_split;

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

/// MODE's state that outlives one command: `IRUNE` (0 = all run cases),
/// the stale `IINPUT(1)`, the `T` menu, the overlay and the movie toggle
/// `LSVMOV`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModeSession {
    /// `IRUNE`: the run case the commands work on, 0 for all.
    pub irune: usize,
    /// `IINPUT(1)` as the last command line left it.
    pub last: LastInteger,
    /// The `T` menu's settings and stale number.
    pub time: TimeMenu,
    /// The `D` command's overlay (`OVERLAY` is switched off on entry).
    pub overlay: Overlay,
    /// `LSVMOV`: the `G` command's movie toggle.
    pub lsvmov: bool,
}

/// Why [`mode_session`] stopped before the blank line that leaves MODE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModeStop {
    /// The input ended while MODE waited for a line.
    InputEnded,
    /// The `M` command's `PARMOD` stopped.
    Parmod(ParmodStop),
    /// A command RAVL does not replay here (eigenmodes, system matrices,
    /// files, plots: `N`, `C`, `S`, `SC`, `W`, `P`, `B`, `R`, `X`, `A`,
    /// `H`, `U`), as `askc_split` gave it.
    Unsupported(String),
}

/// What [`mode_session`] works on besides its own state.
#[derive(Debug)]
pub struct ModeContext<'a> {
    /// The run-case tables `M` changes.
    pub tables: &'a mut RunTables,
    /// `IRUN`, OPER's current case (from 1): `M`'s `-` may move it, and
    /// MODE puts it back on the way out.
    pub irun: &'a mut usize,
    /// The unit names of the listings.
    pub units: &'a UnitNames,
    /// `FILDEF`, the configuration name AVL was given (for `D`'s default).
    pub fildef: &'a str,
}

const UNSUPPORTED: [&str; 12] = [
    "N   ", "C   ", "S   ", "SC  ", "W   ", "P   ", "B   ", "R   ", "X   ", "A   ", "H   ", "U   ",
];

/// One call of AVL's MODE menu, replayed line by line: the entry line,
/// then the menu before each command and the prompt, for the commands
/// that need no eigenmode computation or plot: a run-case number, `?`,
/// `M` (`PARMOD` on `IRUNE`), `T`, `D` (files opened with `read`), `G`,
/// `Z` ("No plot to zoom", the prompt without the menu), unknown commands
/// and the blank line that leaves (`IRUN` restored). Returns the terminal
/// text.
///
/// # Errors
/// [`ModeStop`] when the input ends, `PARMOD` stops, or a command needs
/// what RAVL does not replay here.
// Ported from AVL 3.52 amode.f: MODE (menu loop)
pub fn mode_session<'i>(
    s: &mut ModeSession,
    cx: &mut ModeContext<'_>,
    input: impl IntoIterator<Item = &'i str>,
    mut read: impl FnMut(&str) -> std::io::Result<String>,
) -> (String, Result<(), ModeStop>) {
    let mut lines = input.into_iter();
    let irun0 = *cx.irun;
    let mut out = mode_entry_line(cx.units);
    s.overlay.on = false;
    let mut menu = true;
    let r = loop {
        if menu {
            out.push_str(&mode_menu(
                &cx.tables.parval[..cx.tables.nrun],
                cx.units,
                s.irune,
                s.lsvmov,
            ));
        }
        menu = true;
        out.push_str(MODE_PROMPT);
        let Some(line) = lines.next() else {
            break Err(ModeStop::InputEnded);
        };
        let (com, arg) = askc_split(line);
        if com == "    " {
            *cx.irun = irun0;
            break Ok(());
        }
        if com == "?   " {
            continue;
        }
        match select_run_case(&com, cx.tables.nrun, &mut s.last) {
            CaseSelection::Selected(ir) => {
                s.irune = ir;
                continue;
            }
            CaseSelection::Undefined => {
                out.push_str(CASE_NOT_DEFINED);
                continue;
            }
            CaseSelection::NotANumber => arguments_first_integer(&arg, &mut s.last),
        }
        match com.as_str() {
            "M   " => {
                let mut st = ParmodState {
                    tables: cx.tables,
                    irun: cx.irun,
                    irune: &mut s.irune,
                };
                let ire = *st.irune;
                let (text, end) = parmod(&mut st, cx.units, ire, lines.by_ref());
                out.push_str(&text);
                if let Err(e) = end {
                    break Err(ModeStop::Parmod(e));
                }
            }
            "T   " => {
                let (text, end) = time_menu(&mut s.time, lines.by_ref());
                out.push_str(&text);
                if end.is_err() {
                    break Err(ModeStop::InputEnded);
                }
                menu = false;
            }
            "D   " => match overlay_command(&mut s.overlay, cx.fildef, &mut lines, &mut read) {
                Ok(text) => out.push_str(&text),
                Err(NameMissing) => break Err(ModeStop::InputEnded),
            },
            "G   " => s.lsvmov = !s.lsvmov,
            "Z   " => {
                out.push_str(" No plot to zoom\n");
                menu = false;
            }
            c if UNSUPPORTED.contains(&c) => break Err(ModeStop::Unsupported(com)),
            _ => out.push_str(OPTION_NOT_RECOGNIZED),
        }
    };
    (out, r)
}
