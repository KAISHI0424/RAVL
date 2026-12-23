//! T157: VOLAR reads the value and unit of a `.mass` parameter line exactly as
//! AVL's MASGET does, on every line of the probe input
//! (`tools/probes/data/mass_unit_lines.txt`, probe `mass_units`).

use volar_io::mass::{MassFile, parse_mass};
use volar_testdata::workspace_root;

/// The probe's starting value of UNITL: a null value leaves it unchanged.
const UNCHANGED: f64 = 7777.0;

fn read(path: &str) -> Vec<String> {
    let text = std::fs::read_to_string(workspace_root().join(path))
        .unwrap()
        .replace("\r\n", "\n");
    text.lines().map(str::to_string).collect()
}

#[test]
fn matches_avl_on_every_probe_line() {
    let lines = read("tools/probes/data/mass_unit_lines.txt");
    assert!(lines.len() >= 300, "{} lines", lines.len());
    let rows: Vec<String> = read("tests/data/probes/mass_units.txt")
        .into_iter()
        .filter(|r| !r.starts_with('#'))
        .collect();
    assert_eq!(rows.len(), lines.len());
    let default = MassFile::default().length_unit;
    let mut by_status = [0usize; 3];
    for (k, row) in rows.iter().enumerate() {
        let mut cols = row.split_whitespace();
        let iline: usize = cols.next().unwrap().parse().unwrap();
        let status: usize = cols.next().unwrap().parse().unwrap();
        assert_eq!(iline, k + 1, "rows are in line order");
        let line = &lines[iline - 1];
        let f = parse_mass(line);
        let what = format!("line {iline} {line:?}");
        by_status[status] += 1;
        match status {
            0 => {
                let avl: f64 = cols.next().unwrap().parse().unwrap();
                let open = row.find('[').unwrap();
                assert!(row.ends_with(']'), "{what}");
                let unit = &row[open + 1..row.len() - 1];
                let unit = if unit == " " { "" } else { unit };
                // T651: a value line whose text runs past AVL's 256 columns
                // says so; AVL read it the same way.
                let past = line.len() > 256 && !line[256..].trim_matches([' ', '\t']).is_empty();
                let want: Vec<String> = if past {
                    vec!["text after column 256 is ignored, as in AVL".into()]
                } else {
                    vec![]
                };
                let got: Vec<String> = f.warnings.iter().map(|w| w.message.clone()).collect();
                assert_eq!(got, want, "{what}");
                let expect = if avl == UNCHANGED { default.value } else { avl };
                let got = f.length_unit.value;
                assert!(
                    got.to_bits() == expect.to_bits() || (got.is_nan() && expect.is_nan()),
                    "{what}: value {got:e}, AVL {avl:e}"
                );
                assert_eq!(f.length_unit.unit, unit, "{what}");
            }
            1 | 2 => {
                assert_eq!(f.length_unit, default, "{what}");
                assert_eq!(f.warnings.len(), 1, "{what}");
                let message = &f.warnings[0].message;
                let ok = if status == 1 {
                    message
                        .starts_with("bad data line ignored: expected a number after '=', found '")
                } else {
                    message
                        == "bad data line ignored: expected a number after '=', the line ends first"
                };
                assert!(ok, "{what}: status {status}, VOLAR says {message:?}");
            }
            s => panic!("unknown status {s}"),
        }
    }
    assert!(by_status.iter().all(|&c| c >= 5), "{by_status:?}");
}

/// The `MASGET` parameter blocks, from `K = INDEX(LINE(1:KEQ-1),'name')`
/// to their `ENDIF`, with each block's own names replaced by placeholders.
/// `None` if a block is missing.
fn parameter_blocks(amass: &str) -> Option<Vec<(String, String)>> {
    // (key, value variable, unit-name variable, unit-name length variable)
    const NAMES: [[&str; 4]; 5] = [
        ["Lunit", "UNITL", "UNCHL", "NUL"],
        ["Munit", "UNITM", "UNCHM", "NUM"],
        ["Tunit", "UNITT", "UNCHT", "NUT"],
        ["g", "GEE0", "UNCHGEE", "NUGEE"],
        ["rho", "RHO0", "UNCHRHO", "NURHO"],
    ];
    let mut out = Vec::new();
    for [key, value, unit, len] in NAMES {
        let head = format!("        K = INDEX(LINE(1:KEQ-1),'{key}')\n");
        let start = amass.find(&head)?;
        let end = start + amass[start..].find("        ENDIF\n")?;
        let block = &amass[start..end];
        // Replace whole identifiers only.
        let mut norm = String::new();
        let mut word = String::new();
        let flush = |word: &mut String, norm: &mut String| {
            let w = std::mem::take(word);
            norm.push_str(match w.as_str() {
                w if w == value => "VALUE",
                w if w == unit => "UNITNAME",
                w if w == len => "NLEN",
                _ => &w,
            });
        };
        for c in block.chars() {
            if c.is_ascii_alphanumeric() || c == '_' {
                word.push(c);
            } else {
                flush(&mut word, &mut norm);
                norm.push(c);
            }
        }
        flush(&mut word, &mut norm);
        out.push((key.to_string(), norm.replace(&format!("'{key}'"), "'KEY'")));
    }
    Some(out)
}

/// The names of the blocks that differ from the `Lunit` block.
fn differing_blocks(amass: &str) -> Vec<String> {
    let blocks = parameter_blocks(amass).expect("all five MASGET parameter blocks");
    let first = blocks[0].1.clone();
    blocks
        .into_iter()
        .filter(|(_, b)| *b != first)
        .map(|(k, _)| k)
        .collect()
}

/// T169: the probe runs only the `Lunit` block; the other four blocks of
/// `MASGET` must be the same code with other names, so it covers them too.
#[test]
fn the_five_parameter_blocks_are_the_same_code() {
    let path = workspace_root().join(format!(
        "reference/avl-{}/src/amass.f",
        volar_testdata::AVL_VERSION
    ));
    let amass = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    assert_eq!(differing_blocks(&amass), Vec::<String>::new());

    // The check notices an edit to any one block.
    for (from, to) in [
        (
            "READ(LINEU(1:KB),*,ERR=40) UNITM",
            "READ(LINEU(1:KB+1),*,ERR=40) UNITM",
        ),
        ("NUGEE = MAX(NUGEE,1)", "NUGEE = MAX(NUGEE,2)"),
        ("UNCHRHO = LINEU(KB+1:256)", "UNCHRHO = LINEU(KB:256)"),
        ("CALL STRIP(UNCHT,NUT)", "CALL STRIP(UNCHT,NUL)"),
    ] {
        assert_eq!(amass.matches(from).count(), 1, "{from}");
        let edited = amass.replace(from, to);
        assert_eq!(differing_blocks(&edited).len(), 1, "{from}");
    }
}
