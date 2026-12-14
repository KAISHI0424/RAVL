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
        if avl != seg.as_slice() {
            let d = avl
                .iter()
                .zip(seg)
                .position(|(a, b)| a != b)
                .unwrap_or(avl.len().min(seg.len()));
            return Err(format!(
                "differs at line {} of the log (top-level command {}):\n  AVL:  {}\n  RAVL: {}",
                line_of(at + d),
                k + 1,
                line_text(avl, d.min(avl.len())),
                line_text(seg, d.min(seg.len()))
            ));
        }
        at = (end + next.len()).min(log.len());
    }
    Ok(())
}
