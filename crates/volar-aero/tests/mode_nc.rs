//! T922: MODE's `N` and `C` in `mode_session` with OPER's solver, against
//! recorded AVL sessions (`tests/data/modenc`, see its README): plane `N`
//! then `C`, plane `S` then `N` and `C` (T1185), supra `N` on all run
//! cases then on case 2. The text equals
//! AVL's outside the eigenvector lines, apart from round-off numbers
//! (EXEC's steps); eigenvalue lines to their printed digits; each mode's
//! printed eigenvector equals AVL's after one complex scale per mode, to
//! the printed digits plus 2e-4 of its largest component (EISPACK leaves
//! AVL's vectors unscaled, as in T848). T1018: the modes come in AVL's
//! order (EISPACK RG's), mode `k` against AVL's mode `k`, except in three
//! listings each of bd2 and bdc where two real eigenvalues swap places.

mod common;

use volar_aero::oper::{OperContext, oper_session};
use volar_aero::operx::OperSolver;
use volar_dyn::eigen::Mode;
use volar_dyn::modemenu::{ModeContext, ModeSession, ModeSolver, mode_session};
use volar_dyn::sysmat::je;
use volar_io::case::RunFile;
use volar_io::run::read::RunTables;
use volar_io::run::tables::UnitNames;
use volar_testdata::workspace_root;

/// The states of the four vector lines, three per line, as `EIGLST`
/// prints them.
const ROWS: [[usize; 3]; 4] = [
    [je::U, je::V, je::X],
    [je::W, je::P, je::Y],
    [je::Q, je::R, je::Z],
    [je::TH, je::PH, je::PS],
];

/// Half a unit of the last digit of a printed number (`0.1234`,
/// `-0.249252`, `0.1535E-15`, `-25.62`).
fn half_unit(x: &str) -> f64 {
    0.5 * common::last_digit(x)
}

fn numbers(line: &str) -> Vec<(f64, &str)> {
    line.split_whitespace()
        .filter_map(|t| t.parse::<f64>().ok().map(|v| (v, t)))
        .collect()
}

/// The text with each mode's eigenvalue line and four vector lines
/// replaced by a marker, and those lines per mode.
fn split_modes(text: &str) -> (String, Vec<Vec<String>>) {
    let mut masked = String::new();
    let mut modes = Vec::new();
    let mut left = 0;
    for l in text.split_inclusive('\n') {
        if l.starts_with("  mode") {
            modes.push(vec![l.trim_end().to_string()]);
            masked.push_str("[mode]\n");
            left = 4;
        } else if left > 0 {
            modes.last_mut().unwrap().push(l.trim_end().to_string());
            masked.push_str("[vector]\n");
            left -= 1;
        } else {
            masked.push_str(l);
        }
    }
    (masked, modes)
}

/// The eigenvalue an `EIGLST` mode line prints, with its printed tokens.
fn eigenvalue(line: &str) -> [(f64, &str); 2] {
    let n = numbers(&line[9..]);
    assert_eq!(n.len(), 2, "{line}");
    [n[0], n[1]]
}

/// One AVL mode (its eigenvalue line and four vector lines) against
/// VOLAR's mode of the same listing whose eigenvalue is nearest: the
/// eigenvalue to AVL's printed digits, the vector after one complex scale
/// to the printed digits plus 2e-4 of its largest component. Returns the
/// worst vector gap past the printed digits, over the largest component.
fn check_mode(what: &str, avl: &[String], ours: &[Mode]) -> (f64, usize) {
    let [(re, tre), (im, tim)] = eigenvalue(&avl[0]);
    let d = |m: &Mode| (m.value.re - re).hypot(m.value.im - im);
    let index = (0..ours.len())
        .min_by(|&a, &b| d(&ours[a]).total_cmp(&d(&ours[b])))
        .unwrap();
    let mode = &ours[index];
    assert!(
        (mode.value.re - re).abs() <= 1.0001 * half_unit(tre)
            && (mode.value.im - im).abs() <= 1.0001 * half_unit(tim),
        "{what}: {} vs {:?}",
        avl[0],
        mode.value
    );
    let mut printed = Vec::new();
    for (row, line) in ROWS.iter().zip(&avl[1..]) {
        let n = numbers(line);
        assert_eq!(n.len(), 6, "{what}: {line}");
        for (k, &state) in row.iter().enumerate() {
            printed.push((state, n[2 * k], n[2 * k + 1]));
        }
    }
    let big = printed
        .iter()
        .max_by(|p, q| p.1.0.hypot(p.2.0).total_cmp(&q.1.0.hypot(q.2.0)))
        .unwrap();
    let largest = big.1.0.hypot(big.2.0);
    let v = mode.vector[big.0];
    let d = v.re * v.re + v.im * v.im;
    // c = AVL / ours at the largest component.
    let (cr, ci) = (
        (big.1.0 * v.re + big.2.0 * v.im) / d,
        (big.2.0 * v.re - big.1.0 * v.im) / d,
    );
    let mut worst = 0.0f64;
    for (state, (pr, tr), (pi, ti)) in &printed {
        let w = mode.vector[*state];
        let (sr, si) = (cr * w.re - ci * w.im, cr * w.im + ci * w.re);
        let (gr, gi) = (
            (sr - pr).abs() - half_unit(tr),
            (si - pi).abs() - half_unit(ti),
        );
        assert!(
            gr <= 2e-4 * largest && gi <= 2e-4 * largest,
            "{what} state {state}: AVL {pr} {pi}, VOLAR {sr} {si}"
        );
        worst = worst.max(gr.max(gi) / largest);
    }
    (worst, index)
}

/// OPER's solver, keeping the modes of every `N` and `C` in order.
#[derive(Debug)]
struct Recorder {
    inner: OperSolver,
    modes: Vec<Vec<Mode>>,
}

impl ModeSolver for Recorder {
    fn n_variables(&self) -> usize {
        self.inner.n_variables()
    }

    fn eigenmodes(
        &mut self,
        tables: &mut RunTables,
        ir: usize,
        approximate: bool,
        out: &mut String,
    ) -> Result<Vec<Mode>, String> {
        let m = self.inner.eigenmodes(tables, ir, approximate, out)?;
        self.modes.push(m.clone());
        Ok(m)
    }

    fn system_text(
        &mut self,
        tables: &mut RunTables,
        ir: usize,
        approximate: bool,
        out: &mut String,
    ) -> Result<String, String> {
        self.inner.system_text(tables, ir, approximate, out)
    }
}

fn replay(name: &str, keys: &str) -> (String, ModeSession, Vec<Vec<Mode>>) {
    let dir = workspace_root().join("tests/data/modenc");
    let keys = std::fs::read_to_string(dir.join(keys)).unwrap();
    let (case, mesh) = common::load_case(name);
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("{name} has a .run file");
    };
    let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
    let mut solver = Recorder {
        inner: OperSolver::new(case, mesh),
        modes: Vec::new(),
    };
    let mut irun = 1;
    let mut s = ModeSession::default();
    // `lines` drops a CR before each LF: the key files may be checked
    // out with CRLF (Windows).
    let mut lines = keys.lines().peekable();
    if lines.next_if_eq(&"oper").is_some() {
        // OPER first (constraints only, no flow solution).
        let mut irune = 0;
        let mut cx = OperContext {
            file: &solver.inner.case.avl.clone(),
            tables: &mut tables,
            irun: &mut irun,
            irune: &mut irune,
            units: &units,
            latin1: false,
            files: None,
            mass: None,
            options: None,
            references: None,
            solver: None,
        };
        let (_, end) = oper_session(&mut cx, lines.by_ref());
        assert_eq!(end, Ok(()), "{name}");
    }
    assert_eq!(lines.next(), Some("mode"));
    let (text, end) = {
        let mut cx = ModeContext {
            tables: &mut tables,
            irun: &mut irun,
            units: &units,
            fildef: name,
            solver: Some(&mut solver),
        };
        mode_session(&mut s, &mut cx, lines.by_ref(), |_| unreachable!())
    };
    assert_eq!(end, Ok(()), "{name}");
    assert_eq!(lines.collect::<Vec<_>>(), ["quit"], "{name}");
    (text, s, solver.modes)
}

/// Replays `keys` on sample `name` against `log`; returns the number of
/// listings, of modes, and the session.
fn check(name: &str, keys: &str, log: &str) -> (usize, usize, ModeSession, Vec<usize>) {
    let (text, s, computed) = replay(name, keys);
    let log = std::fs::read_to_string(workspace_root().join("tests/data/modenc").join(log))
        .unwrap()
        .replace("\r\n", "\n");
    // From MODE's entry: the last top-level prompt before it.
    let log = match log.match_indices(" AVL   c>  ").nth(1) {
        Some((k, _)) if keys.starts_with("supra-skip") => log[k..].to_string(),
        _ => log,
    };
    let (avl_masked, avl_modes) = split_modes(&log);
    let (our_masked, our_modes) = split_modes(&text);
    let noise = common::compare_replay(avl_masked.as_bytes(), our_masked.as_bytes());
    eprintln!("{name}: {noise} round-off numbers differ");
    let total: usize = computed.iter().map(Vec::len).sum();
    assert_eq!(avl_modes.len(), total, "{name}");
    assert_eq!(our_modes.len(), total, "{name}");
    // Mode lines in AVL's order (EISPACK RG's): T1018 lists VOLAR's modes
    // in that order too, so each AVL mode's nearest eigenvalue is VOLAR's
    // mode at the same place, except in the listings `check` returns
    // (each test names them, with the reason).
    let mut worst = 0.0f64;
    let mut k = 0;
    let mut reordered = Vec::new();
    for (listing, modes) in computed.iter().enumerate() {
        let mut matched = Vec::new();
        for a in &avl_modes[k..k + modes.len()] {
            let (w, i) = check_mode(&format!("{name} listing {listing}"), a, modes);
            worst = worst.max(w);
            matched.push(i);
        }
        if matched.iter().enumerate().any(|(j, &i)| i != j) {
            eprintln!("{name} listing {listing}: AVL's order is VOLAR's {matched:?}");
            // Only real eigenvalues change places.
            for (j, &i) in matched.iter().enumerate() {
                if i != j {
                    assert_eq!(modes[i].value.im, 0.0, "{name} listing {listing}");
                }
            }
            reordered.push(listing);
        }
        // Every VOLAR mode is the match of exactly one AVL mode.
        matched.sort_unstable();
        assert_eq!(
            matched,
            (0..modes.len()).collect::<Vec<_>>(),
            "{name} listing {listing}"
        );
        k += modes.len();
    }
    eprintln!("{name}: worst vector gap past the printed digits {worst:.2e} of the largest");
    (computed.len(), total, s, reordered)
}

#[test]
fn plane_n_then_c() {
    let (listings, modes, s, reordered) = check("plane", "plane-nc.keys", "plane-nc.log");
    assert!(reordered.is_empty(), "{reordered:?}");
    assert_eq!((listings, modes), (2, 16));
    // C's modes are the last computed for run case 1.
    assert_eq!(s.modes.len(), 1);
    assert_eq!(s.modes[0].len(), 8);
}

#[test]
fn plot_commands_before_and_after_n() {
    // T1055: P, X, R before N ("First compute eigenmodes with N command",
    // prompt only), A, H and U ("No active plot"), B ("No plot to blow
    // up", prompt only); after N, P, R and U redraw without text.
    let (listings, modes, s, reordered) = check("plane", "plane-plots.keys", "plane-plots.log");
    assert!(reordered.is_empty(), "{reordered:?}");
    assert_eq!((listings, modes), (1, 8));
    assert!(s.plotted);
    let (text, _, _) = replay("plane", "plane-plots.keys");
    for (message, count) in [
        ("c>   First compute eigenmodes with N command\n\n .MODE", 3),
        (" No plot to blow up\n\n .MODE   c>", 1),
        (" No active plot\n\n  Run-case parameters", 3),
        (" .MODE   c>  \n  Run-case parameters", 3),
    ] {
        assert_eq!(text.matches(message).count(), count, "{message}");
    }
}

#[test]
fn plane_s_then_n_and_c() {
    // T1185: S trims from the run case's angles and rates and leaves the
    // session at its trimmed state, so N's EXEC prints one round-off
    // step (the log's line count holds VOLAR to it), and C another.
    let (listings, modes, s, reordered) = check("plane", "plane-sn.keys", "plane-sn.log");
    assert!(reordered.is_empty(), "{reordered:?}");
    assert_eq!((listings, modes), (2, 16));
    assert_eq!(s.modes[0].len(), 8);
}

#[test]
fn bodies_follow_the_session_setup() {
    // T1052: bd2 and bdc (a fuselage body; bd2's cases change Mach) on
    // all seven run cases in one MODE session: OPER's solver keeps AVL's
    // stale body setup across the cases, as OPER's X does.
    for name in ["bd2", "bdc"] {
        let (listings, modes, _, reordered) =
            check(name, &format!("{name}-n.keys"), &format!("{name}-n.log"));
        // T1018: VOLAR lists the modes in EISPACK RG's order of its own
        // system; in the later run cases of these sessions (AVL's stale
        // body setup) two real eigenvalues change places against AVL's
        // listing, as RG on AVL's own sys.txt matrices does in
        // volar-dyn's mode_list.rs: their places follow the system's last
        // digits.
        let want: &[usize] = if name == "bd2" {
            &[4, 5, 6]
        } else {
            &[3, 4, 5]
        };
        // Which listings swap follows libm's last digits (bd2: musl 4,
        // Windows 3 4 5, macOS 3 4), so the list is pinned with glibc only
        // (Kaishi, 2026-12-13); elsewhere only cases after the first may
        // swap, and `check` still requires that only real eigenvalues do.
        if volar_testdata::GLIBC_MATH {
            assert_eq!(reordered, want, "{name}");
        } else {
            assert!(!reordered.contains(&0), "{name}: {reordered:?}");
        }
        assert_eq!((listings, modes), (7, 56), "{name}");
    }
}

#[test]
fn supra_all_cases_then_one() {
    let (listings, modes, s, reordered) = check("supra", "supra-n.keys", "supra-n.log");
    assert!(reordered.is_empty(), "{reordered:?}");
    assert_eq!(s.irune, 2);
    assert_eq!((listings, modes), (6, 48));
}

#[test]
fn supra_skips_an_ill_posed_case() {
    let (listings, modes, s, reordered) = check("supra", "supra-skip.keys", "supra-skip.log");
    assert!(reordered.is_empty(), "{reordered:?}");
    // Case 2 drives alpha and beta by CL: skipped, no modes kept.
    assert_eq!((listings, modes), (4, 32));
    assert!(s.modes[1].is_empty());
    assert_eq!(s.modes.iter().filter(|m| m.len() == 8).count(), 4);
}
