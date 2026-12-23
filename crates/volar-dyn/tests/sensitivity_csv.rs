//! T1231: `sensitivity_csv` read back by `read_sensitivity_csv` bit for
//! bit equal to the sparse table and `damping_table` on plane and b737;
//! the header, row count and order; every refusal with its line.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{damping_table, eigenmodes, left_modes, sparse_sensitivity_table};
use volar_dyn::listing::{SENSITIVITY_CSV_HEADER, read_sensitivity_csv, sensitivity_csv};
use volar_dyn::names::mode_infos;
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::sys_dump;

#[test]
fn csv_reads_back_exactly() {
    for name in ["plane", "b737"] {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let vee = inp.parval[ip::VEE];
            let a = sysmat(&inp).unwrap().a;
            let modes = eigenmodes(&a, vee, inp.bref, inp.unitl).unwrap();
            let left = left_modes(&a, &modes).unwrap();
            let infos = mode_infos(&modes, vee);
            let table = sparse_sensitivity_table(&inp, &modes, &left).unwrap();
            let damping = damping_table(&modes, &table);
            let text = sensitivity_csv(&modes, &infos, &table);
            assert_eq!(text.lines().next(), Some(SENSITIVITY_CSV_HEADER));
            let rows = read_sensitivity_csv(&text).unwrap();
            assert_eq!(rows.len(), 36 * modes.len());
            let mut it = rows.iter();
            for k in 0..modes.len() {
                for ((d, row), (_, drow)) in table.iter().zip(&damping) {
                    let r = it.next().unwrap();
                    assert_eq!(r.mode, k + 1);
                    assert_eq!(r.name, infos[k].name.label());
                    assert_eq!(r.derivative, d.name());
                    assert_eq!(r.change.re.to_bits(), row[k].re.to_bits(), "{name}");
                    assert_eq!(r.change.im.to_bits(), row[k].im.to_bits(), "{name}");
                    assert_eq!(r.damping, drow[k]);
                    assert_eq!(r.damping.is_none(), modes[k].value.im == 0.0);
                }
            }
            // CRLF reads the same.
            assert_eq!(
                read_sensitivity_csv(&text.replace('\n', "\r\n")).unwrap(),
                rows
            );
        }
    }
}

#[test]
fn refusals_name_the_line() {
    let h = SENSITIVITY_CSV_HEADER;
    let r = |t: &str| read_sensitivity_csv(t).unwrap_err().to_string();
    assert_eq!(r(""), format!("line 1: expected the header {h}"));
    assert_eq!(r("mode,name\n"), format!("line 1: expected the header {h}"));
    assert_eq!(read_sensitivity_csv(&format!("{h}\n")).unwrap(), vec![]);
    let good = "1,roll,Cl_p,-1.5,0,,";
    assert_eq!(
        read_sensitivity_csv(&format!("{h}\n{good}\n"))
            .unwrap()
            .len(),
        1
    );
    for (row, why) in [
        ("1,roll,Cl_p,-1.5,0,", "expected 7 fields, found 6"),
        ("1,roll,Cl_p,-1.5,0,,,", "expected 7 fields, found 8"),
        ("0,roll,Cl_p,-1.5,0,,", "not a mode number: \"0\""),
        ("x,roll,Cl_p,-1.5,0,,", "not a mode number: \"x\""),
        (",roll,Cl_p,-1.5,0,,", "not a mode number: \"\""),
        ("1,,Cl_p,-1.5,0,,", "empty name"),
        ("1,roll,,-1.5,0,,", "empty name"),
        ("1,roll,Cl_p,a,0,,", "not a number: \"a\""),
        ("1,roll,Cl_p,1,,,", "not a number: \"\""),
        ("1,roll,Cl_p,1,0,0.5,", "not a number: \"\""),
        ("1,roll,Cl_p,1,0,,0.5", "not a number: \"\""),
    ] {
        assert_eq!(
            r(&format!("{h}\n{good}\n{row}\n")),
            format!("line 3: {why}"),
            "{row}"
        );
    }
}
