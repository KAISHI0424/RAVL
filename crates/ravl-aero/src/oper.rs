//! AVL's OPER menu text: the run-case header, the variable/constraint
//! table (`CONLST`) and the command list printed before each command
//! (label 800), and the prompt.

use ravl_geom::input::{NoConstraint, constraint_table};
use ravl_io::avl::AvlFile;
use ravl_io::run::read::RunTables;
use ravl_io::run::tables::UnitNames;
use ravl_io::run::write::write_run;
use ravl_io::userio::{Item, askc_split, read_items};

/// The command list of OPER's menu (format 1052), with its leading blank
/// line.
pub const OPER_COMMANDS: &str = "
  C1  set level or banked  horizontal flight constraints
  C2  set steady pitch rate (looping) flight constraints
  M odify parameters                                    

 \"#\" select  run case          L ist defined run cases   
  +  add new run case          S ave run cases to file   
  -  delete  run case          F etch run cases from file
  N ame current run case       W rite forces to file     

 eX ecute run case             I nitialize variables     

  G eometry plot               T refftz Plane plot       

  ST  stability derivatives    FT  total   forces        
  SB  body-axis derivatives    FN  surface forces        
  RE  reference quantities     FS  strip   forces (FSB bodyaxes)
  DE  design changes           FE  element forces        
  O ptions                     FB  body forces           
                               HM  hinge moments         
  OB offbody flow survey       VM  strip shear,moment    
  MRF  machine-readable format CPOM OML surface pressures
";

/// OPER's menu for run case `irun` (from 1) of `tables`: the header
/// (format 1050: `CFRAC`'s `irun/nrun` and the 40-character title), the
/// variable/constraint table of that case (`CONLST`) and the command list
/// ([`OPER_COMMANDS`]), as AVL's bytes. The prompt ([`oper_prompt`])
/// follows it.
///
/// # Errors
/// [`NoConstraint`] when a variable of the case names no constraint of
/// the file.
///
/// # Panics
/// When `irun` is 0 or past the tables, or the tables were read for
/// another number of controls than the file declares.
// Ported from AVL 3.52 aoper.f: OPER (label 800: formats 1050, 1052; CFRAC; CONLST)
pub fn oper_menu(file: &AvlFile, tables: &RunTables, irun: usize) -> Result<Vec<u8>, NoConstraint> {
    let title: String = tables.titles[irun - 1]
        .as_deref()
        .unwrap_or("")
        .chars()
        .take(40)
        .collect();
    let mut out = format!(
        "\n Operation of run case {irun}/{}:  {title:<40}\n ==========================================================\n\n",
        tables.nrun
    )
    .into_bytes();
    out.extend(constraint_table(
        file,
        &tables.icon[irun - 1],
        &tables.conval[irun - 1],
    )?);
    out.extend_from_slice(OPER_COMMANDS.as_bytes());
    Ok(out)
}

/// OPER's prompt for run case `irun` of `nrun` (`ASKC` of
/// ` .OPER (case irun/nrun)^`), with the blank line before it.
// Ported from AVL 3.52 aoper.f: OPER (label 810)
#[must_use]
pub fn oper_prompt(irun: usize, nrun: usize) -> String {
    format!("\n .OPER (case {irun}/{nrun})   c>  ")
}

/// What [`oper_session`] works on.
#[derive(Debug)]
pub struct OperContext<'a> {
    /// The configuration (its controls name the table's rows).
    pub file: &'a AvlFile,
    /// The run cases.
    pub tables: &'a mut RunTables,
    /// `IRUN`: OPER's current run case (from 1).
    pub irun: &'a mut usize,
    /// `IRUNE`: MODE's run case (0 = all), which `-` keeps in range.
    pub irune: &'a mut usize,
    /// The unit names `L` prints (`PARNSET`).
    pub units: &'a UnitNames,
    /// Whether the titles stand for Latin-1 bytes (see
    /// `ravl_io::run::write::write_run`).
    pub latin1: bool,
}

/// Why [`oper_session`] stopped before the blank line that leaves OPER.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperStop {
    /// The input ended while OPER waited for a line.
    InputEnded,
    /// A command this replay does not handle (as `askc_split` gave it):
    /// everything but `?`, a run-case number, `+`, `-`, `N` and `L`.
    Unsupported(String),
    /// A variable of the current case names no constraint.
    NoConstraint(NoConstraint),
}

/// AVL's run-case limit `NRMAX`.
const NRMAX: usize = ravl_io::run::lines::NRMAX as usize;

/// OPER's menu loop for its run-case commands, replayed line by line: the
/// menu before each command and the prompt, `?`, a number (`READ` of the
/// command: out of range is limited, "* Run case index was limited to
/// available range"; not a whole number, "* Invalid command: "), `+`
/// (copies the current case after it and moves to it), `-` (deletes it;
/// "* Cannot delete one remaining run case"), `N` (names the case from
/// the argument, or asks: a blank answer keeps the name), `L` (`RUNSAV`
/// to the terminal) and the blank line that leaves. Returns the terminal
/// text as AVL's bytes.
///
/// # Errors
/// [`OperStop`] when the input ends, a command is not one of these, or a
/// case's table cannot be printed.
// Ported from AVL 3.52 aoper.f: OPER (run-case commands)
pub fn oper_session<'i>(
    cx: &mut OperContext<'_>,
    input: impl IntoIterator<Item = &'i str>,
) -> (Vec<u8>, Result<(), OperStop>) {
    let mut lines = input.into_iter();
    let mut out = Vec::new();
    let r = run(cx, &mut lines, &mut out);
    (out, r)
}

fn run<'i>(
    cx: &mut OperContext<'_>,
    lines: &mut impl Iterator<Item = &'i str>,
    out: &mut Vec<u8>,
) -> Result<(), OperStop> {
    let say = |out: &mut Vec<u8>, text: &str| {
        out.push(b' ');
        out.extend_from_slice(text.as_bytes());
        out.push(b'\n');
    };
    loop {
        out.extend(oper_menu(cx.file, cx.tables, *cx.irun).map_err(OperStop::NoConstraint)?);
        out.extend_from_slice(oper_prompt(*cx.irun, cx.tables.nrun).as_bytes());
        let line = lines.next().ok_or(OperStop::InputEnded)?;
        let (com, arg) = askc_split(line);
        let t = &mut *cx.tables;
        match com.as_str() {
            "    " => return Ok(()),
            "?   " => {}
            "+   " => {
                if t.nrun == NRMAX {
                    out.push(b'\n');
                    say(out, "* Run case array limit NRMAX reached");
                } else {
                    t.nrun += 1;
                    for jr in (*cx.irun + 1..=t.nrun).rev() {
                        t.copy_case(jr, jr - 1);
                    }
                    say(out, "Initializing new run case from current one");
                    *cx.irun += 1;
                }
            }
            "-   " => {
                if t.nrun <= 1 {
                    out.push(b'\n');
                    say(out, "* Cannot delete one remaining run case");
                } else {
                    for jr in *cx.irun..t.nrun {
                        t.copy_case(jr, jr + 1);
                    }
                    t.nrun -= 1;
                    *cx.irun = (*cx.irun).min(t.nrun).max(1);
                    *cx.irune = (*cx.irune).min(t.nrun).max(1);
                }
            }
            c if c.as_bytes()[0].is_ascii_digit() => {
                match read_items(c, &[Item::Integer]) {
                    Ok(f) => {
                        // An integer item reads as an exact i32 value; a
                        // null one keeps IRUN.
                        #[allow(clippy::cast_possible_truncation)]
                        let v = f[0].value.map_or(*cx.irun as i64, |v| v as i64);
                        #[allow(clippy::cast_possible_wrap)]
                        let n = t.nrun as i64;
                        if v < 1 || v > n {
                            say(out, "* Run case index was limited to available range");
                        }
                        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
                        let ir = v.clamp(1, n) as usize;
                        *cx.irun = ir;
                    }
                    Err(_) => say(out, &format!("* Invalid command: {c}")),
                }
            }
            "N   " => {
                let ir = *cx.irun;
                let new = if arg.is_empty() {
                    let old: String = t.titles[ir - 1]
                        .as_deref()
                        .unwrap_or("")
                        .chars()
                        .take(40)
                        .collect();
                    out.extend_from_slice(
                        format!("\n Enter run case name:  {old:<40}\n").as_bytes(),
                    );
                    let answer: String = lines
                        .next()
                        .ok_or(OperStop::InputEnded)?
                        .chars()
                        .take(80)
                        .collect();
                    (!answer.trim_matches(' ').is_empty()).then_some(answer)
                } else {
                    Some(arg)
                };
                if let Some(title) = new {
                    // RTITLE is CHARACTER*40.
                    let title: String = title.chars().take(40).collect();
                    t.titles[ir - 1] = Some(title.trim_end_matches(' ').to_string());
                }
            }
            "L   " => {
                let controls = cx.file.control_name_bytes();
                out.extend(write_run(t, &controls, cx.units, cx.latin1));
            }
            _ => return Err(OperStop::Unsupported(com)),
        }
    }
}
