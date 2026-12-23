//! T1551: `[[derived]]` tables in sweep files: the parser, the exact
//! refusals (each naming its line), the expressions' arithmetic and the
//! writer's round trip.

use proptest::prelude::*;
use volar_io::sweep::{Expr, parse_sweep, write_sweep};

const HEAD: &str = "[sweep]\nmodel = 'a.avl'\n\n\
                    [[parameter]]\npath = 'WING.section1.chord'\nvalues = [1, 2]\n\n\
                    [[parameter]]\npath = 'Sref'\nvalues = [10]\n\n";

fn derived(path: &str, expr: &str) -> String {
    format!("{HEAD}[[derived]]\npath = '{path}'\nexpr = '{expr}'\n")
}

#[test]
fn derived_values_follow_their_parameters() {
    let f = parse_sweep(&format!(
        "{}\n[[derived]]\npath = 'Bref'\nexpr = 'Sref / 2'\n",
        derived("WING.section2.chord", "0.45 * WING.section1.chord + 0.02")
    ))
    .unwrap();
    assert_eq!(f.derived.len(), 2);
    assert_eq!(f.derived[0].path, "WING.section2.chord");
    assert_eq!(f.derived[0].text, "0.45 * WING.section1.chord + 0.02");
    assert_eq!(f.derived[0].line, 12);
    assert_eq!(f.derived[1].line, 16);
    let points = f.points();
    assert_eq!(points.len(), 2);
    for row in &points {
        let d = f.derived_values(row).unwrap();
        // Bit for bit the same arithmetic written in Rust.
        assert_eq!(d, [0.45 * row[0] + 0.02, row[1] / 2.0]);
    }
}

#[test]
fn arithmetic_precedence_and_signs() {
    let params = ["x", "xy"];
    let at = |text: &str| {
        Expr::parse(text, &params)
            .unwrap()
            .eval(&[3.0, 5.0])
            .unwrap()
    };
    assert_eq!(at("1 + 2 * 3"), 7.0);
    assert_eq!(at("(1 + 2) * 3"), 9.0);
    assert_eq!(at("8 / 4 / 2"), 1.0);
    assert_eq!(at("10 - 4 - 3"), 3.0);
    assert_eq!(at("-x"), -3.0);
    assert_eq!(at("--x"), 3.0);
    assert_eq!(at("2 * -x"), -6.0);
    // The longest path first: `xy` is not `x` then `y`.
    assert_eq!(at("xy - x"), 2.0);
    assert_eq!(at("1.5e1 + 2E-1"), 15.2);
    assert_eq!(at("  ( ( x ) )  "), 3.0);
    assert_eq!(
        Expr::parse("1 / (x - 3)", &params)
            .unwrap()
            .eval(&[3.0, 0.0]),
        Err("division by zero")
    );
}

#[test]
fn bad_expressions_name_the_expr_line_and_column() {
    for (expr, msg) in [
        ("   ", "expression ends early at column 4"),
        ("1 +", "expression ends early at column 4"),
        ("(1 + 2", "`(` at column 1 is not closed"),
        ("1 2", "unexpected `2` at column 3"),
        ("Srefx", "unexpected `x` at column 5"),
        ("1.2.3", "bad number `1.2.3` at column 1"),
        ("1e999", "bad number `1e999` at column 1"),
        (
            "Bref * 2",
            "`B` at column 1 starts no number, parameter path or `(`",
        ),
        ("2 ^ 3", "unexpected `^` at column 3"),
    ] {
        assert_eq!(
            parse_sweep(&derived("Bref", expr)).unwrap_err().to_string(),
            format!("line 14: `expr`: {msg}"),
            "{expr:?}"
        );
    }
}

#[test]
fn an_empty_expr_is_refused() {
    assert_eq!(
        parse_sweep(&derived("Bref", "")).unwrap_err().to_string(),
        "line 14: `expr` must be a non-empty string"
    );
}

#[test]
fn bad_tables_name_their_line() {
    for (tail, msg) in [
        (
            "[[derived]]\npath = 'Sref'\nexpr = '1'\n",
            "line 12: derived path `Sref` is also a parameter",
        ),
        (
            "[[derived]]\npath = 'Bref'\nexpr = '1'\n\n[[derived]]\npath = 'Bref'\nexpr = '2'\n",
            "line 16: path `Bref` is derived twice",
        ),
        (
            "[[derived]]\nexpr = '1'\n",
            "line 12: [[derived]] needs `path`",
        ),
        (
            "[[derived]]\npath = 'Bref'\n",
            "line 12: [[derived]] needs `expr`",
        ),
    ] {
        let got = parse_sweep(&format!("{HEAD}{tail}"));
        assert_eq!(got.unwrap_err().to_string(), msg, "{tail}");
    }
}

#[test]
fn derived_must_be_tables() {
    assert_eq!(
        parse_sweep(&format!("derived = 3\n{HEAD}"))
            .unwrap_err()
            .to_string(),
        "line 1: `derived` must be [[derived]] tables"
    );
}

#[test]
fn division_by_zero_names_the_derived_line() {
    let f = parse_sweep(&derived("Bref", "Sref / (WING.section1.chord - 2)")).unwrap();
    assert_eq!(f.derived_values(&[1.0, 10.0]).unwrap(), [-10.0]);
    assert_eq!(
        f.derived_values(&[2.0, 10.0]).unwrap_err().to_string(),
        "line 12: `expr` of `Bref` divides by zero"
    );
}

#[test]
fn the_writer_keeps_derived_tables() {
    let f = parse_sweep(&format!(
        "{}\n[output]\ncolumns = ['CL']\n",
        derived("WING.section2.chord", "0.45*WING.section1.chord+0.02")
    ))
    .unwrap();
    let text = write_sweep(&f);
    assert!(
        text.contains(
            "\n[[derived]]\npath = \"WING.section2.chord\"\nexpr = \"0.45*WING.section1.chord+0.02\"\n\n[output]\n"
        ),
        "{text}"
    );
    let g = parse_sweep(&text).unwrap();
    assert_eq!(g.derived.len(), 1);
    assert_eq!(g.derived[0].path, f.derived[0].path);
    assert_eq!(g.derived[0].text, f.derived[0].text);
    assert_eq!(g.derived[0].expr, f.derived[0].expr);
    assert_eq!(g.columns, f.columns);
}

proptest! {
    /// An affine expression of a parameter evaluates as Rust does.
    #[test]
    fn affine_expressions_match_rust(a in -1e3f64..1e3, b in -1e3f64..1e3, x in -1e3f64..1e3) {
        let text = format!("{a:?} * p + {b:?}");
        let e = Expr::parse(&text, &["p"]).unwrap();
        prop_assert_eq!(e.eval(&[x]).unwrap(), a * x + b);
    }
}

/// T1935: `derived_error` is the first point's first dividing derived
/// value, with `derived_values`' error; `None` when none divides and
/// without derived values.
#[test]
fn derived_error_names_the_first_division_by_zero() {
    // WING.section1.chord takes 1 then 2: `1 / (chord - 2)` divides at the
    // second point only; `1 / (chord - 1)` at the first.
    let two = format!(
        "{}\n[[derived]]\npath = 'Bref'\nexpr = '1 / (WING.section1.chord - 1)'\n",
        derived("Cref", "1 / (WING.section1.chord - 2)")
    );
    let f = parse_sweep(&two).unwrap();
    let e = f.derived_error().unwrap();
    // The first point divides in the second derived value (line 16).
    assert_eq!(e, f.derived_values(&f.points()[0]).unwrap_err());
    assert_eq!(e.line, 16);
    assert_eq!(e.message, "`expr` of `Bref` divides by zero");
    let one = parse_sweep(&derived("Cref", "1 / (WING.section1.chord - 2)")).unwrap();
    let e = one.derived_error().unwrap();
    assert_eq!(
        (e.line, e.message.as_str()),
        (12, "`expr` of `Cref` divides by zero")
    );
    let clean = parse_sweep(&derived("Cref", "1 / WING.section1.chord")).unwrap();
    assert_eq!(clean.derived_error(), None);
    let none = parse_sweep(HEAD).unwrap();
    assert_eq!(none.derived_error(), None);
}
