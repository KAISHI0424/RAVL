//! The body-axis derivative listing of AVL's `SB` command (`DERMATB`'s
//! own text output in aoutput.f), as the text AVL prints after the
//! total-forces listing.

use crate::dermatb::{BodyAxisDeriv, BodyAxisDerivatives};
use crate::outst::{f11, i2, repeated};
use crate::outtot::byte_field;

/// The row heads and the coefficient names of the six rows.
const ROWS: [(&str, &str); 6] = [
    (" x force CX  |", "CX"),
    (" y force CY  |", "CY"),
    (" z force CZ  |", "CZ"),
    (" x mom.  Cl  |", "Cl"),
    (" y mom.  Cm  |", "Cm"),
    (" z mom.  Cn  |", "Cn"),
];

/// The rule under a block's column heads, `count` columns wide.
fn rule(count: usize) -> String {
    format!(
        "{}{}\n",
        " ".repeat(14),
        "    ----------------".repeat(count)
    )
}

/// One of the two three-column blocks: the heads, the rule and the six
/// rows; `suffixes` are the variables' letters (`u`, `v`, `w` or `p`, `q`,
/// `r`).
fn state_block(heads: [&str; 3], suffixes: [char; 3], columns: &[BodyAxisDeriv; 3]) -> String {
    let mut out = format!(
        "\n{}    {}    {}    {}\n",
        " ".repeat(14),
        heads[0],
        heads[1],
        heads[2]
    );
    out += &rule(3);
    for (row, (head, q)) in ROWS.iter().enumerate() {
        out += head;
        for (k, c) in columns.iter().enumerate() {
            out += &format!("    {q}{} ={}", suffixes[k], f11(c.rows()[row]));
        }
        out += "\n";
    }
    out
}

/// The variable block: the names, the rule, the six rows. `letter` is `d`
/// (controls, at most 30 a line) or `g` (designs, at most 20).
fn variable_block(
    names: &[&str],
    columns: &[BodyAxisDeriv],
    letter: char,
    repeat: usize,
) -> String {
    let mut out = String::from("\n");
    let heads: Vec<String> = names
        .iter()
        .enumerate()
        .map(|(k, n)| format!("    {} {letter}{} ", byte_field(n, 12), i2(k + 1)))
        .collect();
    out += &repeated(&" ".repeat(14), &heads, repeat);
    let rules: Vec<String> = columns
        .iter()
        .map(|_| "    ----------------".to_string())
        .collect();
    out += &repeated(&" ".repeat(14), &rules, repeat);
    for (row, (head, q)) in ROWS.iter().enumerate() {
        let cells: Vec<String> = columns
            .iter()
            .enumerate()
            .map(|(k, c)| format!("   {q}{letter}{} ={}", i2(k + 1), f11(c.rows()[row])))
            .collect();
        out += &repeated(head, &cells, repeat);
    }
    // Two list-directed WRITE(LU,*) with nothing: empty records.
    out += "\n\n";
    out
}

/// DERMATB's text: the body-axis derivatives by u, v, w, by the three
/// rates and by each control and design variable (when there are any). It
/// follows OUTTOT's listing in the `SB` output
/// ([`crate::outtot::total_forces_text`]). `control_names` and
/// `design_names` are `DNAME` and `GNAME`, one for each column of `m`.
///
/// # Panics
///
/// If a name list and its columns differ in length.
// Ported from AVL 3.52 aoutput.f: DERMATB (the text output)
#[must_use]
pub fn body_axis_derivatives_text(
    m: &BodyAxisDerivatives,
    control_names: &[&str],
    design_names: &[&str],
) -> String {
    assert_eq!(control_names.len(), m.controls.len(), "control names");
    assert_eq!(design_names.len(), m.designs.len(), "design names");
    let mut out = String::from("\n Geometry-axis derivatives...\n");
    out += &state_block(
        ["  axial   vel. u", " sideslip vel. v", "  normal  vel. w"],
        ['u', 'v', 'w'],
        &m.velocity,
    );
    out += &state_block(
        ["    roll rate  p", "   pitch rate  q", "     yaw rate  r"],
        ['p', 'q', 'r'],
        &m.rate,
    );
    if !m.controls.is_empty() {
        out += &variable_block(control_names, &m.controls, 'd', 30);
    }
    if !m.designs.is_empty() {
        out += &variable_block(design_names, &m.designs, 'g', 20);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn col(x: f64) -> BodyAxisDeriv {
        BodyAxisDeriv {
            cx: x,
            cy: 2.0 * x,
            cz: -x,
            cl: 0.5 * x,
            cm: -0.25 * x,
            cn: 4.0 * x,
        }
    }

    fn matrix(n_controls: usize, n_designs: usize) -> BodyAxisDerivatives {
        BodyAxisDerivatives {
            velocity: [col(1.0), col(2.0), col(3.0)],
            rate: [col(-1.0), col(-2.0), col(-3.0)],
            controls: (0..n_controls).map(|k| col(k as f64 / 8.0)).collect(),
            designs: (0..n_designs).map(|k| col(1.0 + k as f64)).collect(),
        }
    }

    #[test]
    fn the_state_blocks_without_variables() {
        let text = body_axis_derivatives_text(&matrix(0, 0), &[], &[]);
        assert_eq!(text.lines().count(), 1 + 1 + 2 * (1 + 2 + 6));
        assert!(text.starts_with(
            "\n Geometry-axis derivatives...\n\n                    axial   vel. u     sideslip vel. v      normal  vel. w\n                  ----------------    ----------------    ----------------\n"
        ));
        assert!(text.contains(
            " y force CY  |    CYu =   2.000000    CYv =   4.000000    CYw =   6.000000\n"
        ));
        assert!(text.contains(
            "\n                      roll rate  p       pitch rate  q         yaw rate  r\n"
        ));
        assert!(text.ends_with(
            " z mom.  Cn  |    Cnp =  -4.000000    Cnq =  -8.000000    Cnr = -12.000000\n"
        ));
    }

    #[test]
    fn names_print_in_twelve_bytes_and_rows_number_the_variables() {
        let text =
            body_axis_derivatives_text(&matrix(2, 1), &["a_long_control_name", "rud"], &["twist"]);
        assert!(text.contains("\n                  a_long_contr d01     rud          d02 \n"));
        assert!(text.contains(
            "                  ----------------    ----------------\n x force CX  |   CXd01 =   0.000000   CXd02 =   0.125000\n"
        ));
        assert!(text.contains(" z mom.  Cn  |   Cnd01 =   0.000000   Cnd02 =   0.500000\n\n\n"));
        assert!(text.contains("\n                  twist        g01 \n"));
        assert!(text.ends_with(" z mom.  Cn  |   Cng01 =   4.000000\n\n\n"));
    }

    #[test]
    fn more_than_twenty_designs_wrap_like_fortran() {
        let names: Vec<String> = (0..21).map(|k| format!("g{k}")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let text = body_axis_derivatives_text(&matrix(0, 21), &[], &refs);
        let cx: Vec<&str> = text
            .lines()
            .skip_while(|l| !l.starts_with(" x force CX  |   CXg01"))
            .take(2)
            .collect();
        assert_eq!(cx[0].matches("CXg").count(), 20);
        assert_eq!(cx[1], "   CXg21 =  21.000000");
    }

    #[test]
    #[should_panic(expected = "control names")]
    fn a_missing_name_is_refused() {
        let _ = body_axis_derivatives_text(&matrix(2, 0), &["one"], &[]);
    }
}
