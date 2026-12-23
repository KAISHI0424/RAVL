//! The stability-derivative listings of AVL's `ST` and `SM` commands
//! (`DERMATS`'s and `DERMATM`'s own text output in aoutput.f), as the text
//! AVL prints after the total-forces listing.

use volar_io::fortran_fmt::fortran_f;

use crate::dermats::{ForceDerivatives, MomentDerivatives, StabilitySummary, VariableDerivative};
use crate::outtot::byte_field;
use crate::tpforc::FarFieldValues;

/// One control or design variable's column of the listing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VariableColumn<'a> {
    /// `DNAME` or `GNAME` (the first 12 bytes print).
    pub name: &'a str,
    /// The force and moment derivatives.
    pub derivs: VariableDerivative,
    /// `CDFF_D` / `SPANEF_D` (or `_G`): the Trefftz-plane drag and span
    /// efficiency derivatives.
    pub far_field: FarFieldValues,
}

/// `F11.6`.
pub(crate) fn f11(x: f64) -> String {
    fortran_f(x, 11, 6)
}

/// `I2.2`: two digits with a leading zero; asterisks past 99.
pub(crate) fn i2(k: usize) -> String {
    if k < 100 {
        format!("{k:02}")
    } else {
        "**".to_string()
    }
}

/// A Fortran record whose repeated group holds at most `repeat` items:
/// the head, then the groups; past `repeat` items the format reverts to
/// the group, so a new line starts with the groups alone.
pub(crate) fn repeated(head: &str, groups: &[String], repeat: usize) -> String {
    let mut out = String::new();
    for (n, chunk) in groups.chunks(repeat).enumerate() {
        if n == 0 {
            out += head;
        }
        out += &chunk.concat();
        out += "\n";
    }
    if groups.is_empty() {
        out += head;
        out += "\n";
    }
    out
}

/// The variable block: the names, the rule, the eight rows. `letter` is
/// `d` (controls, at most 30 a line) or `g` (designs, at most 20).
fn variable_block(
    heads: &[&str; 8],
    columns: &[VariableColumn],
    letter: char,
    repeat: usize,
) -> String {
    let mut out = String::from("\n");
    let names: Vec<String> = columns
        .iter()
        .enumerate()
        .map(|(k, c)| format!("    {} {letter}{} ", byte_field(c.name, 12), i2(k + 1)))
        .collect();
    out += &repeated(&" ".repeat(14), &names, repeat);
    let rules: Vec<String> = columns
        .iter()
        .map(|_| "    ----------------".to_string())
        .collect();
    out += &repeated(&" ".repeat(14), &rules, repeat);
    type Pick = fn(&VariableColumn) -> f64;
    let rows: [(&str, Pick); 8] = [
        ("  CL", |c| c.derivs.cl),
        ("  CY", |c| c.derivs.cy),
        ("  CD", |c| c.derivs.cd),
        ("  Cl", |c| c.derivs.roll),
        ("  Cm", |c| c.derivs.pitch),
        ("  Cn", |c| c.derivs.yaw),
        ("CDff", |c| c.far_field.cd),
        ("   e", |c| c.far_field.spanef),
    ];
    for (head, (label, pick)) in heads.iter().zip(rows) {
        let cells: Vec<String> = columns
            .iter()
            .enumerate()
            .map(|(k, c)| format!(" {label}{letter}{} ={}", i2(k + 1), f11(pick(c))))
            .collect();
        out += &repeated(head, &cells, repeat);
    }
    // Two list-directed WRITE(LU,*) with nothing: empty records.
    out += "\n\n";
    out
}

/// The row heads of DERMATS's listing.
const ST_HEADS: [&str; 8] = [
    " z' force CL |",
    " y  force CY |",
    " x  force CD |",
    " x' mom.  Cl'|",
    " y  mom.  Cm |",
    " z' mom.  Cn'|",
    " Trefftz drag|",
    " span eff.   |",
];

/// The row heads of DERMATM's listing.
const SM_HEADS: [&str; 8] = [
    " z force     |",
    " y force     |",
    " x force     |",
    " roll  x mom.|",
    " pitch y mom.|",
    " yaw   z mom.|",
    " Trefftz drag|",
    " span eff.   |",
];

/// What sets DERMATS's and DERMATM's listings apart.
struct Layout {
    /// The title and the blank lines up to the alpha, beta heads.
    intro: &'static str,
    /// The heads of the rate columns.
    rates: [&'static str; 3],
    /// The row heads.
    heads: &'static [&'static str; 8],
}

/// The listing both routines print: the derivatives by alpha and beta,
/// by the three rates, by each control and design variable, then the
/// neutral point and the spiral parameter.
fn derivatives_text(
    layout: &Layout,
    force: &ForceDerivatives,
    moment: &MomentDerivatives,
    controls: &[VariableColumn],
    designs: &[VariableColumn],
    summary: &StabilitySummary,
) -> String {
    let h = layout.heads;
    let six = [
        (h[0], "CL", force.cl),
        (h[1], "CY", force.cy),
        (h[2], "CD", force.cd),
        (h[3], "Cl", moment.cl),
        (h[4], "Cm", moment.cm),
        (h[5], "Cn", moment.cn),
    ];
    let mut out = String::from(layout.intro);
    out += &format!(
        "{}    {:>16}    {:>16}\n{}    ----------------    ----------------\n",
        " ".repeat(14),
        "alpha",
        "beta",
        " ".repeat(14)
    );
    for (head, q, d) in &six {
        out += &format!(
            "{head}    {q}a ={}    {q}b ={}\n",
            f11(d.alpha),
            f11(d.beta)
        );
    }
    let [p, q, r] = layout.rates;
    out += &format!(
        "\n{}    {p:>16}    {q:>16}    {r:>16}\n{}    ----------------    ----------------    ----------------\n",
        " ".repeat(14),
        " ".repeat(14)
    );
    for (head, q, d) in &six {
        out += &format!(
            "{head}    {q}p ={}    {q}q ={}    {q}r ={}\n",
            f11(d.p),
            f11(d.q),
            f11(d.r)
        );
    }
    if !controls.is_empty() {
        out += &variable_block(h, controls, 'd', 30);
    }
    if !designs.is_empty() {
        out += &variable_block(h, designs, 'g', 20);
    }
    if let Some(xnp) = summary.neutral_point {
        out += &format!("\n Neutral point  Xnp ={}\n", f11(xnp));
    }
    if let Some(bb) = summary.spiral {
        out += &format!(
            "\n Clb Cnr / Clr Cnb  ={}    (  > 1 if spirally stable )\n",
            f11(bb)
        );
    }
    out
}

/// DERMATS's text: the stability-axis derivatives by alpha and beta, by
/// the three rates, by each control and design variable (when there are
/// any), then the neutral point (when `CL_AL` is not zero) and the spiral
/// parameter (when AVL computes one). It follows OUTTOT's listing in the
/// `ST` output ([`crate::outtot::total_forces_text`]).
// Ported from AVL 3.52 aoutput.f: DERMATS (the text output)
#[must_use]
pub fn stability_derivatives_text(
    force: &ForceDerivatives,
    moment: &MomentDerivatives,
    controls: &[VariableColumn],
    designs: &[VariableColumn],
    summary: &StabilitySummary,
) -> String {
    let layout = Layout {
        intro: "\n Stability-axis derivatives...\n\n",
        rates: ["roll rate  p'", "pitch rate  q'", "yaw rate  r'"],
        heads: &ST_HEADS,
    };
    derivatives_text(&layout, force, moment, controls, designs, summary)
}

/// DERMATM's text (the `SM` command): the same listing as DERMATS's with
/// the moments about the body axes ([`crate::BodyMomentDerivatives`]),
/// its own row heads, no blank line before the alpha, beta heads and the
/// rates unprimed. The control and design columns' `derivs` are
/// DERMATM's (`roll`, `pitch`, `yaw` about the body axes), and the design
/// block prints the `CDg*` row that AVL's machine-readable listing leaves
/// out.
// Ported from AVL 3.52 aoutput.f: DERMATM (the text output)
#[must_use]
pub fn body_moment_derivatives_text(
    force: &ForceDerivatives,
    moment: &MomentDerivatives,
    controls: &[VariableColumn],
    designs: &[VariableColumn],
    summary: &StabilitySummary,
) -> String {
    let layout = Layout {
        intro: "\n Derivatives...\n",
        rates: ["roll rate  p", "pitch rate  q", "yaw rate  r"],
        heads: &SM_HEADS,
    };
    derivatives_text(&layout, force, moment, controls, designs, summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dermats::StabilityDeriv;

    fn d(x: f64) -> StabilityDeriv {
        StabilityDeriv {
            alpha: x,
            beta: -x,
            p: 2.0 * x,
            q: 3.0 * x,
            r: -4.0 * x,
        }
    }

    fn column(name: &str, x: f64) -> VariableColumn<'_> {
        VariableColumn {
            name,
            derivs: VariableDerivative {
                cl: x,
                cy: x,
                cd: x,
                roll: x,
                pitch: x,
                yaw: x,
            },
            far_field: FarFieldValues {
                cl: 0.0,
                cy: 0.0,
                cd: x,
                spanef: x,
            },
        }
    }

    fn listing(controls: &[VariableColumn], designs: &[VariableColumn]) -> String {
        let force = ForceDerivatives {
            cl: d(1.0),
            cy: d(0.5),
            cd: d(0.25),
        };
        let moment = MomentDerivatives {
            cl: d(-1.0),
            cm: d(0.125),
            cn: d(2.0),
        };
        let summary = StabilitySummary {
            neutral_point: Some(0.5),
            spiral: None,
        };
        stability_derivatives_text(&force, &moment, controls, designs, &summary)
    }

    #[test]
    fn two_digit_indices() {
        assert_eq!(i2(1), "01");
        assert_eq!(i2(30), "30");
        assert_eq!(i2(99), "99");
        assert_eq!(i2(100), "**");
    }

    #[test]
    fn the_rate_block_and_the_summary_lines() {
        let text = listing(&[], &[]);
        assert!(text.contains(
            " z' force CL |    CLp =   2.000000    CLq =   3.000000    CLr =  -4.000000\n"
        ));
        assert!(text.contains(" x' mom.  Cl'|    Cla =  -1.000000    Clb =   1.000000\n"));
        // No variable blocks: straight from the rates to the neutral point.
        assert!(text.ends_with("Cnr =  -8.000000\n\n Neutral point  Xnp =   0.500000\n"));
        assert!(!text.contains("spirally"));
    }

    #[test]
    fn names_print_in_twelve_bytes_and_rows_number_the_variables() {
        let cols = [column("a_long_control_name", 0.5), column("rud", -0.25)];
        let text = listing(&cols, &[column("twist", 1.0)]);
        assert!(text.contains("\n                  a_long_contr d01     rud          d02 \n"));
        assert!(text.contains(" span eff.   |    ed01 =   0.500000    ed02 =  -0.250000\n"));
        assert!(text.contains(" Trefftz drag| CDffg01 =   1.000000\n"));
        assert!(text.contains("    eg01 =   1.000000\n\n\n\n Neutral point"));
    }

    #[test]
    fn the_sm_listing_has_its_own_heads_and_no_blank_before_alpha() {
        let force = ForceDerivatives {
            cl: d(1.0),
            cy: d(0.5),
            cd: d(0.25),
        };
        let moment = MomentDerivatives {
            cl: d(-1.0),
            cm: d(0.125),
            cn: d(2.0),
        };
        let summary = StabilitySummary {
            neutral_point: None,
            spiral: Some(1.5),
        };
        let text =
            body_moment_derivatives_text(&force, &moment, &[], &[column("twist", 1.0)], &summary);
        assert!(text.starts_with(
            "\n Derivatives...\n                             alpha                beta\n                  ----------------    ----------------\n z force     |    CLa =   1.000000    CLb =  -1.000000\n"
        ));
        assert!(text.contains(
            "\n                      roll rate  p       pitch rate  q         yaw rate  r\n"
        ));
        assert!(text.contains(" roll  x mom.|    Clp =  -2.000000"));
        assert!(text.contains(" x force     |   CDg01 =   1.000000\n"));
        assert!(!text.contains("Neutral point"));
        assert!(
            text.ends_with(
                "\n\n\n Clb Cnr / Clr Cnb  =   1.500000    (  > 1 if spirally stable )\n"
            )
        );
        // The same numbers in the ST layout differ only in the heads.
        let st = stability_derivatives_text(&force, &moment, &[], &[], &summary);
        assert!(st.starts_with("\n Stability-axis derivatives...\n\n"));
        assert!(st.contains(" x' mom.  Cl'|    Clp =  -2.000000"));
    }

    #[test]
    fn more_than_thirty_controls_wrap_like_fortran() {
        let names: Vec<String> = (0..31).map(|k| format!("c{k}")).collect();
        let cols: Vec<VariableColumn> = names.iter().map(|n| column(n, 0.0)).collect();
        let text = listing(&cols, &[]);
        let cl: Vec<&str> = text
            .lines()
            .skip_while(|l| !l.starts_with(" z' force CL |   CLd01"))
            .take(2)
            .collect();
        assert_eq!(cl[0].matches("CLd").count(), 30);
        assert_eq!(cl[1], "   CLd31 =   0.000000");
    }
}
