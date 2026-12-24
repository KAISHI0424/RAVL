//! `volar replay --check LOG` (task T959): a replay's text against AVL's
//! terminal log of the same keystrokes.

/// AVL's top-level prompt.
const PROMPT: &[u8] = b" AVL   c>  ";

/// `--check` (T959): `segments` (each top-level command's text, in order)
/// against AVL's terminal `log`: from its first top-level prompt, the log
/// holds each command's text followed by a new line and the next prompt.
/// `Err` names the first difference: the log's line, the command, and
/// both lines.
///
/// # Errors
/// The log has no prompt, ends early, or differs.
pub fn check_log(log: &[u8], segments: &[Vec<u8>]) -> Result<(), String> {
    check_log_with(log, segments, Rules::default())
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Why `--check` failed (T1537: the JSON verdict names its parts).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckError {
    /// The log has no top-level prompt.
    NoPrompt,
    /// The log ends before this top-level command (from 1).
    LogEnds {
        /// The command's number, from 1.
        command: usize,
    },
    /// A line differs.
    Differs {
        /// The log's line number, from 1.
        line: usize,
        /// The top-level command's number, from 1; 0 for the start-up text.
        command: usize,
        /// AVL's line.
        avl: String,
        /// VOLAR's line.
        volar: String,
    },
}

impl std::fmt::Display for CheckError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoPrompt => write!(f, "the log has no top-level prompt (\" AVL   c>  \")"),
            Self::LogEnds { command } => {
                write!(f, "the log ends before top-level command {command}")
            }
            Self::Differs {
                line,
                command,
                avl,
                volar,
            } => {
                let place = if *command == 0 {
                    "AVL's start-up text".to_string()
                } else {
                    format!("top-level command {command}")
                };
                write!(
                    f,
                    "differs at line {line} of the log ({place}):\n  AVL:  {avl}\n  VOLAR: {volar}"
                )
            }
        }
    }
}

/// What `--check` lets differ beyond the bytes (T1529, T1530).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    /// `--round-off`: numbers that are round-off
    /// ([`same_apart_from_round_off`]).
    pub round_off: bool,
    /// `--skip-mode-shapes`: the numbers of the four eigenvector lines
    /// after each of MODE's `  mode N:` lines (an eigenvector's scale and
    /// sign are not unique), as the library's MODE tests mask them; their
    /// labels stay exact.
    pub skip_mode_shapes: bool,
}

/// [`check_log`], letting lines differ as `rules` say. `Ok` holds how
/// many numbers differed (round-off numbers and skipped mode-shape
/// numbers).
///
/// # Errors
/// As [`check_log`].
pub fn check_log_with(log: &[u8], segments: &[Vec<u8>], rules: Rules) -> Result<usize, CheckError> {
    check_log_from_start(log, None, segments, rules)
}

/// [`check_log_with`] with AVL's `start_up` text (T1056): what the log
/// holds before its first top-level prompt, compared like a command's text,
/// as command 0.
///
/// # Errors
/// As [`check_log`].
pub fn check_log_from_start(
    log: &[u8],
    start_up: Option<&[u8]>,
    segments: &[Vec<u8>],
    rules: Rules,
) -> Result<usize, CheckError> {
    let lenient = rules.round_off || rules.skip_mode_shapes;
    let mut noise = 0;
    // CRLF line ends, on the bytes: a log can hold Latin-1 names (T1056).
    let log: Vec<u8> = log
        .iter()
        .enumerate()
        .filter(|&(k, &b)| b != b'\r' || log.get(k + 1) != Some(&b'\n'))
        .map(|(_, &b)| b)
        .collect();
    let find = |from: usize, pat: &[u8]| {
        log[from..]
            .windows(pat.len())
            .position(|w| w == pat)
            .map(|k| k + from)
    };
    let Some(first) = find(0, PROMPT) else {
        return Err(CheckError::NoPrompt);
    };
    let line_of = |at: usize| log[..at].iter().filter(|&&b| b == b'\n').count() + 1;
    let line_text = |text: &[u8], at: usize| {
        let start = text[..at]
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |k| k + 1);
        let end = text[at..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(text.len(), |k| k + at);
        String::from_utf8_lossy(&text[start..end]).into_owned()
    };
    let mut at = if start_up.is_some() {
        0
    } else {
        first + PROMPT.len()
    };
    let texts = start_up.into_iter().map(|t| (0, t)).chain(
        segments
            .iter()
            .map(Vec::as_slice)
            .zip(1..)
            .map(|(t, k)| (k, t)),
    );
    for (command, seg) in texts {
        if at >= log.len() && !seg.is_empty() {
            return Err(CheckError::LogEnds { command });
        }
        let next = [b"\n".as_slice(), PROMPT].concat();
        let end = find(at, &next).unwrap_or(log.len());
        let avl = &log[at..end];
        let near = if lenient && avl != seg {
            lenient_lines(avl, seg, rules)
        } else {
            Err(0)
        };
        if let Ok(n) = near {
            noise += n;
        } else if avl != seg {
            // Without `round_off`, the first differing byte; with it, the
            // first line that is not round-off apart.
            let d = match near {
                Err(d) if lenient => d,
                _ => avl
                    .iter()
                    .zip(seg)
                    .position(|(a, b)| a != b)
                    .unwrap_or(avl.len().min(seg.len())),
            };
            let d_seg = if lenient { seg_offset(avl, seg, d) } else { d };
            return Err(CheckError::Differs {
                line: line_of(at + d),
                command,
                avl: line_text(avl, d.min(avl.len())),
                volar: line_text(seg, d_seg.min(seg.len())),
            });
        }
        at = (end + next.len()).min(log.len());
    }
    Ok(noise)
}

/// The byte offset in `seg` of the line that starts at (or holds) offset
/// `d` of `avl`, counting lines.
fn seg_offset(avl: &[u8], seg: &[u8], d: usize) -> usize {
    let line = avl[..d.min(avl.len())]
        .iter()
        .filter(|&&b| b == b'\n')
        .count();
    let mut at = 0;
    for _ in 0..line {
        match seg[at..].iter().position(|&b| b == b'\n') {
            Some(k) => at += k + 1,
            None => return seg.len(),
        }
    }
    at
}

/// `avl` and `seg` line by line: `Ok` with how many numbers differ when
/// every line is equal or allowed by `rules`; `Err` with the byte offset
/// in `avl` of the first line that is not.
fn lenient_lines(avl: &[u8], seg: &[u8], rules: Rules) -> Result<usize, usize> {
    let (a, s) = (String::from_utf8_lossy(avl), String::from_utf8_lossy(seg));
    let (al, sl): (Vec<&str>, Vec<&str>) = (a.split('\n').collect(), s.split('\n').collect());
    let mut noise = 0;
    let mut at = 0;
    // Eigenvector lines left after AVL's last `  mode N:` line.
    let mut shape_lines: usize = 0;
    for (k, x) in al.iter().enumerate() {
        let Some(y) = sl.get(k) else {
            return Err(at);
        };
        let in_shape = shape_lines > 0;
        shape_lines = if x.starts_with("  mode ") {
            4
        } else {
            shape_lines.saturating_sub(1)
        };
        let n = if rules.skip_mode_shapes && in_shape {
            same_labels(x, y)
        } else if rules.round_off {
            same_apart_from_round_off(x, y)
        } else {
            (x == y).then_some(0)
        };
        match n {
            Some(n) => noise += n,
            None => return Err(at),
        }
        at += x.len() + 1;
    }
    if sl.len() == al.len() {
        Ok(noise)
    } else {
        Err(avl.len())
    }
}

/// A mode-shape line under `--skip-mode-shapes`: the same words apart from
/// numbers (any value). `Some` with how many numbers differ.
fn same_labels(avl: &str, volar: &str) -> Option<usize> {
    let wa: Vec<&str> = tokens(avl).into_iter().map(|(s, e)| &avl[s..e]).collect();
    let wr: Vec<&str> = tokens(volar)
        .into_iter()
        .map(|(s, e)| &volar[s..e])
        .collect();
    if wa.len() != wr.len() {
        return None;
    }
    let mut n = 0;
    for (x, y) in wa.iter().zip(&wr) {
        if x == y {
            continue;
        }
        if x.parse::<f64>().is_err() || y.parse::<f64>().is_err() {
            return None;
        }
        n += 1;
    }
    Some(n)
}

/// `--round-off`'s rule for one line of AVL's log against VOLAR's (T1529),
/// the rule of the library's replay tests: the lines have the same length,
/// the blanks in the same places (except inside a differing number) and
/// the same words, apart from numbers that are below 1e-9 on both
/// sides, within one unit of AVL's last printed digit (another libm), or
/// full-precision (15 digits after the point) within 1e-12 relative.
/// `Some` with how many numbers differ; `None` when the lines differ in
/// any other way.
#[must_use]
pub fn same_apart_from_round_off(avl: &str, volar: &str) -> Option<usize> {
    if avl == volar {
        return Some(0);
    }
    if avl.len() != volar.len() {
        return None;
    }
    let (ta, tr) = (tokens(avl), tokens(volar));
    if ta.len() != tr.len() {
        return None;
    }
    let mut noise = 0;
    // Where the differing numbers lie: a blank may move only inside one
    // (a fixed-width field printed `0.2427E-34` against `0.000`).
    let mut moved_ok = vec![false; avl.len()];
    for (&(sa, ea), &(sr, er)) in ta.iter().zip(&tr) {
        let (x, y) = (&avl[sa..ea], &volar[sr..er]);
        if x == y {
            continue;
        }
        let (Ok(p), Ok(q)) = (x.parse::<f64>(), y.parse::<f64>()) else {
            return None;
        };
        let unit = last_digit(x)?;
        let tiny = p.abs() < 1e-9 && q.abs() < 1e-9;
        let digit = (p - q).abs() <= 1.01 * unit;
        let full = unit <= 1e-13 * p.abs().max(f64::MIN_POSITIVE)
            && (p - q).abs() <= 1e-12 * p.abs().max(q.abs());
        if !(tiny || digit || full) {
            return None;
        }
        noise += 1;
        moved_ok[sa.min(sr)..ea.max(er)].fill(true);
    }
    let blanks_move = avl
        .bytes()
        .zip(volar.bytes())
        .enumerate()
        .any(|(k, (a, b))| (a == b' ') != (b == b' ') && !moved_ok[k]);
    if blanks_move {
        return None;
    }
    Some(noise)
}

/// One unit in the last printed digit of `x` (`0.1234`, `0.123E-04`).
fn last_digit(x: &str) -> Option<f64> {
    let (mantissa, exp) = match x.split_once(['E', 'e']) {
        Some((m, e)) => (m, e.parse::<i32>().ok()?),
        None => (x, 0),
    };
    let decimals = mantissa.split_once('.').map_or(0, |(_, d)| d.len());
    Some(10f64.powi(exp - i32::try_from(decimals).ok()?))
}

/// The words of a line as byte ranges: split at blanks, after `=`
/// (`=-0.11337E-35`), and where a sign follows a digit or a point
/// (fixed-width fields that touch, `-0.558E-01-0.335E-14`).
fn tokens(line: &str) -> Vec<(usize, usize)> {
    let b = line.as_bytes();
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for k in 0..b.len() {
        if b[k] == b' ' {
            if let Some(s) = start.take() {
                out.push((s, k));
            }
            continue;
        }
        if let Some(s) = start
            && ((b[k - 1] == b'=')
                || ((b[k] == b'-' || b[k] == b'+')
                    && (b[k - 1].is_ascii_digit() || b[k - 1] == b'.')))
        {
            out.push((s, k));
            start = Some(k);
        }
        if start.is_none() {
            start = Some(k);
        }
    }
    if let Some(s) = start {
        out.push((s, b.len()));
    }
    out
}

/// `volar replay --check LOG --json` (T1537): the verdict as one JSON
/// object (`docs/schema/replay.schema.json`).
#[must_use]
pub fn verdict_json(
    commands: usize,
    rules: Rules,
    verdict: &Result<usize, CheckError>,
) -> serde_json::Value {
    let mut v = serde_json::json!({
        "commands": commands,
        "round_off": rules.round_off,
        "skip_mode_shapes": rules.skip_mode_shapes,
    });
    let o = v.as_object_mut().expect("an object");
    match verdict {
        Ok(n) => {
            o.insert("matched".into(), true.into());
            o.insert("numbers_let_through".into(), (*n).into());
        }
        Err(e) => {
            o.insert("matched".into(), false.into());
            o.insert("message".into(), e.to_string().into());
            match e {
                CheckError::NoPrompt => {
                    o.insert("reason".into(), "no_prompt".into());
                }
                CheckError::LogEnds { command } => {
                    o.insert("reason".into(), "log_ends".into());
                    o.insert("command".into(), (*command).into());
                }
                CheckError::Differs {
                    line,
                    command,
                    avl,
                    volar,
                } => {
                    o.insert("reason".into(), "differs".into());
                    o.insert("line".into(), (*line).into());
                    o.insert("command".into(), (*command).into());
                    o.insert("avl".into(), avl.clone().into());
                    o.insert("volar".into(), volar.clone().into());
                }
            }
        }
    }
    v
}
