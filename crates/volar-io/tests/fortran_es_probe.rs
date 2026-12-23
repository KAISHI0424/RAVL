//! T713: `fortran_es` against gfortran. The probe `tools/probes/src/es_format.f90`
//! prints 2020 values (signed zeros, ties, values whose rounding carries into the
//! exponent, subnormals, the largest double, NaN, the infinities, and 2000 values
//! built from integers over exponents -300 to 300) in ES23.15, ES12.4 and ES9.2
//! as the reference AVL build's gfortran writes them. VOLAR's output must be the
//! same, byte for byte, for every row and field.

use volar_io::fortran_fmt::fortran_es;
use volar_testdata::probe_text;

/// The probe's value column (`ES25.16E3`, 17 digits: every double reads back
/// exactly), or NaN and the infinities as gfortran names them.
fn value(field: &str) -> f64 {
    match field.trim() {
        "NaN" => f64::NAN,
        "Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        t => t.parse().unwrap_or_else(|e| panic!("{t:?}: {e}")),
    }
}

#[test]
fn es_fields_are_gfortrans() {
    let text = probe_text("es_format").unwrap().replace("\r\n", "\n");
    let mut rows = 0;
    let mut kinds = [0usize; 4];
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let fields: Vec<&str> = line.split('|').collect();
        assert_eq!(fields.len(), 5, "{line:?}");
        assert_eq!(fields[4], "", "{line:?}");
        let x = value(fields[0]);
        for (field, (w, d)) in fields[1..4].iter().zip([(23, 15), (12, 4), (9, 2)]) {
            assert_eq!(field.len(), w, "{line:?}");
            assert_eq!(&fortran_es(x, w, d), field, "ES{w}.{d} of {x:e}");
        }
        rows += 1;
        // What the rows cover.
        let k = if !x.is_finite() {
            0
        } else if x == 0.0 {
            1
        } else if x.abs() >= 1e100 || x.abs() < 1e-99 {
            2
        } else {
            3
        };
        kinds[k] += 1;
    }
    assert_eq!(rows, 2020);
    // Non-finite, zeros, three-digit exponents, two-digit exponents.
    eprintln!("{kinds:?}");
    assert!(kinds.iter().all(|k| *k >= 2), "{kinds:?}");
}
