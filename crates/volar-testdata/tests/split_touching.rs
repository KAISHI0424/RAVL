//! T1197: `split_touching`, which replay comparisons use where AVL's
//! fixed-width numbers touch.

use volar_testdata::split_touching;

#[test]
fn touching_numbers_split_and_text_stays() {
    assert_eq!(
        split_touching(&["-0.558E-01-0.335E-14"]),
        ["-0.558E-01", "-0.335E-14"]
    );
    assert_eq!(split_touching(&["0.1E+05-3.2"]), ["0.1E+05", "-3.2"]);
    assert_eq!(split_touching(&["1.5+2.5", "7."]), ["1.5", "+2.5", "7."]);
    assert_eq!(split_touching(&["12.-3"]), ["12.", "-3"]);
    // Exponent signs and text words stay whole.
    assert_eq!(split_touching(&["0.1234E-05"]), ["0.1234E-05"]);
    assert_eq!(split_touching(&["-0.25e+3"]), ["-0.25e+3"]);
    assert_eq!(
        split_touching(&["d(alpha)", "x-y", "-1", "+2", "--"]),
        ["d(alpha)", "x-y", "-1", "+2", "--"]
    );
    // Three touching fields, and an empty list.
    assert_eq!(split_touching(&["1.0-2.0-3.0"]), ["1.0", "-2.0", "-3.0"]);
    assert!(split_touching(&[]).is_empty());
}
