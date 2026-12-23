//! T395: `fortran_list_real` against gfortran. The probe
//! `tools/probes/src/list_real.f90` writes 2025 values (signed zeros, the
//! edges of the fixed range at 0.1 and 10^17 on both sides, three-digit
//! exponents, the smallest normal and the largest double, NaN, the
//! infinities, and 2000 values built from integers over exponents -30 to
//! 30) each as a list-directed record of `'|'` and the value, the way
//! AVL's OUTVM writes `'    2Ymin/Bref = ', YMIN`. VOLAR's field must be
//! gfortran's byte for byte.

use volar_io::fortran_fmt::fortran_list_real;
use volar_testdata::probe_text;

/// The probe's value line (`ES25.16E3`, 17 digits: every double reads back
/// exactly), or NaN and the infinities as gfortran names them.
fn value(line: &str) -> f64 {
    match line.trim() {
        "NaN" => f64::NAN,
        "Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        t => t.parse().unwrap_or_else(|e| panic!("{t:?}: {e}")),
    }
}

#[test]
fn list_directed_reals_are_gfortrans() {
    let text = probe_text("list_real").unwrap().replace("\r\n", "\n");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len() % 2, 0);
    // Fixed, exponent, non-finite; negative values.
    let mut kinds = [0usize; 4];
    for pair in lines.chunks(2) {
        let x = value(pair[0]);
        // A list-directed record starts with a blank, then the character
        // item, then the value with no separator.
        let field = pair[1]
            .strip_prefix(" |")
            .unwrap_or_else(|| panic!("{:?}", pair[1]));
        assert_eq!(field.len(), 26, "{:?}", pair[1]);
        assert_eq!(fortran_list_real(x), field, "{:e}", x);
        let k = if !x.is_finite() {
            2
        } else if field.ends_with("     ") {
            0
        } else {
            1
        };
        kinds[k] += 1;
        if x.is_sign_negative() {
            kinds[3] += 1;
        }
    }
    assert_eq!(lines.len() / 2, 2025);
    eprintln!("{kinds:?}");
    assert!(
        kinds[0] >= 500 && kinds[1] >= 500 && kinds[2] == 3,
        "{kinds:?}"
    );
    assert!(kinds[3] >= 1000, "{kinds:?}");
}

#[test]
fn the_fixed_range_ends_where_gfortrans_does() {
    // Rounded to 17 digits, 0.1 - 1 ulp stays below 0.1 and 10^17 is not
    // below 10^17.
    assert_eq!(fortran_list_real(0.1), "  0.10000000000000001     ");
    assert_eq!(
        fortran_list_real(f64::from_bits(0.1f64.to_bits() - 1)),
        "   9.9999999999999992E-002"
    );
    assert_eq!(
        fortran_list_real(99_999_999_999_999_984.0),
        "   99999999999999984.     "
    );
    assert_eq!(fortran_list_real(1e17), "   1.0000000000000000E+017");
    assert_eq!(fortran_list_real(-0.0), "  -0.0000000000000000     ");
}
