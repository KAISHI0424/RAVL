//! T151: VOLAR's list-directed reader with INTEGER items against gfortran's
//! `READ (LINE,*) I1, I2, R` (AVL's `IYSYM, IZSYM, ZSYM`), probe `read_ints`.

use volar_io::userio::{Item, ReadError, read_items};
use volar_testdata::{probe_rows, workspace_root};

const UNCHANGED: f64 = 7777.0;

#[test]
fn matches_gfortran_on_every_probe_line() {
    let path = workspace_root().join("tools/probes/data/getflt_lines.txt");
    let text = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let lines: Vec<&str> = text.lines().collect();
    let rows = probe_rows("read_ints").unwrap();
    assert_eq!(rows.len(), lines.len());
    let items = [Item::Integer, Item::Integer, Item::Real];
    let mut by_status = [0usize; 4];
    for row in &rows {
        let (iline, status) = (row[0] as usize, row[1] as usize);
        let line = lines[iline - 1];
        let got = read_items(line, &items);
        by_status[status] += 1;
        let what = format!("line {iline} {line:?}");
        match status {
            0 => {
                let fields = got.unwrap_or_else(|e| panic!("{what}: {e}"));
                assert_eq!(row.len(), 5, "{what}");
                for (k, (f, &avl)) in fields.iter().zip(&row[2..]).enumerate() {
                    let mine = f.value.unwrap_or(UNCHANGED);
                    assert_eq!(mine.to_bits(), avl.to_bits(), "{what}: item {}", k + 1);
                }
            }
            1 => assert!(
                matches!(
                    got,
                    Err(ReadError::NotANumber { .. } | ReadError::NotAnInteger { .. })
                ),
                "{what}: gfortran takes ERR=, VOLAR gives {got:?}"
            ),
            3 => assert!(
                matches!(got, Err(ReadError::EndOfLine { wanted: 3, .. })),
                "{what}: gfortran takes END=, VOLAR gives {got:?}"
            ),
            s => panic!("unknown status {s}"),
        }
    }
    assert!(
        by_status[0] >= 50 && by_status[1] >= 50 && by_status[3] >= 10,
        "{by_status:?}"
    );
}
