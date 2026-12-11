//! The TRMSET probe's output (`tools/probes/src/trmset_c1.f`, T370): AVL's
//! level and banked flight setup (the `C1` command) on 60 run-case states.

use crate::{DataError, probes_dir};

/// One state of the probe: the references, the parameters before, the
/// messages TRMSET printed and the run case after.
#[derive(Debug, Clone, PartialEq)]
pub struct TrimSetupState {
    /// The state's number, from 1.
    pub k: usize,
    /// `UNITL`, `SREF`, `CREF`, `BREF`.
    pub refs: [f64; 4],
    /// `RHO0`, `GEE0`, `RMASS0`.
    pub defaults: [f64; 3],
    /// `PARVAL` before the setup, every parameter not zero: (index from
    /// 1, value).
    pub before: Vec<(usize, f64)>,
    /// `ICON` before, for variables 1..NVTOT.
    pub icon_before: Vec<usize>,
    /// `CONVAL` before, for constraints 1..NCTOT.
    pub conval_before: Vec<f64>,
    /// The lines TRMSET printed, blank ones included.
    pub messages: Vec<String>,
    /// `ICON` after, for variables 1..NVTOT.
    pub icon: Vec<usize>,
    /// `CONVAL` after, for constraints 1..NCTOT.
    pub conval: Vec<f64>,
    /// `PARVAL` after, for parameters 1..IPTOT.
    pub parval: Vec<f64>,
    /// `ITRIM` after.
    pub itrim: i64,
}

/// The states of `tests/data/probes/trmset_c1.txt`.
///
/// # Errors
/// A missing or damaged file (see [`parse_trim_setup`]).
pub fn trim_setup_states() -> Result<Vec<TrimSetupState>, DataError> {
    probe_states("trmset_c1.txt")
}

/// The states of `tests/data/probes/trmset_c2.txt`: the looping flight
/// setup (`C2`, `tools/probes/src/trmset_c2.f`, T095), in the same format.
///
/// # Errors
/// A missing or damaged file (see [`parse_trim_setup`]).
pub fn looping_setup_states() -> Result<Vec<TrimSetupState>, DataError> {
    probe_states("trmset_c2.txt")
}

fn probe_states(name: &str) -> Result<Vec<TrimSetupState>, DataError> {
    let path = probes_dir().join(name);
    let text = std::fs::read_to_string(&path)
        .map_err(|e| DataError(format!("{}: {e}", path.display())))?;
    parse_trim_setup(&text).map_err(|e| DataError(format!("{}: {e}", path.display())))
}

fn num<T: std::str::FromStr>(t: Option<&str>, line: usize, what: &str) -> Result<T, String> {
    let t = t.ok_or_else(|| format!("line {line}: no {what}"))?;
    t.parse()
        .map_err(|_| format!("line {line}: '{t}' is not a valid {what}"))
}

/// Parses the probe's output: `STATE` rows open a state, `IN`, `ICON0`,
/// `CONVAL0` (before), `ICON`, `CONVAL` and `PARVAL` (after) rows fill it
/// in order, `ITRIM` closes it, and the
/// last line `STATES <n>` gives the count. Any other line between `STATE`
/// and the first `ICON` is one of TRMSET's messages.
///
/// # Errors
/// `line N: ...` for a row of another state, an index out of order, a bad
/// number, a message after the run case's rows, a state left open, or a
/// count that does not match.
pub fn parse_trim_setup(text: &str) -> Result<Vec<TrimSetupState>, String> {
    let mut out: Vec<TrimSetupState> = Vec::new();
    let mut open: Option<TrimSetupState> = None;
    let mut count = None;
    for (i, line) in text.lines().enumerate() {
        let n = i + 1;
        if count.is_some() {
            return Err(format!("line {n}: text after the STATES line"));
        }
        let mut t = line.split_whitespace();
        let tag = t.next().unwrap_or("");
        let own = |t: &mut std::str::SplitWhitespace, s: &Option<TrimSetupState>| {
            let k: usize = num(t.next(), n, "state number")?;
            match s {
                Some(s) if s.k == k => Ok(()),
                Some(s) => Err(format!("line {n}: state {k} inside state {}", s.k)),
                None => Err(format!("line {n}: {tag} outside a state")),
            }
        };
        let index = |t: &mut std::str::SplitWhitespace, next: usize| -> Result<(), String> {
            let i: usize = num(t.next(), n, "index")?;
            if i == next {
                Ok(())
            } else {
                Err(format!("line {n}: index {i}, expected {next}"))
            }
        };
        let done = |t: &mut std::str::SplitWhitespace| match t.next() {
            Some(x) => Err(format!("line {n}: unexpected '{x}'")),
            None => Ok(()),
        };
        match tag {
            "STATE" => {
                if let Some(s) = &open {
                    return Err(format!("line {n}: state {} has no ITRIM", s.k));
                }
                let k: usize = num(t.next(), n, "state number")?;
                if k != out.len() + 1 {
                    return Err(format!("line {n}: state {k}, expected {}", out.len() + 1));
                }
                let mut v = [0.0; 7];
                for x in &mut v {
                    *x = num(t.next(), n, "number")?;
                }
                done(&mut t)?;
                open = Some(TrimSetupState {
                    k,
                    refs: [v[0], v[1], v[2], v[3]],
                    defaults: [v[4], v[5], v[6]],
                    before: Vec::new(),
                    icon_before: Vec::new(),
                    conval_before: Vec::new(),
                    messages: Vec::new(),
                    icon: Vec::new(),
                    conval: Vec::new(),
                    parval: Vec::new(),
                    itrim: 0,
                });
            }
            "IN" => {
                own(&mut t, &open)?;
                let s = open.as_mut().unwrap();
                if !s.icon_before.is_empty() || !s.messages.is_empty() {
                    return Err(format!("line {n}: IN out of order"));
                }
                let ip: usize = num(t.next(), n, "index")?;
                if s.before.last().is_some_and(|b| b.0 >= ip) {
                    return Err(format!("line {n}: index {ip} out of order"));
                }
                s.before.push((ip, num(t.next(), n, "number")?));
                done(&mut t)?;
            }
            "ICON0" => {
                own(&mut t, &open)?;
                let s = open.as_mut().unwrap();
                if !s.conval_before.is_empty() || !s.messages.is_empty() {
                    return Err(format!("line {n}: ICON0 out of order"));
                }
                index(&mut t, s.icon_before.len() + 1)?;
                s.icon_before.push(num(t.next(), n, "constraint index")?);
                done(&mut t)?;
            }
            "CONVAL0" => {
                own(&mut t, &open)?;
                let s = open.as_mut().unwrap();
                if s.icon_before.is_empty() || !s.messages.is_empty() {
                    return Err(format!("line {n}: CONVAL0 out of order"));
                }
                index(&mut t, s.conval_before.len() + 1)?;
                s.conval_before.push(num(t.next(), n, "number")?);
                done(&mut t)?;
            }
            "ICON" => {
                own(&mut t, &open)?;
                let s = open.as_mut().unwrap();
                index(&mut t, s.icon.len() + 1)?;
                s.icon.push(num(t.next(), n, "constraint index")?);
                done(&mut t)?;
            }
            "CONVAL" | "PARVAL" => {
                own(&mut t, &open)?;
                let s = open.as_mut().unwrap();
                if s.icon.is_empty() || (tag == "CONVAL" && !s.parval.is_empty()) {
                    return Err(format!("line {n}: {tag} out of order"));
                }
                let list = if tag == "CONVAL" {
                    &mut s.conval
                } else {
                    &mut s.parval
                };
                index(&mut t, list.len() + 1)?;
                list.push(num(t.next(), n, "number")?);
                done(&mut t)?;
            }
            "ITRIM" => {
                own(&mut t, &open)?;
                let mut s = open.take().unwrap();
                if s.parval.is_empty() {
                    return Err(format!("line {n}: ITRIM before PARVAL"));
                }
                s.itrim = num(t.next(), n, "number")?;
                done(&mut t)?;
                out.push(s);
            }
            "STATES" => {
                if let Some(s) = &open {
                    return Err(format!("line {n}: state {} has no ITRIM", s.k));
                }
                let c: usize = num(t.next(), n, "count")?;
                done(&mut t)?;
                if c != out.len() {
                    return Err(format!(
                        "line {n}: {c} states announced, {} read",
                        out.len()
                    ));
                }
                count = Some(c);
            }
            _ => match open.as_mut() {
                Some(s) if s.icon.is_empty() => s.messages.push(line.to_string()),
                Some(s) => {
                    return Err(format!("line {n}: message after state {}'s rows", s.k));
                }
                None => return Err(format!("line {n}: '{line}' outside a state")),
            },
        }
    }
    match (count, open) {
        (_, Some(s)) => Err(format!("end of file: state {} has no ITRIM", s.k)),
        (None, None) => Err("end of file: no STATES line".into()),
        (Some(_), None) => Ok(out),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "STATE   1  1.0E+000 2.0E+000 3.0E+000 4.0E+000 5.0E+000 6.0E+000 7.0E+000
IN   1   8  3.0E+001
ICON0   1   1   1
CONVAL0   1   1  6.0E-001

     .. setting new velocity for run case  1
ICON   1   1   6
ICON   1   2   2
CONVAL   1   1  0.0E+000
PARVAL   1   1  0.0E+000
PARVAL   1   2  2.5E-001
ITRIM   1  -1
STATES   1
";

    #[test]
    fn a_state_parses() {
        let s = parse_trim_setup(ONE).unwrap();
        assert_eq!(s.len(), 1);
        let s = &s[0];
        assert_eq!(
            (s.k, s.refs, s.defaults),
            (1, [1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0])
        );
        assert_eq!(s.before, [(8, 30.0)]);
        assert_eq!(
            (s.icon_before.as_slice(), s.conval_before.as_slice()),
            (&[1][..], &[0.6][..])
        );
        assert_eq!(
            s.messages,
            ["", "     .. setting new velocity for run case  1"]
        );
        assert_eq!(
            (s.icon.as_slice(), s.conval.as_slice()),
            (&[6, 2][..], &[0.0][..])
        );
        assert_eq!((s.parval.as_slice(), s.itrim), (&[0.0, 0.25][..], -1));
    }

    fn damaged(from: &str, to: &str) -> String {
        assert!(ONE.contains(from), "{from}");
        parse_trim_setup(&ONE.replacen(from, to, 1)).unwrap_err()
    }

    #[test]
    fn damage_gives_exact_errors() {
        assert_eq!(damaged("STATES   1\n", ""), "end of file: no STATES line");
        assert_eq!(
            damaged("ICON0   1   1   1\n", ""),
            "line 3: CONVAL0 out of order"
        );
        assert_eq!(
            damaged("CONVAL0   1   1", "IN   1   9  1.0\nCONVAL0   1   1"),
            "line 4: IN out of order"
        );
        assert_eq!(
            damaged("ICON0   1   1   1", "ICON0   1   2   1"),
            "line 3: index 2, expected 1"
        );
        assert_eq!(
            damaged("STATES   1", "STATES   2"),
            "line 13: 2 states announced, 1 read"
        );
        assert_eq!(
            damaged("ITRIM   1  -1\n", ""),
            "line 12: state 1 has no ITRIM"
        );
        assert_eq!(
            damaged("ICON   1   2", "ICON   1   3"),
            "line 8: index 3, expected 2"
        );
        assert_eq!(
            damaged("ICON   1   2", "ICON   2   2"),
            "line 8: state 2 inside state 1"
        );
        assert_eq!(
            damaged("PARVAL   1   2  2.5E-001", "PARVAL   1   2  2.5Q-001"),
            "line 11: '2.5Q-001' is not a valid number"
        );
        assert_eq!(
            damaged("CONVAL   1   1  0.0E+000\n", "CONVAL   1   1  0.0E+000 9\n"),
            "line 9: unexpected '9'"
        );
        assert_eq!(
            damaged("STATE   1 ", "STATE   2 "),
            "line 1: state 2, expected 1"
        );
        assert_eq!(
            damaged("ITRIM   1  -1", "ITRIM   1  -1\nstray"),
            "line 13: 'stray' outside a state"
        );
        assert_eq!(
            damaged("PARVAL   1   1", "late\nPARVAL   1   1"),
            "line 10: message after state 1's rows"
        );
        assert_eq!(
            damaged("STATES   1\n", "STATES   1\nmore\n"),
            "line 14: text after the STATES line"
        );
        assert_eq!(
            damaged("ITRIM   1  -1", "ITRIM   1  x"),
            "line 12: 'x' is not a valid number"
        );
    }
}
