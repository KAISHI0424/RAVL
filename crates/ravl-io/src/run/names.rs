//! Names on `.run` constraint and parameter lines, matched as AVL's
//! `RUNGET` (`avl.f`) matches them (task T181).
//!
//! `RUNGET` copies the text before `->` into `VARN` and the text between
//! `->` and `=` into `CONN` (both `CHARACTER*12`), and the text before `=` of
//! a parameter line into `PARN` (`CHARACTER*8`), cutting longer text. It
//! strips leading and trailing blanks (not tabs) and takes the first table
//! entry that *contains* the name (`INDEX`): `a` finds `alpha`, `/2V` finds
//! `pb/2V`, and an empty name finds the first entry. Names are
//! case-sensitive.
//!
//! Because `PARN` holds only 8 characters, `visc CL_u` is cut to `visc CL_`
//! and sets `visc CL_a` (and `visc CM_u` sets `visc CM_a`): AVL cannot read
//! those two parameters from a `.run` file, and RAVL does the same.

use super::tables::{Constraint, ICTOT, IPTOT, IVTOT, Parameter, Slot, Variable};

/// Length of `VARN` and `CONN`.
pub const VARN_LEN: usize = 12;
/// Length of `PARN`.
pub const PARN_LEN: usize = 8;

/// The name tables `RUNGET` searches: `VARNAM`, `CONNAM` and `PARNAM`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunNames {
    variables: Vec<[u8; 12]>,
    constraints: Vec<[u8; 12]>,
    parameters: [[u8; 10]; IPTOT],
}

/// Fortran `INDEX(hay, needle) != 0`; an empty needle is found at 1.
fn contains(hay: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || hay.windows(needle.len()).any(|w| w == needle)
}

/// Assign `text` to a `CHARACTER*n` variable and `STRIP` it: cut to `n`
/// bytes, then drop leading and trailing blanks.
fn cut_strip(text: &[u8], n: usize) -> &[u8] {
    let s = &text[..text.len().min(n)];
    let start = s.iter().position(|&c| c != b' ').unwrap_or(s.len());
    let end = s.iter().rposition(|&c| c != b' ').map_or(start, |e| e + 1);
    &s[start..end]
}

/// AVL's warning for a name not in its table, as it prints it
/// (`WRITE(*,*) 'Ignoring unrecognized <what>: ', NAME`).
fn warning(what: &str, name: &[u8]) -> String {
    format!(
        " Ignoring unrecognized {what}: {}",
        String::from_utf8_lossy(name)
    )
}

impl RunNames {
    /// The tables for a model whose controls are named `controls` (AVL's
    /// `DNAME`, `CHARACTER*16`, in declaration order), as `PARSET` builds
    /// them: the controls follow the fixed variables and constraints.
    // Ported from AVL 3.52 avl.f: PARSET (VARNAM(IV) = DNAME(N), CONNAM(IC) = DNAME(N))
    pub fn new(controls: &[&[u8]]) -> Self {
        let mut variables: Vec<[u8; 12]> = Variable::ALL.iter().map(|v| v.name()).collect();
        let mut constraints: Vec<[u8; 12]> = Constraint::ALL.iter().map(|c| c.name()).collect();
        for name in controls {
            let mut d = [b' '; 16];
            let n = name.len().min(16);
            d[..n].copy_from_slice(&name[..n]);
            let mut c = [b' '; 12];
            c.copy_from_slice(&d[..12]);
            variables.push(c);
            constraints.push(c);
        }
        Self {
            variables,
            constraints,
            parameters: Parameter::ALL.map(|p| p.name()),
        }
    }

    /// The variable named by the text before `->` (`LINE(1:KARR-1)`), or
    /// AVL's warning.
    // Ported from AVL 3.52 avl.f: RUNGET (VARN lookup)
    pub fn variable(&self, text: &str) -> Result<Slot<Variable>, String> {
        let name = cut_strip(text.as_bytes(), VARN_LEN);
        match self.variables.iter().position(|v| contains(v, name)) {
            Some(i) if i < IVTOT => Ok(Slot::Fixed(Variable::ALL[i])),
            Some(i) => Ok(Slot::Control(i - IVTOT + 1)),
            None => Err(warning("variable", name)),
        }
    }

    /// The constraint named by the text between `->` and `=`
    /// (`LINE(KARR+2:KEQU-1)`), or AVL's warning.
    pub fn constraint(&self, text: &str) -> Result<Slot<Constraint>, String> {
        let name = cut_strip(text.as_bytes(), VARN_LEN);
        match self.constraints.iter().position(|c| contains(c, name)) {
            Some(i) if i < ICTOT => Ok(Slot::Fixed(Constraint::ALL[i])),
            Some(i) => Ok(Slot::Control(i - ICTOT + 1)),
            None => Err(warning("constraint", name)),
        }
    }

    /// The parameter named by the text before `=` (`LINE(1:KEQU-1)`), or
    /// AVL's warning.
    pub fn parameter(&self, text: &str) -> Result<Parameter, String> {
        let name = cut_strip(text.as_bytes(), PARN_LEN);
        match self.parameters.iter().position(|p| contains(p, name)) {
            Some(i) => Ok(Parameter::ALL[i]),
            None => Err(warning("parameter", name)),
        }
    }

    /// Both names of a constraint line: the variable is looked up first,
    /// so a line with two unknown names warns about the variable only.
    pub fn constraint_line(
        &self,
        variable: &str,
        constraint: &str,
    ) -> Result<(Slot<Variable>, Slot<Constraint>), String> {
        Ok((self.variable(variable)?, self.constraint(constraint)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_name_finds_the_first_entry() {
        let t = RunNames::new(&[]);
        assert_eq!(t.variable("   "), Ok(Slot::Fixed(Variable::Alpha)));
        assert_eq!(t.constraint(""), Ok(Slot::Fixed(Constraint::Alpha)));
        assert_eq!(t.parameter(" "), Ok(Parameter::Alpha));
    }

    #[test]
    fn viscous_u_names_set_the_a_parameters() {
        let t = RunNames::new(&[]);
        assert_eq!(t.parameter(" visc CL_u "), Ok(Parameter::ViscClA));
        assert_eq!(t.parameter(" visc CM_u"), Ok(Parameter::ViscCmA));
        assert_eq!(t.parameter("visc CL_u"), Ok(Parameter::ViscClA));
    }

    #[test]
    fn controls_follow_the_fixed_entries() {
        let t = RunNames::new(&[b"flap", b"verylongcontrol1"]);
        assert_eq!(t.variable(" flap "), Ok(Slot::Control(1)));
        assert_eq!(t.constraint("verylongcontr"), Ok(Slot::Control(2)));
        // Cut to 12 characters, a longer name still finds the control.
        assert_eq!(t.variable("verylongcontrol1XYZ"), Ok(Slot::Control(2)));
        assert_eq!(
            t.variable("flaps"),
            Err(" Ignoring unrecognized variable: flaps".into())
        );
    }
}
