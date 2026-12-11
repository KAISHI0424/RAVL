//! AVL's OPER menu text: the run-case header, the variable/constraint
//! table (`CONLST`) and the command list printed before each command
//! (label 800), and the prompt.

use ravl_geom::input::{NoConstraint, constraint_table};
use ravl_io::avl::AvlFile;
use ravl_io::run::read::RunTables;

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
