//! MODE's `T` command: the time-integration settings of AVL's eigenmode
//! animation and movie dump (`DTIMED`, `DTMOVIE`, `TMOVIE`), their
//! defaults and the menu that changes them, replayed line by line.

use ravl_io::fortran_fmt::fortran_g;
use ravl_io::userio::{RecordsError, getflt, read_reals_from_records};

use crate::parmod::askc_split;

/// The three time settings MODE's `T` command shows and changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeSettings {
    /// `DTIMED`: time step of the eigenmode animation's integration.
    pub dt_integration: f64,
    /// `DTMOVIE`: time between two frames of the movie dump.
    pub dt_frame: f64,
    /// `TMOVIE`: longest movie.
    pub movie_time: f64,
}

impl Default for TimeSettings {
    /// AVL's start values: 0.025, 0.05 and 10.
    // Ported from AVL 3.52 avl.f: AVL (DTIMED, DTMOVIE, TMOVIE defaults)
    fn default() -> Self {
        Self {
            dt_integration: 0.025,
            dt_frame: 0.05,
            movie_time: 10.0,
        }
    }
}

/// The `T` menu's state over one MODE session: the settings and the
/// number the last command line gave (`RINP(1)`).
///
/// AVL keeps that number in MODE's local `RINP`, so a later command whose
/// argument is an empty field (`m ,`) sets the stale number again. The
/// recorded AVL build starts it at 0 (`tests/data/modetime`), and RAVL
/// does the same.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TimeMenu {
    /// The settings.
    pub settings: TimeSettings,
    /// `RINP(1)`: the last number read from a command line.
    pub last_number: f64,
}

/// The input ran out while the `T` menu still read (AVL stops with a
/// Fortran end-of-file error there).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputEnded;

impl std::fmt::Display for InputEnded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the input ended inside MODE's T menu")
    }
}

impl std::error::Error for InputEnded {}

/// The settings block MODE's `T` command prints (format 2070), with its
/// leading blank line.
// Ported from AVL 3.52 amode.f: MODE (format 2070)
pub fn time_settings_listing(s: &TimeSettings) -> String {
    format!(
        "\n ===========================\n  I ntegration  delta(t): {}\n  O utput-frame delta(t): {}\n  M aximum movie time   : {}\n",
        fortran_g(s.dt_integration, 11, 5),
        fortran_g(s.dt_frame, 11, 5),
        fortran_g(s.movie_time, 11, 5)
    )
}

/// MODE's `T` command: print the settings, read an item and a value
/// until a blank line, and return the terminal text.
///
/// Items are `I`, `O` and `M` (any word starting with one, either case).
/// A number on the command line (AVL's `GETFLT`) sets the value; an empty
/// field sets the last number read before ([`TimeMenu::last_number`]);
/// none, or text that is not a number, asks for the value with a
/// list-directed `READ`: blank lines are skipped, `/` or `,` keeps the
/// value, a line that is not a number asks again, and only the first
/// number of a line counts. Values are not checked (AVL takes a negative
/// or zero time). Other items print "Item not recognized".
///
/// The menu takes lines from `input` only up to its blank line, so a
/// caller can pass `iter.by_ref()` and go on reading after it.
///
/// # Errors
/// [`InputEnded`] when the input runs out before the blank line.
// Ported from AVL 3.52 amode.f: MODE (T command)
pub fn time_menu<'i>(
    menu: &mut TimeMenu,
    input: impl IntoIterator<Item = &'i str>,
) -> (String, Result<(), InputEnded>) {
    let mut lines = input.into_iter();
    let mut out = String::new();
    let r = run(menu, &mut lines, &mut out);
    (out, r)
}

fn run<'i>(
    menu: &mut TimeMenu,
    lines: &mut impl Iterator<Item = &'i str>,
    out: &mut String,
) -> Result<(), InputEnded> {
    loop {
        out.push_str(&time_settings_listing(&menu.settings));
        out.push_str("\n Select item,value   c>  ");
        let line = lines.next().ok_or(InputEnded)?;
        let (item, arg) = askc_split(line);
        if item == "    " {
            return Ok(());
        }
        let (name, value) = match item.as_bytes()[0] {
            b'I' => ("integration delta(t)", &mut menu.settings.dt_integration),
            b'O' => ("output-frame delta(t)", &mut menu.settings.dt_frame),
            b'M' => ("maximum movie time", &mut menu.settings.movie_time),
            _ => {
                out.push_str(" Item not recognized\n");
                continue;
            }
        };
        let mut rinp = [menu.last_number];
        match getflt(&arg, &mut rinp, 1) {
            Ok(n) if n > 0 => {
                menu.last_number = rinp[0];
                *value = rinp[0];
            }
            _ => {
                out.push_str(" Enter new ");
                out.push_str(name);
                out.push_str(": ");
                // READ(*,*): records without an item are skipped, a record
                // that is not a number asks again.
                loop {
                    let record = lines.next().ok_or(InputEnded)?;
                    match read_reals_from_records(&[record], 1) {
                        Ok((fields, _)) => {
                            if let Some(v) = fields[0].value {
                                *value = v;
                            }
                            break;
                        }
                        Err(RecordsError::End) => {}
                        Err(RecordsError::NotANumber { .. }) => {
                            out.push_str(" Enter new ");
                            out.push_str(name);
                            out.push_str(": ");
                        }
                    }
                }
            }
        }
    }
}
