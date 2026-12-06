//! T157: RAVL reads the value and unit of a `.mass` parameter line exactly as
//! AVL's MASGET does, on every line of the probe input
//! (`tools/probes/data/mass_unit_lines.txt`, probe `mass_units`).

use ravl_io::mass::{MassFile, parse_mass};
use ravl_testdata::workspace_root;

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
                assert_eq!(f.warnings, [], "{what}");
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
                assert!(ok, "{what}: status {status}, RAVL says {message:?}");
            }
            s => panic!("unknown status {s}"),
        }
    }
    assert!(by_status.iter().all(|&c| c >= 5), "{by_status:?}");
}
