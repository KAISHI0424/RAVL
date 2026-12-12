//! The other OPER output commands of the first run case (T360), saved by
//! `tools/run_avl_commands.sh` for the solver samples in
//! `reference/outputs/<case>/text/` (as AVL prints them) and
//! `reference/outputs/<case>/mrf/` (machine-readable, full precision).

use std::fs;
use std::path::PathBuf;

use crate::{DataError, outputs_dir};

/// The OPER commands saved as text, in the order the session runs them:
/// total, surface, strip (also in body axes), element and body forces,
/// hinge moments, shear and bending, the spanloading file, and the three
/// derivative listings.
pub const TEXT_COMMANDS: [&str; 12] = [
    "ft", "fn", "fs", "fsb", "fe", "fb", "hm", "vm", "cn", "st", "sm", "sb",
];

/// The commands also saved in MRF: the ones the main reference session
/// (`ft-<n>.txt`, `st-<n>.txt`) does not cover. `FSB` has no MRF form.
pub const MRF_COMMANDS: [&str; 9] = ["fn", "fs", "fe", "fb", "hm", "vm", "cn", "sm", "sb"];

/// The samples also saved at a second, sideslipped state (T390):
/// `<cmd>-s.txt`, from run case 1 set to alpha 4, beta 4 deg, `pb/2V`
/// 0.05, `qc/2V` 0, `rb/2V` 0.03 (stability axes, as AVL's `R` and `Y`
/// set them), every control 0 but the rudder at 5 deg.
pub const SIDESLIP_CASES: [&str; 2] = ["vanilla", "bd"];

/// Samples outside the six solver samples whose run case 1 command
/// outputs are saved too (T724): `hers-zsym05`, a wing above a `Z`-image
/// ground plane (`IZSYM = 1`, `Zsym = -0.25`), for the image terms of VM.
/// (An `IYSYM = 1` sample, testdes, is among the six.)
pub const IMAGE_CASES: [&str; 1] = ["hers-zsym05"];

/// The samples also saved at their run case 2 (T727): `<cmd>-2.txt`, from
/// a session of its own that selects case 2 and executes it as the run
/// file sets it up (so the bodies' setup is built for case 2). The same
/// commands as at the sideslipped state ([`SIDESLIP_MRF_COMMANDS`] in MRF).
/// plane and b737 have one run case only.
pub const CASE2_CASES: [&str; 2] = ["bd", "supra"];

/// The commands saved in MRF at the sideslipped state: FT and ST too, as
/// no main session has that state.
pub const SIDESLIP_MRF_COMMANDS: [&str; 11] = [
    "ft", "st", "fn", "fs", "fe", "fb", "hm", "vm", "cn", "sm", "sb",
];

/// The form a command's output was saved in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandFormat {
    /// As AVL prints it on the screen or to a file.
    Text,
    /// AVL's machine-readable format (after the `MRF` toggle).
    Mrf,
}

impl CommandFormat {
    /// The folder under `reference/outputs/<case>/`.
    pub const fn folder(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Mrf => "mrf",
        }
    }

    /// The commands saved in this form.
    pub const fn commands(self) -> &'static [&'static str] {
        match self {
            Self::Text => &TEXT_COMMANDS,
            Self::Mrf => &MRF_COMMANDS,
        }
    }

    /// The commands saved in this form at the sideslipped state.
    pub const fn sideslip_commands(self) -> &'static [&'static str] {
        match self {
            Self::Text => &TEXT_COMMANDS,
            Self::Mrf => &SIDESLIP_MRF_COMMANDS,
        }
    }
}

/// Where the output of `command` (lower case, e.g. `"fn"`) for run case 1
/// of `case` is kept.
pub fn command_output_path(case: &str, format: CommandFormat, command: &str) -> PathBuf {
    outputs_dir()
        .join(case)
        .join(format.folder())
        .join(format!("{command}-1.txt"))
}

/// The output of `command` for run case 1 of `case`, with line ends as
/// AVL wrote them on Linux (a Windows checkout's CRLF is undone).
pub fn command_output(
    case: &str,
    format: CommandFormat,
    command: &str,
) -> Result<String, DataError> {
    if !format.commands().contains(&command) {
        return Err(DataError(format!(
            "'{command}' is not saved in {}",
            format.folder()
        )));
    }
    let path = command_output_path(case, format, command);
    fs::read_to_string(&path)
        .map(|s| s.replace("\r\n", "\n"))
        .map_err(|e| DataError(format!("{}: {e}", path.display())))
}

/// The output of `command` for `case` at the sideslipped state
/// (`<cmd>-s.txt`, see [`SIDESLIP_CASES`]), with line ends as AVL wrote
/// them on Linux.
pub fn sideslip_output(
    case: &str,
    format: CommandFormat,
    command: &str,
) -> Result<String, DataError> {
    if !SIDESLIP_CASES.contains(&case) {
        return Err(DataError(format!("'{case}' has no sideslipped state")));
    }
    if !format.sideslip_commands().contains(&command) {
        return Err(DataError(format!(
            "'{command}' is not saved in {} at the sideslipped state",
            format.folder()
        )));
    }
    let path = outputs_dir()
        .join(case)
        .join(format.folder())
        .join(format!("{command}-s.txt"));
    fs::read_to_string(&path)
        .map(|s| s.replace("\r\n", "\n"))
        .map_err(|e| DataError(format!("{}: {e}", path.display())))
}

/// The output of `command` for `case` at its run case 2 (`<cmd>-2.txt`,
/// see [`CASE2_CASES`]), with line ends as AVL wrote them on Linux.
pub fn case2_output(case: &str, format: CommandFormat, command: &str) -> Result<String, DataError> {
    if !CASE2_CASES.contains(&case) {
        return Err(DataError(format!("'{case}' has no run case 2 outputs")));
    }
    if !format.sideslip_commands().contains(&command) {
        return Err(DataError(format!(
            "'{command}' is not saved in {} at run case 2",
            format.folder()
        )));
    }
    let path = outputs_dir()
        .join(case)
        .join(format.folder())
        .join(format!("{command}-2.txt"));
    fs::read_to_string(&path)
        .map(|s| s.replace("\r\n", "\n"))
        .map_err(|e| DataError(format!("{}: {e}", path.display())))
}
