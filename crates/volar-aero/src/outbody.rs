//! The body-force listing of AVL's `FB` command (`OUTBODY` in
//! aoutput.f), as the text AVL prints: the run case's state, then one line
//! per body with its size and the forces BDFORC gives it.

use volar_geom::mesh::Body;
use volar_io::fortran_fmt::{fortran_f, fortran_g, fortran_i};

use crate::bdforc::BodyForce;
use crate::exec::AxisOptions;
use crate::outtot::{TotalForceValues, axis_type, byte_field};
use crate::sfforc::References;

/// The rule above and below the listing.
const RULE: &str = " ---------------------------------------------------------------";

/// One body's line of the listing.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyForceRow<'a> {
    /// `BTITLE` (the first 40 bytes, leading and trailing blanks left out
    /// as AVL's `STRIP` does).
    pub name: &'a str,
    /// `ELBDY`, `SRFBDY`, `VOLBDY`.
    pub length: f64,
    pub surface_area: f64,
    pub volume: f64,
    /// `CLBDY`, `CDBDY`, `CMBDY(2)`, `CFBDY(2)`.
    pub cl: f64,
    pub cd: f64,
    pub cm: f64,
    pub cy: f64,
    /// `DIR*CMBDY(3)` and `DIR*CMBDY(1)`.
    pub cn: f64,
    pub cl_roll: f64,
}

/// A body's line from its geometry and its forces; `dir` is AVL's `DIR`.
#[must_use]
pub fn body_force_row<'a>(body: &'a Body, force: &BodyForce, dir: f64) -> BodyForceRow<'a> {
    BodyForceRow {
        name: &body.name,
        length: body.length,
        surface_area: body.surface_area,
        volume: body.volume,
        cl: force.cl,
        cd: force.cd,
        cm: force.cm.y,
        cy: force.cf.y,
        cn: dir * force.cm.z,
        cl_roll: dir * force.cm.x,
    }
}

/// What the listing says about the run case: the reference values, the
/// axes and the run case's title.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyForceHeader<'a> {
    /// `SREF`, `CREF`, `BREF`.
    pub refs: References,
    /// `XYZREF`.
    pub xyz_ref: [f64; 3],
    /// The axes (`GETSA`).
    pub axes: AxisOptions,
    /// `RTITLE`: the run case's title (`CHARACTER*40`).
    pub run_title: &'a str,
}

/// OUTBODY's text. The state lines take OUTTOT's numbers (`state`'s
/// alpha, beta, Mach and rates; only those are read): OUTBODY prints the
/// same values, and `q'c/2V` as `qc/2V`, since the pitch rate is the same
/// about both axes. With no bodies the listing has its heads and no rows.
// Ported from AVL 3.52 aoutput.f: OUTBODY
#[must_use]
pub fn body_forces_text(
    head: &BodyForceHeader,
    state: &TotalForceValues,
    rows: &[BodyForceRow],
) -> String {
    let f = fortran_f;
    let (r, x, v) = (head.refs, head.xyz_ref, state);
    let mut out = format!("{RULE}\n");
    out += " Body Forces (referred to Sref,Cref,Bref about Xref,Yref,Zref)\n";
    out += &format!(" {}\n\n", axis_type(head.axes));
    out += &format!(
        "  Sref ={}   Cref ={}   Bref ={}\n",
        fortran_g(r.sref, 12, 4),
        f(r.cref, 10, 4),
        f(r.bref, 10, 4)
    );
    out += &format!(
        "  Xref =  {}   Yref ={}   Zref ={}\n",
        f(x[0], 10, 4),
        f(x[1], 10, 4),
        f(x[2], 10, 4)
    );
    out += &format!("\n Run case: {}\n", byte_field(head.run_title, 40));
    out += &format!(
        "  Alpha ={}     pb/2V ={}     p'b/2V ={}\n",
        f(v.alpha, 10, 5),
        f(v.pb2v, 10, 5),
        f(v.pb2v_s, 10, 5)
    );
    out += &format!(
        "  Beta  ={}     qc/2V ={}     q'c/2V ={}\n",
        f(v.beta, 10, 5),
        f(v.qc2v, 10, 5),
        f(v.qc2v, 10, 5)
    );
    out += &format!(
        "  Mach  ={}     rb/2V ={}     r'b/2V ={}\n",
        f(v.mach, 10, 3),
        f(v.rb2v, 10, 5),
        f(v.rb2v_s, 10, 5)
    );
    // FORMAT (/): two empty records.
    out += "\n\n";
    out += " Ibdy       Length        Asurf          Vol          CL          CD          Cm          CY          Cn          Cl\n";
    for (ib, row) in rows.iter().enumerate() {
        let name = byte_field(row.name, 40);
        out += &format!(
            " {} {} {} {}",
            fortran_i(ib as i64 + 1, 4),
            f(row.length, 12, 6),
            f(row.surface_area, 12, 6),
            f(row.volume, 12, 6)
        );
        for c in [row.cl, row.cd, row.cm, row.cy, row.cn, row.cl_roll] {
            out += &f(c, 12, 6);
        }
        out += &format!("   {}\n", name.trim_matches(' '));
    }
    out += RULE;
    out += "\n";
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(run_title: &str) -> BodyForceHeader<'_> {
        BodyForceHeader {
            refs: References {
                sref: 9.0,
                cref: 0.9,
                bref: 10.0,
            },
            xyz_ref: [0.65, 0.0, -0.125],
            axes: AxisOptions::default(),
            run_title,
        }
    }

    fn row(name: &str, x: f64) -> BodyForceRow<'_> {
        BodyForceRow {
            name,
            length: 24.5,
            surface_area: 135.25,
            volume: 63.0,
            cl: x,
            cd: 2.0 * x,
            cm: -x,
            cy: 0.0,
            cn: 4.0 * x,
            cl_roll: -0.0,
        }
    }

    fn state() -> TotalForceValues {
        TotalForceValues {
            alpha: 2.5,
            pb2v: 0.125,
            pb2v_s: -0.25,
            beta: -1.0,
            qc2v: 0.0625,
            mach: 0.3,
            rb2v: 0.5,
            rb2v_s: 0.75,
            // Not printed.
            cl: 99.0,
            ..TotalForceValues::default()
        }
    }

    #[test]
    fn no_bodies_gives_the_heads_alone() {
        let text = body_forces_text(&head("cruise"), &state(), &[]);
        let want = [
            RULE,
            " Body Forces (referred to Sref,Cref,Bref about Xref,Yref,Zref)",
            " Standard axis orientation,  X fwd, Z down         ",
            "",
            "  Sref =   9.000       Cref =    0.9000   Bref =   10.0000",
            "  Xref =      0.6500   Yref =    0.0000   Zref =   -0.1250",
            "",
            " Run case: cruise                                  ",
            "  Alpha =   2.50000     pb/2V =   0.12500     p'b/2V =  -0.25000",
            "  Beta  =  -1.00000     qc/2V =   0.06250     q'c/2V =   0.06250",
            "  Mach  =     0.300     rb/2V =   0.50000     r'b/2V =   0.75000",
            "",
            "",
            " Ibdy       Length        Asurf          Vol          CL          CD          Cm          CY          Cn          Cl",
            RULE,
        ]
        .join("\n")
            + "\n";
        assert_eq!(text, want);
    }

    #[test]
    fn a_row_per_body_with_the_name_stripped_and_cut_at_40_bytes() {
        let long = format!("  {}", "n".repeat(45));
        let rows = [row(" Fuse pod ", 0.001), row(&long, -0.5)];
        let text = body_forces_text(&head("x"), &state(), &rows);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[14],
            "    1    24.500000   135.250000    63.000000    0.001000    0.002000   -0.001000    0.000000    0.004000   -0.000000   Fuse pod"
        );
        assert!(lines[15].starts_with("    2 "));
        assert!(lines[15].ends_with(&format!("   {}", "n".repeat(38))));
        assert_eq!(lines[16], RULE);
        assert_eq!(lines.len(), 17);
    }

    #[test]
    fn the_row_takes_bdforcs_components_with_the_axes_sign() {
        use volar_geom::Vec3;
        let body = Body {
            name: "pod".into(),
            first_node: 0,
            n_nodes: 3,
            length: 2.0,
            surface_area: 3.0,
            volume: 4.0,
            stray_after: false,
        };
        let force = BodyForce {
            cf: Vec3::new(10.0, 20.0, 30.0),
            cm: Vec3::new(1.0, 2.0, 3.0),
            cl: 5.0,
            cd: 6.0,
            cy: 7.0,
            dcp: Vec::new(),
            u: std::array::from_fn(|_| crate::sfforc::LoadsDeriv::ZERO),
        };
        let r = body_force_row(&body, &force, -1.0);
        assert_eq!((r.length, r.surface_area, r.volume), (2.0, 3.0, 4.0));
        // CLBDY, CDBDY, CMBDY(2), CFBDY(2) (not CYBDY), DIR*CMBDY(3), DIR*CMBDY(1).
        assert_eq!(
            [r.cl, r.cd, r.cm, r.cy, r.cn, r.cl_roll],
            [5.0, 6.0, 2.0, 20.0, -3.0, -1.0]
        );
        let g = body_force_row(&body, &force, 1.0);
        assert_eq!((g.cn, g.cl_roll), (3.0, 1.0));
    }
}
