//! `ravl replay --check LOG` (task T959): a replay's text against AVL's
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
    check_log_with(log, segments, false).map(|_| ())
}

/// [`check_log`], and with `round_off` (`--round-off`, task T1529) a line
/// may also differ in numbers that are round-off: see [`same_apart_from_round_off`].
/// `Ok` holds how many numbers differed.
///
/// # Errors
/// As [`check_log`].
pub fn check_log_with(log: &[u8], segments: &[Vec<u8>], round_off: bool) -> Result<usize, String> {
    let mut noise = 0;
    let log: Vec<u8> = String::from_utf8_lossy(log)
        .replace("\r\n", "\n")
        .into_bytes();
    let find = |from: usize, pat: &[u8]| {
        log[from..]
            .windows(pat.len())
            .position(|w| w == pat)
            .map(|k| k + from)
    };
    let Some(first) = find(0, PROMPT) else {
        return Err("the log has no top-level prompt (\" AVL   c>  \")".to_string());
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
    let mut at = first + PROMPT.len();
    for (k, seg) in segments.iter().enumerate() {
        if at >= log.len() && !seg.is_empty() {
            return Err(format!("the log ends before top-level command {}", k + 1));
        }
        let next = [b"\n".as_slice(), PROMPT].concat();
        let end = find(at, &next).unwrap_or(log.len());
        let avl = &log[at..end];
        let near = if round_off && avl != seg.as_slice() {
            round_off_lines(avl, seg)
        } else {
            Err(0)
        };
        if let Ok(n) = near {
            noise += n;
        } else if avl != seg.as_slice() {
            // Without `round_off`, the first differing byte; with it, the
            // first line that is not round-off apart.
            let d = match near {
                Err(d) if round_off => d,
                _ => avl
                    .iter()
                    .zip(seg)
                    .position(|(a, b)| a != b)
                    .unwrap_or(avl.len().min(seg.len())),
            };
            let d_seg = if round_off {
                seg_offset(avl, seg, d)
            } else {
                d
            };
            return Err(format!(
                "differs at line {} of the log (top-level command {}):\n  AVL:  {}\n  RAVL: {}",
                line_of(at + d),
                k + 1,
                line_text(avl, d.min(avl.len())),
                line_text(seg, d_seg.min(seg.len()))
            ));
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
/// every line is equal or [`same_apart_from_round_off`]; `Err` with the
/// byte offset in `avl` of the first line that is not.
fn round_off_lines(avl: &[u8], seg: &[u8]) -> Result<usize, usize> {
    let (a, s) = (String::from_utf8_lossy(avl), String::from_utf8_lossy(seg));
    let (al, sl): (Vec<&str>, Vec<&str>) = (a.split('\n').collect(), s.split('\n').collect());
    let mut noise = 0;
    let mut at = 0;
    for (k, x) in al.iter().enumerate() {
        match sl.get(k).map(|y| same_apart_from_round_off(x, y)) {
            Some(Some(n)) => noise += n,
            _ => return Err(at),
        }
        at += x.len() + 1;
    }
    if sl.len() == al.len() {
        Ok(noise)
    } else {
        Err(avl.len())
    }
}

/// `--round-off`'s rule for one line of AVL's log against RAVL's (T1529),
/// the rule of the library's replay tests: the lines have the same length,
/// the blanks in the same places (a sign may take one) and the same words, apart from numbers that are below 1e-9 on both
/// sides, within one unit of AVL's last printed digit (another libm), or
/// full-precision (15 digits after the point) within 1e-12 relative.
/// `Some` with how many numbers differ; `None` when the lines differ in
/// any other way.
#[must_use]
pub fn same_apart_from_round_off(avl: &str, ravl: &str) -> Option<usize> {
    if avl == ravl {
        return Some(0);
    }
    if avl.len() != ravl.len() {
        return None;
    }
    // The blanks stay where they are, apart from a sign that takes one.
    let blanks_move = avl.bytes().zip(ravl.bytes()).any(|(a, b)| {
        (a == b' ') != (b == b' ') && !matches!(if a == b' ' { b } else { a }, b'-' | b'+')
    });
    if blanks_move {
        return None;
    }
    // Numbers may follow `=` with no blank (`=-0.11337E-35`).
    let (a, r) = (avl.replace('=', "= "), ravl.replace('=', "= "));
    // Fixed-width fields can touch: always split where a sign follows a
    // digit or a point.
    let wa = split_touching(&a.split_whitespace().collect::<Vec<_>>());
    let wr = split_touching(&r.split_whitespace().collect::<Vec<_>>());
    if wa.len() != wr.len() {
        return None;
    }
    let mut noise = 0;
    for (x, y) in wa.iter().zip(&wr) {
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

/// Fixed-width fields that touch (`-0.558E-01-0.335E-14`), split where a
/// sign follows a digit or a point.
fn split_touching<'a>(words: &[&'a str]) -> Vec<&'a str> {
    let mut out = Vec::new();
    for w in words {
        let b = w.as_bytes();
        let mut start = 0;
        for k in 1..b.len() {
            if (b[k] == b'-' || b[k] == b'+') && (b[k - 1].is_ascii_digit() || b[k - 1] == b'.') {
                out.push(&w[start..k]);
                start = k;
            }
        }
        out.push(&w[start..]);
    }
    out
}
