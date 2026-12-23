//! Fortran-style number formatting, so VOLAR can print the same text as AVL.
//!
//! Follows gfortran's output for the edit descriptors AVL uses.

/// Format `value` like Fortran's `Gw.d` edit descriptor (as gfortran prints it).
///
/// - Values that round to between 0.1 and 10^d (with `d` significant digits) use
///   fixed notation with `d` significant digits, right-justified in `w - 4`
///   characters and followed by 4 blanks: `1.350`, `0.2239`, `1358.` (`G12.4`).
/// - Zero prints as `0.000` (or `-0.000` for negative zero) the same way.
/// - Other values use `Ew.d` notation: `0.2463E-01`, `-0.9703E-04`, `0.1701E+06`.
/// - A value that does not fit prints as `w` asterisks.
///
/// The tests' expected strings were checked against gfortran 13.
pub fn fortran_g(value: f64, w: usize, d: usize) -> String {
    assert!(d >= 1 && w > 4, "Gw.d needs d >= 1 and w > 4");
    let sign = if value.is_sign_negative() { "-" } else { "" };
    if value.is_nan() {
        return format!("{:>w$}", "NaN");
    }
    if value.is_infinite() {
        let text = if w >= 8 + sign.len() {
            "Infinity"
        } else {
            "Inf"
        };
        return format!("{:>w$}", format!("{sign}{text}"));
    }
    let abs = value.abs();
    if abs == 0.0 {
        return fixed(format!("{sign}{:.*}", d - 1, 0.0), w);
    }
    // The decimal exponent of the value rounded to d significant digits.
    let sci = format!("{:.*e}", d - 1, abs);
    let (mantissa, exponent) = sci.split_once('e').expect("Rust's {:e} output has an 'e'");
    let x: i32 = exponent
        .parse()
        .expect("Rust's {:e} exponent is an integer");
    let digits = d as i32;
    if (-1..digits).contains(&x) {
        let decimals = (digits - 1 - x) as usize;
        let mut body = format!("{sign}{abs:.decimals$}");
        if decimals == 0 {
            body.push('.');
        }
        fixed(body, w)
    } else {
        let mantissa: String = mantissa.chars().filter(char::is_ascii_digit).collect();
        let e = x + 1;
        let e_sign = if e < 0 { '-' } else { '+' };
        let exp = if e.abs() <= 99 {
            format!("E{e_sign}{:02}", e.abs())
        } else {
            format!("{e_sign}{:03}", e.abs())
        };
        let mut body = format!("{sign}0.{mantissa}{exp}");
        if body.len() > w {
            body = drop_leading_zero(&body);
        }
        if body.len() > w {
            "*".repeat(w)
        } else {
            format!("{body:>w$}")
        }
    }
}

/// Format `value` like Fortran's `Fw.d` edit descriptor (as gfortran prints
/// it): `d` decimals, right-justified in `w` characters; the leading zero of
/// a value below 1 is dropped when it is the only thing that does not fit,
/// and a value that still does not fit prints as `w` asterisks. A negative
/// value that rounds to zero keeps its sign (`-0.0000`).
pub fn fortran_f(value: f64, w: usize, d: usize) -> String {
    if value.is_nan() {
        return format!("{:>w$}", "NaN");
    }
    if value.is_infinite() {
        let sign = if value < 0.0 { "-" } else { "" };
        let text = if w >= 8 + sign.len() {
            "Infinity"
        } else {
            "Inf"
        };
        return format!("{:>w$}", format!("{sign}{text}"));
    }
    let mut body = format!("{value:.d$}");
    if body.len() > w {
        if let Some(rest) = body.strip_prefix("0.") {
            body = format!(".{rest}");
        } else if let Some(rest) = body.strip_prefix("-0.") {
            body = format!("-.{rest}");
        }
    }
    if body.len() > w {
        "*".repeat(w)
    } else {
        format!("{body:>w$}")
    }
}

/// Format `value` like Fortran's `ESw.d` edit descriptor (as gfortran
/// prints it): one nonzero digit before the point, `d` after, and the
/// exponent as `E+dd` (or `+ddd` past 99, the `E` dropped), right-justified
/// in `w` characters: `ES23.15` gives `  1.260000000000000E+03`. Zero
/// prints as `0.000...E+00` with its sign; a value that does not fit
/// prints as `w` asterisks.
pub fn fortran_es(value: f64, w: usize, d: usize) -> String {
    if value.is_nan() {
        return format!("{:>w$}", "NaN");
    }
    if value.is_infinite() {
        let sign = if value < 0.0 { "-" } else { "" };
        let text = if w >= 8 + sign.len() {
            "Infinity"
        } else {
            "Inf"
        };
        return format!("{:>w$}", format!("{sign}{text}"));
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    let abs = value.abs();
    let (mantissa, e) = if abs == 0.0 {
        (format!("{:.d$}", 0.0), 0)
    } else {
        let sci = format!("{abs:.d$e}");
        let (m, x) = sci.split_once('e').expect("Rust's {:e} output has an 'e'");
        (
            m.to_string(),
            x.parse::<i32>()
                .expect("Rust's {:e} exponent is an integer"),
        )
    };
    let e_sign = if e < 0 { '-' } else { '+' };
    let exp = if e.abs() <= 99 {
        format!("E{e_sign}{:02}", e.abs())
    } else {
        format!("{e_sign}{:03}", e.abs())
    };
    let body = format!("{sign}{mantissa}{exp}");
    if body.len() > w {
        "*".repeat(w)
    } else {
        format!("{body:>w$}")
    }
}

/// Format `value` like Fortran's `Ew.d` edit descriptor (as gfortran
/// prints it): `0.` and `d` digits, then the exponent as `E+dd` (or
/// `+ddd` past 99, the `E` dropped), right-justified in `w` characters:
/// `E11.3` gives ` -0.145E+00`. Zero prints as `0.000E+00` with its sign;
/// a value that does not fit prints as `w` asterisks.
pub fn fortran_e(value: f64, w: usize, d: usize) -> String {
    if !value.is_finite() || d == 0 {
        return fortran_es(value, w, d);
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    let abs = value.abs();
    let (digits, e) = if abs == 0.0 {
        ("0".repeat(d), 0)
    } else {
        let sci = format!("{abs:.prec$e}", prec = d - 1);
        let (m, x) = sci.split_once('e').expect("Rust's {:e} output has an 'e'");
        let x: i32 = x.parse().expect("Rust's {:e} exponent is an integer");
        (m.replace('.', ""), x + 1)
    };
    let e_sign = if e < 0 { '-' } else { '+' };
    let exp = if e.abs() <= 99 {
        format!("E{e_sign}{:02}", e.abs())
    } else {
        format!("{e_sign}{:03}", e.abs())
    };
    let body = format!("{sign}0.{digits}{exp}");
    if body.len() > w {
        "*".repeat(w)
    } else {
        format!("{body:>w$}")
    }
}

/// Format a double-precision `value` as gfortran's list-directed output
/// (`WRITE(LU,*)`) prints it after a character item, as AVL's OUTVM writes
/// `'    2Ymin/Bref = ', YMIN`: 17 significant digits in 26 characters.
/// Values that round to between 0.1 and 10^17 (and zero) are fixed
/// notation right-justified in 21 characters and followed by 5 blanks
/// (`   1.0000000000000000     `, `  0.10000000000000001     `); others are
/// `d.dddddddddddddddd` with a three-digit exponent, right-justified in 26
/// (`   9.9999999999999992E-002`). NaN and the infinities are right-justified
/// in 26. Checked against gfortran by the probe `list_real` (T395).
pub fn fortran_list_real(value: f64) -> String {
    const W: usize = 26;
    if !value.is_finite() {
        // fortran_es names NaN and the infinities as gfortran does.
        return fortran_es(value, W, 16);
    }
    let abs = value.abs();
    let sci = format!("{abs:.16e}");
    let (mantissa, x) = sci.split_once('e').expect("Rust's {:e} output has an 'e'");
    let x: i32 = x.parse().expect("Rust's {:e} exponent is an integer");
    if abs == 0.0 || (-1..17).contains(&x) {
        // G25.17's fixed branch gives the 21 characters and 4 blanks.
        return fortran_g(value, W - 1, 17) + " ";
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    let e_sign = if x < 0 { '-' } else { '+' };
    format!("{:>W$}", format!("{sign}{mantissa}E{e_sign}{:03}", x.abs()))
}

/// Format `value` like Fortran's `Iw` edit descriptor: right-justified in `w`
/// characters, or `w` asterisks when it does not fit.
pub fn fortran_i(value: i64, w: usize) -> String {
    let body = value.to_string();
    if body.len() > w {
        "*".repeat(w)
    } else {
        format!("{body:>w$}")
    }
}

/// Right-justify a fixed-notation `body` in `w - 4` characters, then 4 blanks.
/// gfortran's optional zero: `0.5` and `-0.5` print as `.5` and `-.5`
/// when the zero is what does not fit.
fn drop_leading_zero(body: &str) -> String {
    if let Some(rest) = body.strip_prefix("0.") {
        format!(".{rest}")
    } else if let Some(rest) = body.strip_prefix("-0.") {
        format!("-.{rest}")
    } else {
        body.to_string()
    }
}

fn fixed(body: String, w: usize) -> String {
    let field = w - 4;
    let body = if body.len() > field {
        drop_leading_zero(&body)
    } else {
        body
    };
    if body.len() > field {
        "*".repeat(w)
    } else {
        format!("{body:>field$}    ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// E11.3 as AVL's EXEC prints its Newton steps (FORMAT 1905); the
    /// literals are lines of `reference/outputs/plane/avl.log`.
    #[test]
    fn e_format_as_exec_prints_its_steps() {
        let e = |v: f64| fortran_e(v, 11, 3);
        assert_eq!(e(-0.1454959742747311), " -0.145E+00");
        assert_eq!(e(0.9460), "  0.946E+00");
        assert_eq!(e(-7.82e-35), " -0.782E-34");
        assert_eq!(e(1.87e-19), "  0.187E-18");
        assert_eq!(e(-0.0), " -0.000E+00");
        assert_eq!(e(0.0), "  0.000E+00");
        assert_eq!(e(9.9996), "  0.100E+02");
        assert_eq!(e(2.5e-50), "  0.250E-49");
        assert_eq!(e(1.23e-101), "  0.123-100");
        assert_eq!(e(-1.23e100), " -0.123+101");
        assert_eq!(fortran_e(-1.0, 5, 3), "*****");
        assert_eq!(e(f64::NAN), fortran_es(f64::NAN, 11, 3));
    }

    fn g124(v: f64) -> String {
        fortran_g(v, 12, 4)
    }

    #[test]
    fn fixed_notation_between_0_1_and_10_to_the_d() {
        assert_eq!(g124(0.1773), "  0.1773    ");
        assert_eq!(g124(1.350), "   1.350    ");
        assert_eq!(g124(60.0), "   60.00    ");
        assert_eq!(g124(-65.27), "  -65.27    ");
        assert_eq!(g124(1358.0), "   1358.    ");
        assert_eq!(g124(0.1), "  0.1000    ");
    }

    #[test]
    fn zero_keeps_its_sign() {
        assert_eq!(g124(0.0), "   0.000    ");
        assert_eq!(g124(-0.0), "  -0.000    ");
    }

    #[test]
    fn exponent_notation_outside_that_range() {
        assert_eq!(g124(0.02463), "  0.2463E-01");
        assert_eq!(g124(-9.703e-5), " -0.9703E-04");
        assert_eq!(g124(170_112.5), "  0.1701E+06");
        assert_eq!(g124(10_000.0), "  0.1000E+05");
        assert_eq!(g124(1.0e-120), "  0.1000-119");
    }

    #[test]
    fn rounding_decides_the_notation() {
        // Rounds up to 10000 with 4 digits, so it needs exponent notation.
        assert_eq!(g124(9999.7), "  0.1000E+05");
        assert_eq!(g124(9999.4), "   9999.    ");
        // Rounds up to 0.1000, so it stays in fixed notation.
        assert_eq!(g124(0.099996), "  0.1000    ");
        assert_eq!(g124(0.09999), "  0.9999E-01");
        assert_eq!(g124(9.99996), "   10.00    ");
    }

    #[test]
    fn es_like_gfortran() {
        let es = |v: f64| fortran_es(v, 23, 15);
        assert_eq!(es(1260.0), "  1.260000000000000E+03");
        assert_eq!(es(-1.622686143939999E-03), " -1.622686143939999E-03");
        let parsed = |t: &str| t.parse::<f64>().unwrap();
        assert_eq!(
            es(parsed("6.526860000000001E+01")),
            "  6.526860000000001E+01"
        );
        assert_eq!(es(0.0), "  0.000000000000000E+00");
        assert_eq!(es(-0.0), " -0.000000000000000E+00");
        assert_eq!(es(-1.0e30), " -1.000000000000000E+30");
        assert_eq!(es(8.358068962112109E-26), "  8.358068962112109E-26");
        assert_eq!(
            es(parsed("-1.078220193480090E-35")),
            " -1.078220193480090E-35"
        );
        // Rounding carries into the exponent.
        assert_eq!(fortran_es(9.99999, 10, 3), " 1.000E+01");
        // Three-digit exponents drop the E.
        assert_eq!(es(1.5e-300), "  1.500000000000000-300");
        assert_eq!(es(2.0e100), "  2.000000000000000+100");
        assert_eq!(fortran_es(-1.0, 9, 3), "*********");
        assert_eq!(fortran_es(-1.0, 10, 3), "-1.000E+00");
        assert_eq!(fortran_es(-1.0, 11, 3), " -1.000E+00");
        assert_eq!(es(f64::NAN), "                    NaN");
    }

    #[test]
    fn special_values() {
        assert_eq!(g124(f64::NAN), "         NaN");
        assert_eq!(g124(f64::INFINITY), "    Infinity");
        assert_eq!(g124(f64::NEG_INFINITY), "   -Infinity");
    }

    #[test]
    fn overflow_prints_asterisks() {
        assert_eq!(fortran_g(-1234.0, 9, 4), "*********");
    }

    #[test]
    fn g_drops_the_optional_zero_like_gfortran() {
        // Checked against gfortran 13 (G10.4, G10.3, G9.4, G8.4).
        assert_eq!(fortran_g(-0.002659, 10, 4), "-.2659E-02");
        assert_eq!(fortran_g(-0.5, 10, 4), "-.5000    ");
        assert_eq!(fortran_g(-0.12345, 10, 4), "-.1235    ");
        assert_eq!(fortran_g(-5.0, 10, 4), "-5.000    ");
        assert_eq!(fortran_g(-12345.0, 10, 4), "-.1234E+05");
        assert_eq!(fortran_g(-1.0e-12, 10, 4), "-.1000E-11");
        assert_eq!(fortran_g(-1.0e-120, 10, 4), "-.1000-119");
        assert_eq!(fortran_g(-0.002659, 10, 3), "-0.266E-02");
        assert_eq!(fortran_g(-0.002659, 9, 4), "*********");
        assert_eq!(fortran_g(0.5, 8, 4), "********");
        assert_eq!(fortran_g(-0.5, 9, 4), "*********");
    }

    #[test]
    fn fixed_and_integer_like_gfortran() {
        // Checked against gfortran 13 (F10.4, F5.4, I4).
        assert_eq!(fortran_f(0.78, 10, 4), "    0.7800");
        assert_eq!(fortran_f(0.0, 10, 4), "    0.0000");
        assert_eq!(fortran_f(-0.05, 10, 4), "   -0.0500");
        assert_eq!(fortran_f(-0.00001, 10, 4), "   -0.0000");
        assert_eq!(fortran_f(-0.0, 10, 4), "   -0.0000");
        assert_eq!(fortran_f(12345.6789, 10, 4), "12345.6789");
        assert_eq!(fortran_f(123456.0, 10, 4), "**********");
        assert_eq!(fortran_f(-12345.0, 10, 4), "**********");
        assert_eq!(fortran_f(0.5, 5, 4), ".5000");
        assert_eq!(fortran_f(-0.5, 6, 4), "-.5000");
        assert_eq!(fortran_f(f64::NAN, 10, 4), "       NaN");
        assert_eq!(fortran_f(f64::INFINITY, 10, 4), "  Infinity");
        assert_eq!(fortran_f(f64::NEG_INFINITY, 10, 4), " -Infinity");
        assert_eq!(fortran_i(0, 4), "   0");
        assert_eq!(fortran_i(9999, 4), "9999");
        assert_eq!(fortran_i(10000, 4), "****");
        assert_eq!(fortran_i(-999, 4), "-999");
        assert_eq!(fortran_i(-1000, 4), "****");
    }
}
