//! T716: `docs/mrf-format.md` describes the MRF files as AVL (and VOLAR's
//! writers, which give AVL's files byte for byte from AVL's numbers: the
//! `out*_text.rs` and `mrf_ft_st.rs` tests) write them.
//!
//! Every layout block of the page (a fence opened with
//! "```mrf <sample> <file>") must appear in AVL's file of that sample, line
//! by line in order, once each ES23.15 number and the blanks before it are
//! written `N`. Every label the page quotes inline (a code span starting
//! with `| `) must be one a writer prints. And the page must cover every
//! MRF file VOLAR writes.

use volar_testdata::workspace_root;

/// The files VOLAR writes, by the `<cmd>-1.txt` name of the reference.
const FILES: [&str; 11] = [
    "ft", "st", "sm", "sb", "fn", "fs", "fe", "fb", "hm", "cn", "vm",
];

/// Whether `b` holds an ES23.15 number at its start (a minus sign
/// allowed): `d.ddddddddddddddd` then `E+dd` or, past 99, `+ddd`. Returns
/// its length.
fn es_number(b: &[u8]) -> Option<usize> {
    let sign = usize::from(b.first() == Some(&b'-'));
    let b = &b[sign..];
    let digit = |k: usize| b.get(k).is_some_and(u8::is_ascii_digit);
    if !(digit(0) && b.get(1) == Some(&b'.') && (2..17).all(digit)) {
        return None;
    }
    let e = &b[17..];
    let exp = match e.first() {
        Some(b'E') if matches!(e.get(1), Some(b'+' | b'-')) && digit(19) && digit(20) => 4,
        Some(b'+' | b'-') if digit(18) && digit(19) && digit(20) => 4,
        _ => return None,
    };
    Some(sign + 17 + exp)
}

/// A line with each number and the blanks before it as ` N`, NUL bytes
/// dropped and trailing blanks trimmed.
fn normalized(line: &str) -> String {
    let b: Vec<u8> = line.bytes().filter(|c| *c != 0).collect();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        if let Some(n) = es_number(&b[i..]) {
            out.truncate(out.trim_end_matches(' ').len());
            out += " N";
            i += n;
        } else {
            out.push(char::from(b[i]));
            i += 1;
        }
    }
    out.trim_end().to_string()
}

/// AVL's file of a sample: the main session's FT and ST files, the
/// command session's MRF files.
fn reference(sample: &str, file: &str) -> String {
    let dir = workspace_root().join("reference/outputs").join(sample);
    let path = if dir.join(file).exists() {
        dir.join(file)
    } else {
        dir.join("mrf").join(file)
    };
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    String::from_utf8_lossy(&bytes).replace("\r\n", "\n")
}

/// The page's layout blocks: (sample, file, lines).
fn blocks(page: &str) -> Vec<(String, String, Vec<String>)> {
    let mut out = Vec::new();
    let mut open: Option<(String, String, Vec<String>)> = None;
    for line in page.lines() {
        if let Some(b) = open.as_mut() {
            if line == "```" {
                out.push(open.take().unwrap());
            } else {
                b.2.push(line.to_string());
            }
        } else if let Some(info) = line.strip_prefix("```mrf ") {
            let (sample, file) = info.split_once(' ').expect("```mrf <sample> <file>");
            open = Some((sample.to_string(), file.to_string(), Vec::new()));
        }
    }
    assert!(open.is_none(), "an unclosed block");
    out
}

fn page() -> String {
    std::fs::read_to_string(workspace_root().join("docs/mrf-format.md"))
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn every_layout_block_is_avls() {
    let page = page();
    let blocks = blocks(&page);
    let mut lines = 0;
    for (sample, file, block) in &blocks {
        let text = reference(sample, file);
        let have: Vec<String> = text.lines().map(normalized).collect();
        // In order: each block line after the one before it.
        let mut at = 0;
        for line in block {
            let k = have[at..]
                .iter()
                .position(|h| h == line)
                .unwrap_or_else(|| panic!("{sample} {file}: {line:?} not found (in order)"));
            at += k + 1;
            lines += 1;
        }
    }
    eprintln!("{} blocks, {lines} lines", blocks.len());
    assert_eq!((blocks.len(), lines), COVERED);
    for f in FILES {
        let name = format!("{f}-1.txt");
        assert!(blocks.iter().any(|b| b.1 == name), "no layout of {name}");
    }
}

/// Layout blocks and their lines.
const COVERED: (usize, usize) = (15, 176);

#[test]
fn every_quoted_label_is_a_writers() {
    let src = ["mrf.rs", "outtot.rs"]
        .iter()
        .map(|f| {
            std::fs::read_to_string(workspace_root().join("crates/volar-aero/src").join(f)).unwrap()
        })
        .collect::<String>();
    let page = page();
    let mut labels = 0;
    // Code spans outside the layout blocks.
    let mut in_block = false;
    for line in page.lines() {
        if line.starts_with("```") {
            in_block = !in_block;
            continue;
        }
        if in_block {
            continue;
        }
        for (k, span) in line.split('`').enumerate() {
            if k % 2 == 1 && span.starts_with("| ") {
                assert!(src.contains(span), "{span:?} is in no writer");
                labels += 1;
            }
        }
    }
    assert_eq!(labels, 2);
}

#[test]
fn the_normalizer_sees_every_number_form() {
    assert_eq!(
        normalized("  1.000000000000000E+00 -2.500000000000000E-01      | a, b"),
        " N N      | a, b"
    );
    assert_eq!(normalized(" -1.000000000000000+100  | x"), " N  | x");
    // An integer, a short decimal and a bare number stay.
    assert_eq!(normalized("   1 0.5 | 1.0E+00"), "   1 0.5 | 1.0E+00");
    assert_eq!(normalized("BODY\0\0\0   "), "BODY");
}
