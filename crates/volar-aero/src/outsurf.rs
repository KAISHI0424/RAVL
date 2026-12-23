//! The surface-force listing of AVL's `FN` command (`OUTSURF` in
//! aoutput.f), as the text AVL prints: each surface's loads referred to
//! the configuration's reference values, then referred to the surface's
//! own area and mean chord; the strip-force listing of the `FS` command
//! (`OUTSTRP`): each surface's loads, then its strips'; and the `CN`
//! command's spanloading file (`OUTCNC`).

use volar_geom::mesh::Mesh;
use volar_io::fortran_fmt::{fortran_f, fortran_g, fortran_i};

use crate::exec::{AxisOptions, Solution};
use crate::outtot::{axis_type, byte_field};
use crate::sfforc::{References, strips_local, surfaces_local};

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
    /// `CYSURF`: the side force in stability axes, which the MRF files
    /// print where the text has `CFSURF(2)`.
    pub cy_stability: f64,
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
            cy_stability: l.cy,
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

/// One strip's line of the `FS` listing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripForceRow {
    /// `RLE`: the leading edge at the strip's middle.
    pub le: [f64; 3],
    /// `CHORD` and `WSTRIP*CHORD`.
    pub chord: f64,
    pub area: f64,
    /// `CNC`: the spanloading `c cl` (over `CREF`'s units).
    pub cnc: f64,
    /// `DWWAKE`: the wake downwash, printed as the induced angle `ai`.
    pub dwwake: f64,
    /// `CLT_LSTRP` (printed `cl_norm`), `CL_LSTRP`, `CD_LSTRP`,
    /// `CDV_LSTRP`, `CMC4_LSTRP`, `CMLE_LSTRP`.
    pub cl_perp: f64,
    pub cl: f64,
    pub cd: f64,
    pub cdv: f64,
    pub cm_c4: f64,
    pub cm_le: f64,
}

impl StripForceRow {
    /// The centre of pressure as the MRF file writes it: `0.25 -
    /// cm_c4/cl`, or 999 when `cl` is zero (no bounds applied).
    #[must_use]
    pub fn xcp_raw(&self) -> f64 {
        if self.cl != 0.0 {
            0.25 - self.cm_c4 / self.cl
        } else {
            999.0
        }
    }

    /// The centre of pressure as a part of the chord, as OUTSTRP prints
    /// it: `0.25 - cm_c4/cl`, or 999 when `cl` is zero or the point lies
    /// outside (-1, 2).
    #[must_use]
    pub fn xcp(&self) -> f64 {
        let xcp = self.xcp_raw();
        if xcp < 2.0 && xcp > -1.0 { xcp } else { 999.0 }
    }
}

/// One surface's block of the `FS` listing.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceStrips<'a> {
    /// The surface's loads ([`surface_force_rows`]); its `name` prints in
    /// 40 bytes as `STITLE` holds it.
    pub surface: SurfaceForceRow<'a>,
    /// `NK` (chordwise vortices), `NJ` (strips), `JFRST` (the first
    /// strip, from 1).
    pub n_chord: usize,
    pub n_span: usize,
    pub first_strip: usize,
    /// The strips' lines, `n_span` of them.
    pub strips: Vec<StripForceRow>,
}

/// Every surface's block from a solution at the reference point
/// `xyz_ref`; `dir` is AVL's `DIR`.
///
/// # Panics
/// If `solution` was not solved on `mesh`.
#[must_use]
pub fn strip_force_blocks<'a>(
    mesh: &'a Mesh,
    solution: &Solution,
    xyz_ref: [f64; 3],
    dir: f64,
) -> Vec<SurfaceStrips<'a>> {
    let local = strips_local(mesh, &solution.strips, &solution.flow, xyz_ref);
    let rows: Vec<StripForceRow> = mesh
        .strips
        .iter()
        .enumerate()
        .map(|(j, s)| StripForceRow {
            le: [s.le.x, s.le.y, s.le.z],
            chord: s.chord,
            area: s.width * s.chord,
            cnc: solution.strips[j].cnc,
            dwwake: solution.dwwake[j],
            cl_perp: local[j].cl_perp,
            cl: local[j].cl,
            cd: local[j].cd,
            cdv: solution.strip_cdv[j],
            cm_c4: local[j].cm_c4,
            cm_le: local[j].cm_le,
        })
        .collect();
    mesh.surfaces
        .iter()
        .zip(surface_force_rows(mesh, solution, dir))
        .map(|(sf, surface)| SurfaceStrips {
            surface,
            n_chord: sf.n_chord,
            n_span: sf.n_span,
            first_strip: sf.first_strip + 1,
            strips: rows[sf.first_strip..sf.first_strip + sf.n_span].to_vec(),
        })
        .collect()
}

/// OUTSTRP's text, the listing AVL's `FS` command writes.
///
/// # Panics
/// If a block's `strips` do not number `n_span`.
// Ported from AVL 3.52 aoutput.f: OUTSTRP
#[must_use]
pub fn strip_forces_text(
    refs: References,
    xyz_ref: [f64; 3],
    axes: AxisOptions,
    blocks: &[SurfaceStrips],
) -> String {
    let f = fortran_f;
    let g = |x: f64| fortran_g(x, 12, 5);
    let i = |k: usize, w: usize| fortran_i(k as i64, w);
    let mut out = format!("{RULE}\n Surface and Strip Forces by surface\n");
    out += &format!(
        "\n  Sref ={}   Cref ={}   Bref ={}\n  Xref ={}   Yref ={}   Zref ={}\n",
        g(refs.sref),
        g(refs.cref),
        g(refs.bref),
        g(xyz_ref[0]),
        g(xyz_ref[1]),
        g(xyz_ref[2])
    );
    for (n, b) in blocks.iter().enumerate() {
        assert_eq!(b.strips.len(), b.n_span, "one line per strip");
        let r = &b.surface;
        out += &format!(
            "\n  Surface #{}     {}\n",
            i(n + 1, 2),
            byte_field(r.name, 40)
        );
        out += &format!(
            "     # Chordwise ={}   # Spanwise ={}     First strip ={}\n",
            i(b.n_chord, 3),
            i(b.n_span, 3),
            i(b.first_strip, 3)
        );
        out += &format!(
            "     Surface area Ssurf ={}     Ave. chord Cave ={}\n",
            f(r.area, 12, 6),
            f(r.mean_chord, 12, 6)
        );
        out += &format!(
            "\n Forces referred to Sref, Cref, Bref about Xref, Yref, Zref\n {}\n",
            axis_type(axes)
        );
        for (a, x, c, y) in [
            ("CLsurf  =", r.cl, "Clsurf  =", r.cl_roll),
            ("CYsurf  =", r.cy, "Cmsurf  =", r.cm),
            ("CDsurf  =", r.cd, "Cnsurf  =", r.cn),
            ("CDisurf =", r.cd - r.cdv, "CDvsurf =", r.cdv),
        ] {
            out += &format!("     {a}{}     {c}{}\n", f(x, 10, 5), f(y, 10, 5));
        }
        out += &format!(
            "\n Forces referred to Ssurf, Cave \n     CLsurf  ={}     CDsurf  ={}\n",
            f(r.cl_local, 10, 5),
            f(r.cd_local, 10, 5)
        );
        out += "\n Strip Forces referred to Strip Area, Chord\n";
        out += "    j     Xle      Yle      Zle      Chord    Area     c_cl     ai     cl_norm    cl       cd       cdv    cm_c/4     cm_LE   C.P.x/c\n";
        for (jj, s) in b.strips.iter().enumerate() {
            out += &format!("  {}", i(b.first_strip + jj, 4));
            for x in [
                s.le[0], s.le[1], s.le[2], s.chord, s.area, s.cnc, s.dwwake, s.cl_perp, s.cl, s.cd,
                s.cdv, s.cm_c4, s.cm_le,
            ] {
                out += " ";
                out += &f(x, 8, 4);
            }
            out += " ";
            out += &f(s.xcp(), 8, 3);
            out += "\n";
        }
    }
    out += RULE;
    out += "\n";
    out
}

/// One strip's line of the `CN` spanloading file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpanloadRow {
    /// The strip's first vortex's bound-leg midpoint `(RV1 + RV2)/2`.
    pub mid: [f64; 3],
    /// `CNC`, `CL_LSTRP`, `CHORD`, `WSTRIP` and `WSTRIP*CHORD`.
    pub cnc: f64,
    pub cl: f64,
    pub chord: f64,
    pub width: f64,
    pub area: f64,
}

impl SpanloadRow {
    /// The eight numbers in the file's order.
    #[must_use]
    pub fn values(&self) -> [f64; 8] {
        [
            self.mid[0],
            self.mid[1],
            self.mid[2],
            self.cnc,
            self.cl,
            self.chord,
            self.width,
            self.area,
        ]
    }
}

/// Every strip's line from a solution at the reference point `xyz_ref`.
///
/// # Panics
/// If `solution` was not solved on `mesh`, or a strip has no vortex.
#[must_use]
pub fn spanload_rows(mesh: &Mesh, solution: &Solution, xyz_ref: [f64; 3]) -> Vec<SpanloadRow> {
    let local = strips_local(mesh, &solution.strips, &solution.flow, xyz_ref);
    mesh.strips
        .iter()
        .enumerate()
        .map(|(j, s)| {
            assert!(s.n_vortices > 0, "a strip has vortices");
            let v = &mesh.vortices[s.first_vortex];
            SpanloadRow {
                mid: [
                    0.5 * (v.left.x + v.right.x),
                    0.5 * (v.left.y + v.right.y),
                    0.5 * (v.left.z + v.right.z),
                ],
                cnc: solution.strips[j].cnc,
                cl: local[j].cl,
                chord: s.chord,
                width: s.width,
                area: s.width * s.chord,
            }
        })
        .collect()
}

/// OUTCNC's text, the spanloading file AVL's `CN` command writes (its
/// "full" form, the only one AVL 3.52 writes): one line of eight `F12.6`
/// numbers per strip, no heading.
// Ported from AVL 3.52 aoutput.f: OUTCNC
#[must_use]
pub fn spanload_text(rows: &[SpanloadRow]) -> String {
    let mut out = String::new();
    for r in rows {
        // FORMAT (8(F12.6,1X)): the last blank is not written.
        let fields: Vec<String> = r.values().iter().map(|x| fortran_f(*x, 12, 6)).collect();
        out += &fields.join(" ");
        out += "\n";
    }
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
            cy_stability: 0.5,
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

    fn strip(cl: f64, cm_c4: f64) -> StripForceRow {
        StripForceRow {
            le: [0.5, -1.25, 0.0],
            chord: 0.75,
            area: 0.1875,
            cnc: 0.5,
            dwwake: -0.0625,
            cl_perp: 1.5,
            cl,
            cd: 0.03,
            cdv: 0.0,
            cm_c4,
            cm_le: -0.4,
        }
    }

    #[test]
    fn the_centre_of_pressure_falls_back_to_999() {
        assert_eq!(strip(1.0, -0.05).xcp(), 0.3);
        assert_eq!(strip(0.0, -0.05).xcp(), 999.0);
        // 0.25 + 1.75 = 2.0 is outside; 0.25 + 1.5 inside.
        assert_eq!(strip(1.0, -1.75).xcp(), 999.0);
        assert_eq!(strip(1.0, -1.5).xcp(), 1.75);
        // 0.25 - 1.25 = -1.0 is outside too.
        assert_eq!(strip(1.0, 1.25).xcp(), 999.0);
        assert_eq!(strip(1.0, 1.0).xcp(), -0.75);
    }

    #[test]
    fn the_strip_listing_of_one_surface() {
        let block = SurfaceStrips {
            surface: row("Wing", 0.5),
            n_chord: 8,
            n_span: 2,
            first_strip: 13,
            strips: vec![strip(1.0, -0.05), strip(0.0, 0.0)],
        };
        let text = strip_forces_text(REFS, [0.65, 0.0, -0.125], AxisOptions::default(), &[block]);
        let want = [
            RULE,
            " Surface and Strip Forces by surface",
            "",
            "  Sref =  9.0000       Cref = 0.90000       Bref =  10.000    ",
            "  Xref = 0.65000       Yref =  0.0000       Zref =-0.12500    ",
            "",
            "  Surface # 1     Wing                                    ",
            "     # Chordwise =  8   # Spanwise =  2     First strip = 13",
            "     Surface area Ssurf =    4.500000     Ave. chord Cave =    0.900000",
            "",
            " Forces referred to Sref, Cref, Bref about Xref, Yref, Zref",
            " Standard axis orientation,  X fwd, Z down         ",
            "     CLsurf  =   0.50000     Clsurf  =   1.00000",
            "     CYsurf  =   0.50000     Cmsurf  =  -0.50000",
            "     CDsurf  =   0.12500     Cnsurf  =  -0.00000",
            "     CDisurf =   0.09500     CDvsurf =   0.03000",
            "",
            " Forces referred to Ssurf, Cave ",
            "     CLsurf  =   1.00000     CDsurf  =   0.25000",
            "",
            " Strip Forces referred to Strip Area, Chord",
            "    j     Xle      Yle      Zle      Chord    Area     c_cl     ai     cl_norm    cl       cd       cdv    cm_c/4     cm_LE   C.P.x/c",
            "    13   0.5000  -1.2500   0.0000   0.7500   0.1875   0.5000  -0.0625   1.5000   1.0000   0.0300   0.0000  -0.0500  -0.4000    0.300",
            "    14   0.5000  -1.2500   0.0000   0.7500   0.1875   0.5000  -0.0625   1.5000   0.0000   0.0300   0.0000   0.0000  -0.4000  999.000",
            RULE,
        ]
        .join("\n")
            + "\n";
        assert_eq!(text, want);
    }

    #[test]
    fn one_spanloading_line_per_strip() {
        let r = SpanloadRow {
            mid: [0.25, -1.5, 0.0],
            cnc: 1.25,
            cl: -0.5,
            chord: 0.75,
            width: 0.125,
            area: 0.09375,
        };
        let text = spanload_text(&[r, r]);
        let line = "    0.250000    -1.500000     0.000000     1.250000    -0.500000     0.750000     0.125000     0.093750\n";
        assert_eq!(text, format!("{line}{line}"));
        assert_eq!(spanload_text(&[]), "");
    }

    #[test]
    fn names_are_cut_at_40_bytes_then_stripped() {
        assert_eq!(stripped("  fin  "), "fin");
        let long = format!(" {}", "x".repeat(50));
        assert_eq!(stripped(&long), "x".repeat(39));
        assert_eq!(stripped("    "), "");
    }
}
