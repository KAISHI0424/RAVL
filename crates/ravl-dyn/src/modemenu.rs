//! MODE's menu text: the line MODE prints on entry, the run-case table
//! and command list it prints before each command (label 800), its
//! prompt, and the message for a command it does not know.

use ravl_io::run::tables::{IPTOT, Parameter, UnitNames};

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
