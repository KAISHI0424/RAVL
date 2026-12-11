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

/// The matrices of one run case.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemMatrices {
    /// The run case, from 1.
    pub run: usize,
    /// `NSYS`, the number of states (12).
    pub nsys: usize,
    /// `NCONTROL`.
    pub ncontrol: usize,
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

/// The row keys of one run case, in order: `SYSMAT`'s, then `APPMAT`'s.
const KEYS: [[&str; 3]; 2] = [["ASYS", "BSYS", "RSYS"], ["AAPP", "BAPP", "RAPP"]];

/// Parse a system-matrix dump: `#` comment lines, then per run case (1, 2,
/// ... in order) a `SYS <run> <NSYS> <NCONTROL>` line followed by, for each
/// state i, the rows `ASYS i`, `BSYS i`, `RSYS i`, then the same with
/// `AAPP`, `BAPP`, `RAPP`.
///
/// # Errors
/// The first line out of place, with its number and the row expected
/// there; a row with the wrong number of values; a value that is not a
/// number; a file without run cases or one that ends inside a run case.
pub fn parse_sys(text: &str) -> Result<Vec<SystemMatrices>, String> {
    let mut out: Vec<SystemMatrices> = Vec::new();
    // The rows still expected for the current run case, in order.
    let mut expect: Vec<(usize, usize, usize)> = Vec::new();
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
                sysmat: StateSystem::default(),
                appmat: StateSystem::default(),
            });
            expect = (0..2)
                .flat_map(|m| (1..=nsys).flat_map(move |i| (0..3).map(move |c| (m, i, c))))
                .collect();
            next = 0;
            continue;
        }
        let (m, i, c) = expect[next];
        let want = KEYS[m][c];
        let row: Option<usize> = f.next().and_then(|t| t.parse().ok());
        if key != want || row != Some(i) {
            return Err(format!("line {n}: expected {want} {i}, found {line:?}"));
        }
        let values = f
            .map(|t| {
                t.parse::<f64>()
                    .map_err(|_| format!("line {n}: bad number {t:?}"))
            })
            .collect::<Result<Vec<f64>, String>>()?;
        let cur = out.last_mut().unwrap();
        let count = [cur.nsys, cur.ncontrol, 1][c];
        if values.len() != count {
            return Err(format!(
                "line {n}: {want} {i} has {} values, expected {count}",
                values.len()
            ));
        }
        let s = if m == 0 {
            &mut cur.sysmat
        } else {
            &mut cur.appmat
        };
        match c {
            0 => s.a.push(values),
            1 => s.b.push(values),
            _ => s.r.push(values[0]),
        }
        next += 1;
    }
    if next < expect.len() {
        let (m, i, c) = expect[next];
        let run = out.last().map_or(0, |s| s.run);
        return Err(format!(
            "end of file inside run case {run} (expected {} {i})",
            KEYS[m][c]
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
                "SYS 2 2 1\n".into(),
                "line 1: run case 2 out of order (expected 1)",
            ),
            ("SYS 1 0 1\n".into(), "line 1: NSYS is 0"),
            (
                s.replace("BSYS 1 3", "BSYS 1 3 4"),
                "line 4: BSYS 1 has 2 values, expected 1",
            ),
            (
                s.replace("ASYS 2 2.5", "ASYS 2 2.x"),
                "line 6: bad number \"2.x\"",
            ),
            (
                s.replace("RSYS 1", "RSYS 2"),
                "line 5: expected RSYS 1, found \"RSYS 2 0.25\"",
            ),
            (
                s.replace("AAPP 1", "ASYS 1"),
                "line 9: expected AAPP 1, found \"ASYS 1 1.5 -2.0E+000\"",
            ),
            (
                s.lines().take(7).map(|l| format!("{l}\n")).collect(),
                "end of file inside run case 1 (expected RSYS 2)",
            ),
            (
                s.clone() + "SYS 3 2 1\n",
                "line 15: run case 3 out of order (expected 2)",
            ),
            (s.clone() + "\n", "line 15: expected a SYS line, found \"\""),
        ];
        for (text, want) in cases {
            assert_eq!(parse_sys(&text).unwrap_err(), want, "{text}");
        }
    }
}
