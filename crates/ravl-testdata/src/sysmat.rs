//! AVL's system matrices (`reference/outputs/<case>/sys.txt`, written by
//! `tools/sysdump/run.sh`, T374): per run case the state-space matrices A,
//! B and the residual vector R of the MODE menu's `S` command (`SYSMAT`)
//! and of its `SC` command (`APPMAT`, with the apparent mass), 17 digits,
//! without the sign changes `SYSSHO` prints them with.

use crate::{DataError, outputs_dir};

/// The samples with a system-matrix dump.
pub const SYS_CASES: [&str; 3] = ["plane", "b737", "supra"];

/// A, B and R of one command: `a[i][j]` is `ASYS(i+1, j+1)`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StateSystem {
    /// `ASYS(1..NSYS, 1..NSYS)`, by row.
    pub a: Vec<Vec<f64>>,
    /// `BSYS(1..NSYS, 1..NCONTROL)`, by row.
    pub b: Vec<Vec<f64>>,
    /// `RSYS(1..NSYS)`.
    pub r: Vec<f64>,
}

/// The state MODE's EXEC left and the totals SYSMAT reads (T839).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SysState {
    /// `ALFA`, `BETA` (radians).
    pub alfa: f64,
    /// `BETA` (radians).
    pub beta: f64,
    /// `VINF(1:3)`.
    pub vinf: [f64; 3],
    /// `WROT(1:3)`.
    pub wrot: [f64; 3],
    /// `UNITL`, `SREF`, `CREF`, `BREF`.
    pub refs: [f64; 4],
    /// `XYZREF(1:3)`.
    pub xyzref: [f64; 3],
    /// `DELCON(1..NCONTROL)`.
    pub delcon: Vec<f64>,
    /// `PARVAL(1..IPTOT, run case)` (30 parameters).
    pub parval: Vec<f64>,
    /// `AMASS(k, l)`: apparent mass for unit density.
    pub amass: [[f64; 3]; 3],
    /// `AINER(k, l)`: apparent inertia for unit density.
    pub ainer: [[f64; 3]; 3],
    /// `CFTOT(1:3)`, `CMTOT(1:3)` (body axes).
    pub ftot: [f64; 6],
    /// `CFTOT_U(1:3, iu)`, `CMTOT_U(1:3, iu)` for iu = 1..6.
    pub ftot_u: [[f64; 6]; 6],
    /// `CFTOT_D(1:3, n)`, `CMTOT_D(1:3, n)` per control.
    pub ftot_d: Vec<[f64; 6]>,
}

/// The matrices of one run case.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemMatrices {
    /// The run case, from 1.
    pub run: usize,
    /// `NSYS`, the number of states (12).
    pub nsys: usize,
    /// `NCONTROL`.
    pub ncontrol: usize,
    /// The state and totals before the matrices (T839).
    pub state: SysState,
    /// `SYSMAT`'s (rows `ASYS`, `BSYS`, `RSYS`).
    pub sysmat: StateSystem,
    /// `APPMAT`'s (rows `AAPP`, `BAPP`, `RAPP`).
    pub appmat: StateSystem,
}

/// The run cases of `reference/outputs/<case>/sys.txt`.
///
/// # Errors
/// A missing or damaged file (see [`parse_sys`]).
pub fn sys_dump(case: &str) -> Result<Vec<SystemMatrices>, DataError> {
    let path = outputs_dir().join(case).join("sys.txt");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| DataError(format!("{}: {e}", path.display())))?;
    parse_sys(&text).map_err(|e| DataError(format!("{}: {e}", path.display())))
}

/// One expected row: its key, its index (if it has one) and its number
/// of values.
type Expect = (&'static str, Option<usize>, usize);

/// The rows of one run case after its `SYS` line, in order.
fn expected_rows(nsys: usize, ncontrol: usize) -> Vec<Expect> {
    let mut e: Vec<Expect> = vec![
        ("STATE", None, 8),
        ("REF", None, 7),
        ("DELCON", None, ncontrol),
        ("PARVAL", None, PARVAL_COUNT),
    ];
    e.extend((1..=3).map(|k| ("AMASS", Some(k), 3)));
    e.extend((1..=3).map(|k| ("AINER", Some(k), 3)));
    e.push(("FTOT", None, 6));
    e.extend((1..=6).map(|k| ("FTOTU", Some(k), 6)));
    e.extend((1..=ncontrol).map(|k| ("FTOTD", Some(k), 6)));
    for keys in [["ASYS", "BSYS", "RSYS"], ["AAPP", "BAPP", "RAPP"]] {
        for i in 1..=nsys {
            e.push((keys[0], Some(i), nsys));
            e.push((keys[1], Some(i), ncontrol));
            e.push((keys[2], Some(i), 1));
        }
    }
    e
}

/// AVL 3.52's number of run-case parameters (`IPTOT`).
const PARVAL_COUNT: usize = 30;

/// Store one row's values.
fn store(cur: &mut SystemMatrices, key: &str, idx: Option<usize>, v: Vec<f64>) {
    let st = &mut cur.state;
    let i = idx.unwrap_or(1) - 1;
    let six = |v: &[f64]| -> [f64; 6] { v.try_into().unwrap() };
    let three = |v: &[f64]| -> [f64; 3] { v.try_into().unwrap() };
    match key {
        "STATE" => {
            st.alfa = v[0];
            st.beta = v[1];
            st.vinf = three(&v[2..5]);
            st.wrot = three(&v[5..8]);
        }
        "REF" => {
            st.refs = v[..4].try_into().unwrap();
            st.xyzref = three(&v[4..7]);
        }
        "DELCON" => st.delcon = v,
        "PARVAL" => st.parval = v,
        "AMASS" => st.amass[i] = three(&v),
        "AINER" => st.ainer[i] = three(&v),
        "FTOT" => st.ftot = six(&v),
        "FTOTU" => st.ftot_u[i] = six(&v),
        "FTOTD" => st.ftot_d.push(six(&v)),
        "ASYS" => cur.sysmat.a.push(v),
        "BSYS" => cur.sysmat.b.push(v),
        "RSYS" => cur.sysmat.r.push(v[0]),
        "AAPP" => cur.appmat.a.push(v),
        "BAPP" => cur.appmat.b.push(v),
        _ => cur.appmat.r.push(v[0]),
    }
}

/// Parse a system-matrix dump: `#` comment lines, then per run case (1, 2,
/// ... in order) a `SYS <run> <NSYS> <NCONTROL>` line followed by the
/// state rows `STATE`, `REF`, `DELCON`, `PARVAL`, `AMASS 1..3`,
/// `AINER 1..3`, `FTOT`, `FTOTU 1..6`, `FTOTD 1..NCONTROL` (T839), then
/// for each state i the rows `ASYS i`, `BSYS i`, `RSYS i`, then the same
/// with `AAPP`, `BAPP`, `RAPP`.
///
/// # Errors
/// The first line out of place, with its number and the row expected
/// there; a row with the wrong number of values; a value that is not a
/// number; a file without run cases or one that ends inside a run case.
pub fn parse_sys(text: &str) -> Result<Vec<SystemMatrices>, String> {
    let mut out: Vec<SystemMatrices> = Vec::new();
    let mut expect: Vec<Expect> = Vec::new();
    let mut next = 0;
    for (k, line) in text.lines().enumerate() {
        let n = k + 1;
        if line.starts_with('#') {
            continue;
        }
        let mut f = line.split_whitespace();
        let key = f.next().unwrap_or("");
        if next == expect.len() {
            if key != "SYS" {
                return Err(format!("line {n}: expected a SYS line, found {line:?}"));
            }
            let mut int = |what: &str| -> Result<usize, String> {
                let t = f.next().ok_or_else(|| format!("line {n}: no {what}"))?;
                t.parse().map_err(|_| format!("line {n}: bad {what} {t:?}"))
            };
            let (run, nsys, ncontrol) = (int("run case")?, int("NSYS")?, int("NCONTROL")?);
            if f.next().is_some() {
                return Err(format!("line {n}: SYS line has more than 3 numbers"));
            }
            if run != out.len() + 1 {
                return Err(format!(
                    "line {n}: run case {run} out of order (expected {})",
                    out.len() + 1
                ));
            }
            if nsys == 0 {
                return Err(format!("line {n}: NSYS is 0"));
            }
            out.push(SystemMatrices {
                run,
                nsys,
                ncontrol,
                state: SysState::default(),
                sysmat: StateSystem::default(),
                appmat: StateSystem::default(),
            });
            expect = expected_rows(nsys, ncontrol);
            next = 0;
            continue;
        }
        let (want, idx, count) = expect[next];
        let name = match idx {
            Some(i) => format!("{want} {i}"),
            None => want.to_string(),
        };
        let found_idx = match idx {
            Some(_) => f.next().and_then(|t| t.parse::<usize>().ok()),
            None => None,
        };
        if key != want || found_idx != idx {
            return Err(format!("line {n}: expected {name}, found {line:?}"));
        }
        let values = f
            .map(|t| {
                t.parse::<f64>()
                    .map_err(|_| format!("line {n}: bad number {t:?}"))
            })
            .collect::<Result<Vec<f64>, String>>()?;
        if values.len() != count {
            return Err(format!(
                "line {n}: {name} has {} values, expected {count}",
                values.len()
            ));
        }
        store(out.last_mut().unwrap(), want, idx, values);
        next += 1;
    }
    if next < expect.len() {
        let (want, idx, _) = expect[next];
        let name = match idx {
            Some(i) => format!("{want} {i}"),
            None => want.to_string(),
        };
        let run = out.last().map_or(0, |s| s.run);
        return Err(format!(
            "end of file inside run case {run} (expected {name})"
        ));
    }
    if out.is_empty() {
        return Err("no SYS lines".to_string());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::parse_sys;

    /// A valid dump with one run case of 2 states and 1 control.
    fn small() -> String {
        let mut s = String::from("# comment\nSYS 1 2 1\n");
        s += "STATE 1 2 3 4 5 6 7 8\nREF 1 12 1 15 0.25 0 0\nDELCON 0.5\n";
        s += &format!("PARVAL{}\n", " 0.125".repeat(30));
        for key in ["AMASS", "AINER"] {
            for k in 1..=3 {
                s += &format!("{key} {k} {k} 0 -1\n");
            }
        }
        s += "FTOT 1 2 3 4 5 6\n";
        for k in 1..=6 {
            s += &format!("FTOTU {k} {k} 0 0 0 0 -1\n");
        }
        s += "FTOTD 1 0 0 0.5 0 0 0\n";
        for (a, b, r) in [("ASYS", "BSYS", "RSYS"), ("AAPP", "BAPP", "RAPP")] {
            for i in 1..=2 {
                s += &format!("{a} {i} {i}.5 -2.0E+000\n{b} {i} 3\n{r} {i} 0.25\n");
            }
        }
        s
    }

    #[test]
    fn reads_a_small_dump() {
        let d = parse_sys(&small()).unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!((d[0].run, d[0].nsys, d[0].ncontrol), (1, 2, 1));
        let st = &d[0].state;
        assert_eq!((st.alfa, st.beta), (1.0, 2.0));
        assert_eq!((st.vinf, st.wrot), ([3.0, 4.0, 5.0], [6.0, 7.0, 8.0]));
        assert_eq!(
            (st.refs, st.xyzref),
            ([1.0, 12.0, 1.0, 15.0], [0.25, 0.0, 0.0])
        );
        assert_eq!(st.delcon, vec![0.5]);
        assert_eq!(st.parval, vec![0.125; 30]);
        assert_eq!(st.amass[2], [3.0, 0.0, -1.0]);
        assert_eq!(st.ainer[0], [1.0, 0.0, -1.0]);
        assert_eq!(st.ftot, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(st.ftot_u[5], [6.0, 0.0, 0.0, 0.0, 0.0, -1.0]);
        assert_eq!(st.ftot_d, vec![[0.0, 0.0, 0.5, 0.0, 0.0, 0.0]]);
        assert_eq!(d[0].sysmat.a, vec![vec![1.5, -2.0], vec![2.5, -2.0]]);
        assert_eq!(d[0].appmat.b, vec![vec![3.0], vec![3.0]]);
        assert_eq!(d[0].appmat.r, vec![0.25, 0.25]);
    }

    #[test]
    fn exact_errors() {
        let s = small();
        let cases: Vec<(String, &str)> = vec![
            (String::new(), "no SYS lines"),
            ("# only\n".into(), "no SYS lines"),
            (
                "ASYS 1 1\n".into(),
                "line 1: expected a SYS line, found \"ASYS 1 1\"",
            ),
            ("SYS 1 2\n".into(), "line 1: no NCONTROL"),
            ("SYS x 2 1\n".into(), "line 1: bad run case \"x\""),
            (
                "SYS 1 2 1 4\n".into(),
                "line 1: SYS line has more than 3 numbers",
            ),
            (
                "SYS 1 2 1\n".into(),
                "end of file inside run case 1 (expected STATE)",
            ),
            (
                "SYS 2 2 1\n".into(),
                "line 1: run case 2 out of order (expected 1)",
            ),
            ("SYS 1 0 1\n".into(), "line 1: NSYS is 0"),
            (
                s.replace("STATE 1 2 3 4 5 6 7 8", "STATE 1 2 3 4 5 6 7"),
                "line 3: STATE has 7 values, expected 8",
            ),
            (
                s.replace("DELCON 0.5", "DELCON"),
                "line 5: DELCON has 0 values, expected 1",
            ),
            (
                s.replace(" 0.125\n", "\n"),
                "line 6: PARVAL has 29 values, expected 30",
            ),
            (
                s.replace("AMASS 2 2", "AMASS 3 2"),
                "line 8: expected AMASS 2, found \"AMASS 3 2 0 -1\"",
            ),
            (
                s.replace("FTOTD 1 0 0 0.5", "FTOTU 1 0 0 0.5"),
                "line 20: expected FTOTD 1, found \"FTOTU 1 0 0 0.5 0 0 0\"",
            ),
            (
                s.replace("BSYS 1 3", "BSYS 1 3 4"),
                "line 22: BSYS 1 has 2 values, expected 1",
            ),
            (
                s.replace("ASYS 2 2.5", "ASYS 2 2.x"),
                "line 24: bad number \"2.x\"",
            ),
            (
                s.replace("RSYS 1", "RSYS 2"),
                "line 23: expected RSYS 1, found \"RSYS 2 0.25\"",
            ),
            (
                s.replace("AAPP 1", "ASYS 1"),
                "line 27: expected AAPP 1, found \"ASYS 1 1.5 -2.0E+000\"",
            ),
            (
                s.lines().take(25).map(|l| format!("{l}\n")).collect(),
                "end of file inside run case 1 (expected RSYS 2)",
            ),
            (
                s.clone() + "SYS 3 2 1\n",
                "line 33: run case 3 out of order (expected 2)",
            ),
            (s.clone() + "\n", "line 33: expected a SYS line, found \"\""),
        ];
        for (text, want) in cases {
            assert_eq!(parse_sys(&text).unwrap_err(), want, "{text}");
        }
    }
}
