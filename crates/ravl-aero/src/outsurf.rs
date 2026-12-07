//! The surface-force listing of AVL's `FN` command (`OUTSURF` in
//! aoutput.f), as the text AVL prints: each surface's loads referred to
//! the configuration's reference values, then referred to the surface's
//! own area and mean chord.

use ravl_geom::mesh::Mesh;
use ravl_io::fortran_fmt::{fortran_f, fortran_g, fortran_i};

use crate::exec::{AxisOptions, Solution};
use crate::outtot::{axis_type, byte_field};
use crate::sfforc::{References, surfaces_local};

/// The rule above and below the listing.
const RULE: &str = " ---------------------------------------------------------------";

/// One surface's lines of the listing.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceForceRow<'a> {
    /// `STITLE` (the first 40 bytes, leading and trailing blanks left out
    /// as AVL's `STRIP` does).
    pub name: &'a str,
    /// `SSURF`, `CAVESURF`.
    pub area: f64,
    pub mean_chord: f64,
    /// `CLSURF`, `CDSURF`, `CMSURF(2)`, `CFSURF(2)`.
    pub cl: f64,
    pub cd: f64,
    pub cm: f64,
    pub cy: f64,
    /// `DIR*CMSURF(3)` and `DIR*CMSURF(1)`.
    pub cn: f64,
    pub cl_roll: f64,
    /// `CDVSURF`: the viscous drag (the induced drag printed is
    /// `cd - cdv`).
    pub cdv: f64,
    /// `CL_LSRF`, `CD_LSRF`: lift and drag referred to the surface's own
    /// area and mean chord.
    pub cl_local: f64,
    pub cd_local: f64,
}

/// Every surface's lines from a solution; `dir` is AVL's `DIR`.
///
/// # Panics
/// If `solution` was not solved on `mesh`.
#[must_use]
pub fn surface_force_rows<'a>(
    mesh: &'a Mesh,
    solution: &Solution,
    dir: f64,
) -> Vec<SurfaceForceRow<'a>> {
    assert_eq!(
        solution.surfaces.len(),
        mesh.surfaces.len(),
        "one load per surface"
    );
    let local = surfaces_local(mesh, &solution.strips, &solution.flow);
    mesh.surfaces
        .iter()
        .zip(&solution.surfaces)
        .zip(&solution.surface_cdv)
        .zip(&local)
        .map(|(((sf, l), cdv), loc)| SurfaceForceRow {
            name: &sf.name,
            area: sf.area,
            mean_chord: sf.mean_chord,
            cl: l.cl,
            cd: l.cd,
            cm: l.cm.y,
            cy: l.cf.y,
            cn: dir * l.cm.z,
            cl_roll: dir * l.cm.x,
            cdv: *cdv,
            cl_local: loc.cl,
            cd_local: loc.cd,
        })
        .collect()
}

/// A name as AVL's `STRIP` leaves a `CHARACTER*40` title.
fn stripped(name: &str) -> String {
    byte_field(name, 40).trim_matches(' ').to_string()
}

/// OUTSURF's text, the listing AVL's `FN` command writes. `refs` and
/// `xyz_ref` are `SREF`, `CREF`, `BREF` and `XYZREF`.
// Ported from AVL 3.52 aoutput.f: OUTSURF
#[must_use]
pub fn surface_forces_text(
    refs: References,
    xyz_ref: [f64; 3],
    axes: AxisOptions,
    rows: &[SurfaceForceRow],
) -> String {
    let f = fortran_f;
    let mut out = format!("{RULE}\n");
    out += " Surface Forces (referred to Sref,Cref,Bref about Xref,Yref,Zref)\n";
    out += &format!(" {}\n\n", axis_type(axes));
    out += &format!(
        "     Sref ={}   Cref ={}   Bref ={}\n",
        fortran_g(refs.sref, 12, 4),
        f(refs.cref, 10, 4),
        f(refs.bref, 10, 4)
    );
    out += &format!(
        "     Xref =  {}   Yref ={}   Zref ={}\n\n",
        f(xyz_ref[0], 10, 4),
        f(xyz_ref[1], 10, 4),
        f(xyz_ref[2], 10, 4)
    );
    out += " n      Area      CL      CD      Cm      CY      Cn      Cl     CDi     CDv\n";
    for (n, r) in rows.iter().enumerate() {
        out += &format!("{} {}", fortran_i(n as i64 + 1, 2), f(r.area, 9, 3));
        for c in [r.cl, r.cd, r.cm, r.cy, r.cn, r.cl_roll, r.cd - r.cdv, r.cdv] {
            out += &f(c, 8, 4);
        }
        out += &format!("   {}\n", stripped(r.name));
    }
    out += "\n Surface Forces (referred to Ssurf, Cave about root LE on hinge axis)\n\n";
    out += "   n     Ssurf      Cave       cl       cd      cdv\n";
    for (n, r) in rows.iter().enumerate() {
        out += &format!(
            "  {}{}{} {} {} {}  {}\n",
            fortran_i(n as i64 + 1, 2),
            f(r.area, 10, 3),
            f(r.mean_chord, 10, 3),
            f(r.cl_local, 8, 4),
            f(r.cd_local, 8, 4),
            f(r.cdv * refs.sref / r.area, 8, 4),
            stripped(r.name)
        );
    }
    out += RULE;
    out += "\n";
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFS: References = References {
        sref: 9.0,
        cref: 0.9,
        bref: 10.0,
    };

    fn row(name: &str, x: f64) -> SurfaceForceRow<'_> {
        SurfaceForceRow {
            name,
            area: 4.5,
            mean_chord: 0.9,
            cl: x,
            cd: 0.25 * x,
            cm: -x,
            cy: 0.5,
            cn: -0.0,
            cl_roll: 2.0 * x,
            cdv: 0.06 * x,
            cl_local: 2.0 * x,
            cd_local: 0.5 * x,
        }
    }

    #[test]
    fn the_whole_listing_of_two_surfaces() {
        let rows = [row(" Wing ", 0.5), row("Wing (YDUP)", -0.2)];
        let text = surface_forces_text(REFS, [0.65, 0.0, -0.125], AxisOptions::default(), &rows);
        let want = [
            RULE,
            " Surface Forces (referred to Sref,Cref,Bref about Xref,Yref,Zref)",
            " Standard axis orientation,  X fwd, Z down         ",
            "",
            "     Sref =   9.000       Cref =    0.9000   Bref =   10.0000",
            "     Xref =      0.6500   Yref =    0.0000   Zref =   -0.1250",
            "",
            " n      Area      CL      CD      Cm      CY      Cn      Cl     CDi     CDv",
            " 1     4.500  0.5000  0.1250 -0.5000  0.5000 -0.0000  1.0000  0.0950  0.0300   Wing",
            " 2     4.500 -0.2000 -0.0500  0.2000  0.5000 -0.0000 -0.4000 -0.0380 -0.0120   Wing (YDUP)",
            "",
            " Surface Forces (referred to Ssurf, Cave about root LE on hinge axis)",
            "",
            "   n     Ssurf      Cave       cl       cd      cdv",
            "   1     4.500     0.900   1.0000   0.2500   0.0600  Wing",
            "   2     4.500     0.900  -0.4000  -0.1000  -0.0240  Wing (YDUP)",
            RULE,
        ]
        .join("\n")
            + "\n";
        assert_eq!(text, want);
    }

    #[test]
    fn names_are_cut_at_40_bytes_then_stripped() {
        assert_eq!(stripped("  fin  "), "fin");
        let long = format!(" {}", "x".repeat(50));
        assert_eq!(stripped(&long), "x".repeat(39));
        assert_eq!(stripped("    "), "");
    }
}
