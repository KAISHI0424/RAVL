//! Parser for the solver dumps `reference/outputs/<case>/solver.txt`
//! (written by `tools/gen_solver_dumps.sh` with the driver
//! `tools/solverdump/solverdump.f`, T077): AVL 3.52's normalwash AIC matrix
//! as `SETUP` assembles it (before `LUDCMP`) and the unit-solution
//! circulations of `GUCALC`, with 17 significant digits.
//!
//! Format, one row per line (all indices 1-based, as in AVL):
//!
//! ```text
//! # comment lines
//! SOLVER <ERROR 0/1> <NVOR> <NBODY> <NROWS> <NCONTROL> <MACH> <BETM> <XYZREF(3)>
//! LVNC <i> <T/F>                  (every vortex)
//! AICS <i> <sum_j AICN(i,j)> <AICN(i,i)>   (every row, summed in j order)
//! AIC <i> <j> <AICN(i,j)>         (every column of the sampled rows)
//! GAM <i> <GAM_U_0(i,1..6)>       (every vortex)
//! GAMD <n> <i> <GAM_U_D(i,1..6,n)> (every control n, every vortex; T080)
//! STATE <ALFA> <BETA> <VINF(3)> <WROT(3)>    (GAMSUM's flight state, T081)
//! DELCON <n> <DELCON(n)>          (every control)
//! GAMS <i> <GAM(i)> <GAM_U(i,1..6)>         (every vortex)
//! GAMSD <n> <i> <GAM_D(i,n)>      (every control, every vortex)
//! SRC <l> <SRC(l)> <DBL(1:3,l)>   (every body node slot)
//! ```
//!
//! The sampled rows are [`solver_rows`]. Other lines are AVL's own messages,
//! kept as text. The parser is strict: every row has its exact field count,
//! rows come in the order above, numbered in order, with the counts the
//! SOLVER line gives.

use crate::DataError;
use crate::geom::Fields;

/// The samples that have a solver dump: Mach 0 without and with a body
/// (`vanilla`, `plane`, `bd`), and Mach 0.78 with surfaces that shed no wake
/// (`b737`).
pub const SOLVER_CASES: [&str; 4] = ["vanilla", "plane", "bd", "b737"];

/// The flight state of a solver dump's GAMSUM rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlightState {
    /// `ALFA`, radians.
    pub alpha: f64,
    /// `BETA`, radians.
    pub beta: f64,
    /// `VINF`.
    pub vinf: [f64; 3],
    /// `WROT`.
    pub wrot: [f64; 3],
}

/// One solver dump.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SolverDump {
    /// Vortex count (`NVOR`): the AIC matrix is `nvor` by `nvor`.
    pub nvor: usize,
    /// Body count (`NBODY`).
    pub nbody: usize,
    /// Control variable count (`NCONTROL`).
    pub ncontrol: usize,
    /// Mach number (`MACH`, the file's `MACH0`).
    pub mach: f64,
    /// Prandtl-Glauert factor `BETM = sqrt(1 - MACH^2)`.
    pub betm: f64,
    /// Moment reference point (`XYZREF`, the file's `XYZREF0`).
    pub xyzref: [f64; 3],
    /// `LVNC(i)`: true if control point `i` has a V.n equation, false for
    /// the trailing-edge row of a strip on a surface that sheds no wake.
    pub lvnc: Vec<bool>,
    /// Each row's sum `AICN(i,1) + ... + AICN(i,NVOR)`, added in order.
    pub row_sums: Vec<f64>,
    /// The diagonal `AICN(i,i)`.
    pub diagonal: Vec<f64>,
    /// The sampled rows: (row, its `nvor` values), rows in [`solver_rows`]
    /// order (1-based).
    pub rows: Vec<(usize, Vec<f64>)>,
    /// `GAM_U_0(i, 1..6)`: circulations for unit u, v, w and unit p, q, r.
    pub gam: Vec<[f64; 6]>,
    /// `GAM_U_D(i, 1..6, n)`: `gam_d[n][i]`, the unit solutions' derivatives
    /// with respect to control variable `n` (0-based here).
    pub gam_d: Vec<Vec<[f64; 6]>>,
    /// GAMSUM's flight state: alpha, beta (radians), `VINF`, `WROT`.
    pub state: Option<FlightState>,
    /// `DELCON(n)` at that state.
    pub delcon: Vec<f64>,
    /// `GAM(i)` and `GAM_U(i, 1..6)` at that state.
    pub gam_state: Vec<(f64, [f64; 6])>,
    /// `GAM_D(i, n)` at that state: `gam_d_state[n][i]`.
    pub gam_d_state: Vec<Vec<f64>>,
    /// `SRC(l)` and `DBL(1:3, l)` of every body node slot at that state.
    pub src: Vec<(f64, [f64; 3])>,
    /// AVL's own messages.
    pub messages: Vec<String>,
}

/// The rows a dump prints in full (1-based): all rows when `nvor <= 100`,
/// else rows 1, 1 + K, 1 + 2K, ... and `nvor`, with K = (nvor + 39) / 40.
pub fn solver_rows(nvor: usize) -> Vec<usize> {
    // (NVOR + 39) / 40 in the Fortran.
    let k = nvor.div_ceil(40);
    (1..=nvor)
        .filter(|&i| nvor <= 100 || (i - 1) % k == 0 || i == nvor)
        .collect()
}

/// Load `reference/outputs/<case>/solver.txt`.
pub fn reference_solver(case: &str) -> Result<SolverDump, DataError> {
    let path = crate::outputs_dir().join(case).join("solver.txt");
    let bytes = std::fs::read(&path).map_err(|e| DataError(format!("{}: {e}", path.display())))?;
    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    parse_solver(&text).map_err(|e| DataError(format!("{}: {}", path.display(), e.0)))
}

const KEYS: [&str; 11] = [
    "SOLVER", "LVNC", "AICS", "AIC", "GAM", "GAMD", "STATE", "DELCON", "GAMS", "GAMSD", "SRC",
];

/// Parse a solver dump (see the module docs). A dump of a file AVL stopped
/// on (`SOLVER 1`) is an error.
pub fn parse_solver(text: &str) -> Result<SolverDump, DataError> {
    let mut d = SolverDump::default();
    let mut header = false;
    let mut nrows = 0;
    let mut want_rows: Vec<usize> = Vec::new();
    // Index into want_rows and the next column of the row being read.
    let (mut row, mut col) = (0, 0);
    for (k, raw) in text.lines().enumerate() {
        let line = k + 1;
        if raw.starts_with('#') {
            continue;
        }
        let (key, rest) = raw.split_once(' ').unwrap_or((raw, ""));
        if !KEYS.contains(&key) {
            d.messages.push(raw.to_string());
            continue;
        }
        let mut f = Fields {
            line,
            key,
            rest: rest.split_whitespace(),
        };
        if key == "SOLVER" {
            if header {
                return Err(f.err("a second SOLVER row"));
            }
            match f.word()? {
                "0" => {}
                "1" => return Err(f.err("AVL stopped on the file")),
                w => return Err(f.err(&format!("error flag '{w}'"))),
            }
            d.nvor = f.int()?;
            d.nbody = f.int()?;
            nrows = f.int()?;
            d.ncontrol = f.int()?;
            d.mach = f.real()?;
            d.betm = f.real()?;
            d.xyzref = f.vec3()?;
            f.end()?;
            want_rows = solver_rows(d.nvor);
            if nrows != want_rows.len() {
                return Err(DataError(format!(
                    "line {line}: SOLVER row: {nrows} rows, expected {}",
                    want_rows.len()
                )));
            }
            header = true;
            continue;
        }
        if !header {
            return Err(f.err("before the SOLVER row"));
        }
        let n = d.nvor;
        // Rows come in key order: LVNC, AICS, AIC, GAM.
        let order = |done: bool, what: &str| -> Result<(), DataError> {
            if done {
                Ok(())
            } else {
                Err(DataError(format!("line {line}: {key} row before {what}")))
            }
        };
        match key {
            "LVNC" => {
                if !d.row_sums.is_empty() {
                    return Err(f.err("after the AICS rows"));
                }
                if d.lvnc.len() == n {
                    return Err(f.err(&format!("more than {n} rows")));
                }
                f.index(d.lvnc.len() + 1)?;
                d.lvnc.push(f.flag()?);
            }
            "AICS" => {
                order(d.lvnc.len() == n, "every LVNC row")?;
                if !d.rows.is_empty() {
                    return Err(f.err("after the AIC rows"));
                }
                if d.row_sums.len() == n {
                    return Err(f.err(&format!("more than {n} rows")));
                }
                f.index(d.row_sums.len() + 1)?;
                d.row_sums.push(f.real()?);
                d.diagonal.push(f.real()?);
            }
            "AIC" => {
                order(d.row_sums.len() == n, "every AICS row")?;
                if !d.gam.is_empty() {
                    return Err(f.err("after the GAM rows"));
                }
                let Some(&want) = want_rows.get(row) else {
                    return Err(f.err(&format!("more than {nrows} sampled rows")));
                };
                let i = f.int()?;
                if i != want {
                    return Err(f.err(&format!("row {i}, expected {want}")));
                }
                f.index(col + 1)?;
                if col == 0 {
                    d.rows.push((i, Vec::with_capacity(n)));
                }
                d.rows.last_mut().unwrap().1.push(f.real()?);
                col += 1;
                if col == n {
                    (row, col) = (row + 1, 0);
                }
            }
            "STATE" => {
                let c = d.ncontrol;
                order(
                    d.gam_d.iter().map(Vec::len).sum::<usize>() == c * n,
                    "every GAMD row",
                )?;
                if d.state.is_some() {
                    return Err(f.err("a second STATE row"));
                }
                d.state = Some(FlightState {
                    alpha: f.real()?,
                    beta: f.real()?,
                    vinf: f.vec3()?,
                    wrot: f.vec3()?,
                });
            }
            "DELCON" => {
                order(d.state.is_some(), "the STATE row")?;
                if !d.gam_state.is_empty() || d.delcon.len() == d.ncontrol {
                    return Err(f.err("out of place"));
                }
                f.index(d.delcon.len() + 1)?;
                d.delcon.push(f.real()?);
            }
            "GAMS" => {
                order(
                    d.state.is_some() && d.delcon.len() == d.ncontrol,
                    "every DELCON row",
                )?;
                if !d.gam_d_state.is_empty() || d.gam_state.len() == n {
                    return Err(f.err("out of place"));
                }
                f.index(d.gam_state.len() + 1)?;
                let g = f.real()?;
                let mut u = [0.0; 6];
                for v in &mut u {
                    *v = f.real()?;
                }
                d.gam_state.push((g, u));
            }
            "GAMSD" => {
                order(d.gam_state.len() == n, "every GAMS row")?;
                if !d.src.is_empty() {
                    return Err(f.err("out of place"));
                }
                let c = f.int()?;
                let (want_c, want_i) = match d.gam_d_state.last() {
                    Some(v) if v.len() < n => (d.gam_d_state.len(), v.len() + 1),
                    _ => (d.gam_d_state.len() + 1, 1),
                };
                if c != want_c || c > d.ncontrol {
                    return Err(f.err(&format!("control {c}, expected {want_c}")));
                }
                f.index(want_i)?;
                if want_i == 1 {
                    d.gam_d_state.push(Vec::with_capacity(n));
                }
                d.gam_d_state.last_mut().unwrap().push(f.real()?);
            }
            "SRC" => {
                order(
                    d.gam_state.len() == n
                        && d.gam_d_state.iter().map(Vec::len).sum::<usize>() == d.ncontrol * n,
                    "every GAMSD row",
                )?;
                f.index(d.src.len() + 1)?;
                let v = f.real()?;
                d.src.push((v, f.vec3()?));
            }
            "GAMD" => {
                order(d.gam.len() == n, "every GAM row")?;
                if d.state.is_some() {
                    return Err(f.err("after the STATE row"));
                }
                let c = f.int()?;
                // Controls 1..NCONTROL in order, each with vortices 1..NVOR.
                let (want_c, want_i) = match d.gam_d.last() {
                    Some(v) if v.len() < n => (d.gam_d.len(), v.len() + 1),
                    _ => (d.gam_d.len() + 1, 1),
                };
                if c != want_c || c > d.ncontrol {
                    return Err(f.err(&format!("control {c}, expected {want_c}")));
                }
                f.index(want_i)?;
                if want_i == 1 {
                    d.gam_d.push(Vec::with_capacity(n));
                }
                let mut g = [0.0; 6];
                for v in &mut g {
                    *v = f.real()?;
                }
                d.gam_d.last_mut().unwrap().push(g);
            }
            _ => {
                order(row == nrows && col == 0, "every AIC row")?;
                if !d.gam_d.is_empty() {
                    return Err(f.err("after the GAMD rows"));
                }
                if d.gam.len() == n {
                    return Err(f.err(&format!("more than {n} rows")));
                }
                f.index(d.gam.len() + 1)?;
                let mut g = [0.0; 6];
                for v in &mut g {
                    *v = f.real()?;
                }
                d.gam.push(g);
            }
        }
        f.end()?;
    }
    if !header {
        return Err(DataError("no SOLVER row".into()));
    }
    if d.gam.len() != d.nvor {
        return Err(DataError(format!(
            "{} GAM rows, expected {}",
            d.gam.len(),
            d.nvor
        )));
    }
    if d.state.is_some() && d.gam_state.len() != d.nvor {
        return Err(DataError(format!(
            "{} GAMS rows, expected {}",
            d.gam_state.len(),
            d.nvor
        )));
    }
    let gamd = d.gam_d.iter().map(Vec::len).sum::<usize>();
    if gamd != d.ncontrol * d.nvor {
        return Err(DataError(format!(
            "{gamd} GAMD rows, expected {}",
            d.ncontrol * d.nvor
        )));
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "1.0000000000000000E+000";
    const TWO: &str = "2.0000000000000000E+000";

    /// A valid two-vortex dump.
    fn dump() -> String {
        let z = "0.0000000000000000E+000";
        let mut t = format!("# c\n message\nSOLVER 0 2 0 2 1 {z} {ONE} {z} {z} {z}\n");
        t += "LVNC 1 T\nLVNC 2 F\n";
        t += &format!("AICS 1 {TWO} {ONE}\nAICS 2 {TWO} {ONE}\n");
        for (i, j) in [(1, 1), (1, 2), (2, 1), (2, 2)] {
            t += &format!("AIC {i} {j} {ONE}\n");
        }
        for i in 1..=2 {
            t += &format!("GAM {i} {ONE} {ONE} {ONE} {ONE} {ONE} {TWO}\n");
        }
        for i in 1..=2 {
            t += &format!("GAMD 1 {i} {TWO} {ONE} {ONE} {ONE} {ONE} {ONE}\n");
        }
        t
    }

    fn err(text: &str) -> String {
        parse_solver(text).unwrap_err().0
    }

    #[test]
    fn a_valid_dump() {
        let d = parse_solver(&dump()).unwrap();
        assert_eq!((d.nvor, d.nbody, d.mach, d.betm), (2, 0, 0.0, 1.0));
        assert_eq!(d.lvnc, [true, false]);
        assert_eq!(d.row_sums, [2.0, 2.0]);
        assert_eq!(d.rows, [(1, vec![1.0, 1.0]), (2, vec![1.0, 1.0])]);
        assert_eq!(d.gam[1][5], 2.0);
        assert_eq!((d.ncontrol, d.gam_d.len(), d.gam_d[0][1][0]), (1, 1, 2.0));
        assert_eq!(d.messages, [" message"]);
    }

    #[test]
    fn sampled_rows() {
        assert_eq!(solver_rows(3), [1, 2, 3]);
        assert_eq!(solver_rows(100).len(), 100);
        // 101 rows: K = 3, rows 1, 4, ..., 100, then 101.
        let r = solver_rows(101);
        assert_eq!((r[0], r[1], r[33], r[34], r.len()), (1, 4, 100, 101, 35));
        let r = solver_rows(294);
        assert_eq!((r[1], *r.last().unwrap(), r.len()), (9, 294, 38));
        assert_eq!(solver_rows(484).len(), 39);
        assert_eq!(solver_rows(1505).len(), 41);
    }

    #[test]
    fn exact_errors() {
        let d = dump();
        let cases: Vec<(String, &str)> = vec![
            (
                d.replace("SOLVER 0", "SOLVER 1"),
                "line 3: SOLVER row: AVL stopped on the file",
            ),
            (
                d.replace("SOLVER 0", "SOLVER 2"),
                "line 3: SOLVER row: error flag '2'",
            ),
            (
                d.replace("SOLVER 0 2 0 2", "SOLVER 0 2 0 3"),
                "line 3: SOLVER row: 3 rows, expected 2",
            ),
            (
                d.replace("GAMD 1 2", "GAMD 2 1"),
                "line 15: GAMD row: control 2, expected 1",
            ),
            (
                d.replace("GAMD 1 2", "GAMD 1 1"),
                "line 15: GAMD row: number 1, expected 2",
            ),
            (
                d.replace("SOLVER 0 2 0 2 1", "SOLVER 0 2 0 2 2"),
                "2 GAMD rows, expected 4",
            ),
            (
                d.clone() + "GAMD 2 1\n",
                "line 16: GAMD row: control 2, expected 2",
            ),
            (
                d.clone() + &format!("GAM 3 {ONE}\n"),
                "line 16: GAM row: after the GAMD rows",
            ),
            (
                d.replace("LVNC 2 F", "LVNC 3 F"),
                "line 5: LVNC row: number 3, expected 2",
            ),
            (
                d.replace("LVNC 2 F", "LVNC 2 X"),
                "line 5: LVNC row: 'X' is not T or F",
            ),
            (
                d.replace("LVNC 2 F\n", ""),
                "line 5: AICS row before every LVNC row",
            ),
            (
                d.replace("AICS 2 ", "AICS 3 "),
                "line 7: AICS row: number 3, expected 2",
            ),
            (
                d.replace(&format!("AICS 1 {TWO} {ONE}"), &format!("AICS 1 {TWO}")),
                "line 6: AICS row: too few fields",
            ),
            (
                d.replace("AIC 2 1", "AIC 3 1"),
                "line 10: AIC row: row 3, expected 2",
            ),
            (
                d.replace("AIC 1 2", "AIC 1 3"),
                "line 9: AIC row: number 3, expected 2",
            ),
            (
                d.replace(&format!("AIC 2 2 {ONE}\n"), ""),
                "line 11: GAM row before every AIC row",
            ),
            (
                d.replace(&format!("GAM 2 {ONE}"), "GAM 2 1.0"),
                "line 13: GAM row: '1.0' is not an ES25.16E3 number",
            ),
            (
                d.replace(&format!("{TWO}\nGAM 2"), &format!("{TWO} {ONE}\nGAM 2")),
                "line 12: GAM row: extra field '1.0000000000000000E+000'",
            ),
            (
                d.replace("GAM 2", "GAM 1"),
                "line 13: GAM row: number 1, expected 2",
            ),
            (
                d.clone() + "LVNC 3 T\n",
                "line 16: LVNC row: after the AICS rows",
            ),
            (
                d.clone() + &format!("AIC 1 1 {ONE}\n"),
                "line 16: AIC row: after the GAM rows",
            ),
            (
                d.clone() + "SOLVER 0\n",
                "line 16: SOLVER row: a second SOLVER row",
            ),
            (
                d[..d.find("GAM 2").unwrap()].to_string(),
                "1 GAM rows, expected 2",
            ),
            (
                "LVNC 1 T\n".to_string(),
                "line 1: LVNC row: before the SOLVER row",
            ),
            (" only messages\n".to_string(), "no SOLVER row"),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }

    fn with_state() -> String {
        let z = "0.0000000000000000E+000";
        let mut t = dump();
        t += &format!("STATE {z} {z} {ONE} {z} {z} {z} {z} {z}\n");
        t += &format!("DELCON 1 {TWO}\n");
        for i in 1..=2 {
            t += &format!("GAMS {i} {TWO} {ONE} {ONE} {ONE} {ONE} {ONE} {ONE}\n");
        }
        for i in 1..=2 {
            t += &format!("GAMSD 1 {i} {ONE}\n");
        }
        t += &format!("SRC 1 {ONE} {z} {z} {TWO}\n");
        t
    }

    #[test]
    fn a_flight_state() {
        let d = parse_solver(&with_state()).unwrap();
        let st = d.state.unwrap();
        assert_eq!((st.vinf, st.wrot), ([1.0, 0.0, 0.0], [0.0; 3]));
        assert_eq!(d.delcon, [2.0]);
        assert_eq!(d.gam_state[1], (2.0, [1.0; 6]));
        assert_eq!(d.gam_d_state, [vec![1.0, 1.0]]);
        assert_eq!(d.src, [(1.0, [0.0, 0.0, 2.0])]);
        let t = with_state();
        let cases: Vec<(String, &str)> = vec![
            (
                t.replace(&format!("DELCON 1 {TWO}\n"), ""),
                "line 17: GAMS row before every DELCON row",
            ),
            (
                t.replace("GAMSD 1 2", "GAMSD 1 3"),
                "line 21: GAMSD row: number 3, expected 2",
            ),
            (
                t.replace(&format!("GAMSD 1 2 {ONE}\n"), ""),
                "line 21: SRC row before every GAMSD row",
            ),
            (
                t.replace("GAMS 2 ", "GAMS 3 "),
                "line 19: GAMS row: number 3, expected 2",
            ),
            (
                t.clone() + "SRC 3 1\n",
                "line 23: SRC row: number 3, expected 2",
            ),
            (
                t[..t.find("GAMS 2").unwrap()].to_string(),
                "1 GAMS rows, expected 2",
            ),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }
}
