//! T150: VOLAR's list-directed reader against gfortran's `READ (LINE,*)` on
//! every line of the probe input (probe `read_list`).

use volar_io::userio::{ReadError, read_reals};
use volar_testdata::{probe_rows, workspace_root};

const UNCHANGED: f64 = 7777.0;

#[test]
fn matches_gfortran_on_every_probe_line() {
    let path = workspace_root().join("tools/probes/data/getflt_lines.txt");
    let text = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let lines: Vec<&str> = text.lines().collect();
    let rows = probe_rows("read_list").unwrap();
    assert_eq!(rows.len(), 3 * lines.len());
    let mut by_status = [0usize; 4];
    for row in &rows {
        let (iline, n, status) = (row[0] as usize, row[1] as usize, row[2] as usize);
        let line = lines[iline - 1];
        let got = read_reals(line, n);
        by_status[status] += 1;
        let what = format!("line {iline} {line:?} with {n} items");
        match status {
            0 => {
                let fields = got.unwrap_or_else(|e| panic!("{what}: {e}"));
                assert_eq!(fields.len(), n, "{what}");
                assert_eq!(row.len(), 3 + n, "{what}");
                for (k, (f, &avl)) in fields.iter().zip(&row[3..]).enumerate() {
                    let mine = f.value.unwrap_or(UNCHANGED);
                    assert!(
                        mine.to_bits() == avl.to_bits() || (mine.is_nan() && avl.is_nan()),
                        "{what}: item {} is {mine:e}, gfortran {avl:e}",
                        k + 1
                    );
                }
            }
            1 => assert!(
                matches!(got, Err(ReadError::NotANumber { .. })),
                "{what}: gfortran takes ERR=, VOLAR gives {got:?}"
            ),
            3 => assert!(
                matches!(got, Err(ReadError::EndOfLine { wanted, .. }) if wanted == n),
                "{what}: gfortran takes END=, VOLAR gives {got:?}"
            ),
            s => panic!("unknown status {s}"),
        }
    }
    assert!(
        by_status[0] >= 100 && by_status[1] >= 100 && by_status[3] >= 50,
        "{by_status:?}"
    );
}
