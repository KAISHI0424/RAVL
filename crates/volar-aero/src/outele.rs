//! The element-force listing of AVL's `FE` command (`OUTELE` in
//! aoutput.f), as the text AVL prints: each surface's loads, then for each
//! strip its geometry and loads and each of its vortices' loading `dCp`.

use volar_geom::mesh::Mesh;
use volar_io::fortran_fmt::{fortran_f, fortran_i};
use volar_math::Portable;

use crate::exec::{AxisOptions, Solution};
use crate::outsurf::{SurfaceForceRow, surface_force_rows};
use crate::outtot::{axis_type, byte_field};
use crate::sfforc::strips_local;

/// The rule above and below the listing.
const RULE: &str = " ---------------------------------------------------------------";

/// `DTR` as AVL sets it (`PI/180`).
const DTR: f64 = std::f64::consts::PI / 180.0;

/// One vortex's line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementRow {
    /// The bound leg's midpoint `(RV1 + RV2)/2`.
    pub mid: [f64; 3],
    /// `DXV`: the chordwise extent.
    pub dx: f64,
    /// `SLOPEC`: the camber slope at the control point.
    pub slope: f64,
    /// `DCP`: the loading across the surface.
    pub dcp: f64,
}

/// One strip's block.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementStrip {
    /// `RLE`, `CHORD`, `AINC` in degrees, `WSTRIP`, `WSTRIP*CHORD` and the
    /// dihedral `-ATAN2(ENSY, ENSZ)` in degrees.
    pub le: [f64; 3],
    pub chord: f64,
    pub incidence: f64,
    pub width: f64,
    pub area: f64,
    pub dihedral: f64,
    /// `CL_LSTRP`, `CD_LSTRP`, `CDV_LSTRP`, `CN_LSTRP`, `CA_LSTRP`, `CNC`,
    /// `DWWAKE`, `CMLE_LSTRP`, `CMC4_LSTRP`.
    pub cl: f64,
    pub cd: f64,
    pub cdv: f64,
    pub cn: f64,
    pub ca: f64,
    pub cnc: f64,
    pub dwwake: f64,
    pub cm_le: f64,
    pub cm_c4: f64,
    /// The strip's vortices, front to back.
    pub elements: Vec<ElementRow>,
}

/// One surface's block.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementSurface<'a> {
    /// The surface's loads ([`surface_force_rows`]); its `name` prints in
    /// 40 bytes as `STITLE` holds it.
    pub surface: SurfaceForceRow<'a>,
    /// `NK`, `NJ`, `JFRST` (from 1).
    pub n_chord: usize,
    pub n_span: usize,
    pub first_strip: usize,
    /// The strips, `n_span` of them.
    pub strips: Vec<ElementStrip>,
}

/// Every surface's block from a solution at the reference point
/// `xyz_ref`; `dir` is AVL's `DIR`.
///
/// # Panics
/// If `solution` was not solved on `mesh`.
#[must_use]
pub fn element_blocks<'a>(
    mesh: &'a Mesh,
    solution: &Solution,
    xyz_ref: [f64; 3],
    dir: f64,
) -> Vec<ElementSurface<'a>> {
    assert_eq!(
        solution.dcp.len(),
        mesh.vortices.len(),
        "one DCP per vortex"
    );
    let local = strips_local(mesh, &solution.strips, &solution.flow, xyz_ref);
    let strip = |j: usize| {
        let s = &mesh.strips[j];
        let l = &local[j];
        ElementStrip {
            le: [s.le.x, s.le.y, s.le.z],
            chord: s.chord,
            incidence: s.incidence / DTR,
            width: s.width,
            area: s.width * s.chord,
            dihedral: -s.trefftz_normal_y.patan2(s.trefftz_normal_z) / DTR,
            cl: l.cl,
            cd: l.cd,
            cdv: solution.strip_cdv[j],
            cn: l.cn,
            ca: l.ca,
            cnc: solution.strips[j].cnc,
            dwwake: solution.dwwake[j],
            cm_le: l.cm_le,
            cm_c4: l.cm_c4,
            elements: (s.first_vortex..s.first_vortex + s.n_vortices)
                .map(|i| {
                    let v = &mesh.vortices[i];
                    ElementRow {
                        mid: [
                            0.5 * (v.left.x + v.right.x),
                            0.5 * (v.left.y + v.right.y),
                            0.5 * (v.left.z + v.right.z),
                        ],
                        dx: v.dx,
                        slope: v.slope_control,
                        dcp: solution.dcp[i],
                    }
                })
                .collect(),
        }
    };
    mesh.surfaces
        .iter()
        .zip(surface_force_rows(mesh, solution, dir))
        .map(|(sf, surface)| ElementSurface {
            surface,
            n_chord: sf.n_chord,
            n_span: sf.n_span,
            first_strip: sf.first_strip + 1,
            strips: (sf.first_strip..sf.first_strip + sf.n_span)
                .map(strip)
                .collect(),
        })
        .collect()
}

/// OUTELE's text, the listing AVL's `FE` command writes. Strips number on
/// from each surface's first strip, and vortices on from 1 over the
/// listing (`IJFRST`), so the blocks must hold every strip and vortex of
/// the configuration in order.
///
/// # Panics
/// If a block's `strips` do not number `n_span`, or a strip's vortices do
/// not number `n_chord`.
// Ported from AVL 3.52 aoutput.f: OUTELE
#[must_use]
pub fn element_forces_text(axes: AxisOptions, blocks: &[ElementSurface]) -> String {
    let f = fortran_f;
    let i = |k: usize, w: usize| fortran_i(k as i64, w);
    let stars = format!(" {}", "*".repeat(78));
    let mut out = format!("{RULE}\n Vortex Strengths (by surface, by strip)\n");
    out += &format!(
        "\n  Forces referred to Sref, Cref, Bref about Xref, Yref, Zref\n  {}\n",
        axis_type(axes)
    );
    let mut vortex = 1;
    for (n, b) in blocks.iter().enumerate() {
        assert_eq!(b.strips.len(), b.n_span, "one block per strip");
        let r = &b.surface;
        out += &format!(
            "\n{stars}\n  Surface #{}     {}\n",
            i(n + 1, 2),
            byte_field(r.name, 40)
        );
        out += &format!(
            "     # Chordwise  ={}   # Spanwise ={}   First strip  ={}\n",
            i(b.n_chord, 3),
            i(b.n_span, 3),
            i(b.first_strip, 4)
        );
        out += &format!(
            "    Surface area ={}       Ave. chord ={}\n",
            f(r.area, 12, 6),
            f(r.mean_chord, 12, 6)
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
            "\n  Forces referred to Ssurf, Cave about hinge axis thru LE\n     CLsurf  ={}     CDsurf  ={}\n{stars}\n",
            f(r.cl_local, 10, 5),
            f(r.cd_local, 10, 5)
        );
        for (jj, s) in b.strips.iter().enumerate() {
            assert_eq!(s.elements.len(), b.n_chord, "NK vortices a strip");
            out += &format!(
                "\n Strip #{}     # Chordwise ={}   First Vortex ={}\n",
                i(b.first_strip + jj, 3),
                i(b.n_chord, 3),
                i(vortex, 4)
            );
            out += &format!(
                "    Xle ={}    Ave. Chord   ={}   Incidence  ={} deg\n",
                f(s.le[0], 10, 5),
                f(s.chord, 10, 4),
                f(s.incidence, 10, 4)
            );
            out += &format!(
                "    Yle ={}    Strip Width  ={}   Strip Area ={}\n",
                f(s.le[1], 10, 5),
                f(s.width, 10, 5),
                f(s.area, 12, 6)
            );
            out += &format!(
                "    Zle ={}    Strip Dihed. ={}\n",
                f(s.le[2], 10, 5),
                f(s.dihedral, 10, 4)
            );
            out += &format!(
                "\n    cl  ={}       cd  ={}      cdv ={}\n",
                f(s.cl, 10, 5),
                f(s.cd, 10, 5),
                f(s.cdv, 10, 5)
            );
            out += &format!(
                "    cn  ={}       ca  ={}      cnc ={}    wake dnwsh ={}\n",
                f(s.cn, 10, 5),
                f(s.ca, 10, 5),
                f(s.cnc, 10, 5),
                f(s.dwwake, 10, 5)
            );
            out += &format!(
                "    cmLE={}    cm c/4 ={}\n",
                f(s.cm_le, 10, 5),
                f(s.cm_c4, 10, 5)
            );
            out +=
                "\n    I        X           Y           Z           DX        Slope        dCp\n";
            for (k, e) in s.elements.iter().enumerate() {
                out += &format!(" {}", i(vortex + k, 4));
                for x in [e.mid[0], e.mid[1], e.mid[2], e.dx, e.slope, e.dcp] {
                    out += "  ";
                    out += &f(x, 10, 5);
                }
                out += "\n";
            }
            vortex += s.elements.len();
        }
    }
    out += RULE;
    out += "\n";
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surface() -> SurfaceForceRow<'static> {
        SurfaceForceRow {
            name: "Fin",
            area: 0.5,
            mean_chord: 0.25,
            cl: 0.0,
            cd: 0.125,
            cm: -0.5,
            cy: 0.25,
            cy_stability: 0.25,
            cn: 0.0625,
            cl_roll: -0.0,
            cdv: 0.03,
            cl_local: 0.5,
            cd_local: 0.0,
        }
    }

    fn strip(x: f64, n: usize) -> ElementStrip {
        ElementStrip {
            le: [x, 0.0, 0.5],
            chord: 0.25,
            incidence: 2.0,
            width: 0.125,
            area: 0.03125,
            dihedral: 90.0,
            cl: 0.5,
            cd: 0.25,
            cdv: 0.0,
            cn: 0.5,
            ca: -0.125,
            cnc: 0.125,
            dwwake: 0.0625,
            cm_le: -0.125,
            cm_c4: 0.0,
            elements: (0..n)
                .map(|k| ElementRow {
                    mid: [x + k as f64 / 8.0, 0.0, 0.5],
                    dx: 0.125,
                    slope: -0.0,
                    dcp: 1.0 / (k as f64 + 1.0),
                })
                .collect(),
        }
    }

    #[test]
    fn the_whole_listing_of_one_surface_with_two_strips() {
        let block = ElementSurface {
            surface: surface(),
            n_chord: 2,
            n_span: 2,
            first_strip: 1,
            strips: vec![strip(1.0, 2), strip(2.0, 2)],
        };
        let text = element_forces_text(AxisOptions::default(), &[block]);
        let stars = format!(" {}", "*".repeat(78));
        let want = [
            RULE,
            " Vortex Strengths (by surface, by strip)",
            "",
            "  Forces referred to Sref, Cref, Bref about Xref, Yref, Zref",
            "  Standard axis orientation,  X fwd, Z down         ",
            "",
            &stars,
            "  Surface # 1     Fin                                     ",
            "     # Chordwise  =  2   # Spanwise =  2   First strip  =   1",
            "    Surface area =    0.500000       Ave. chord =    0.250000",
            "     CLsurf  =   0.00000     Clsurf  =  -0.00000",
            "     CYsurf  =   0.25000     Cmsurf  =  -0.50000",
            "     CDsurf  =   0.12500     Cnsurf  =   0.06250",
            "     CDisurf =   0.09500     CDvsurf =   0.03000",
            "",
            "  Forces referred to Ssurf, Cave about hinge axis thru LE",
            "     CLsurf  =   0.50000     CDsurf  =   0.00000",
            &stars,
            "",
            " Strip #  1     # Chordwise =  2   First Vortex =   1",
            "    Xle =   1.00000    Ave. Chord   =    0.2500   Incidence  =    2.0000 deg",
            "    Yle =   0.00000    Strip Width  =   0.12500   Strip Area =    0.031250",
            "    Zle =   0.50000    Strip Dihed. =   90.0000",
            "",
            "    cl  =   0.50000       cd  =   0.25000      cdv =   0.00000",
            "    cn  =   0.50000       ca  =  -0.12500      cnc =   0.12500    wake dnwsh =   0.06250",
            "    cmLE=  -0.12500    cm c/4 =   0.00000",
            "",
            "    I        X           Y           Z           DX        Slope        dCp",
            "    1     1.00000     0.00000     0.50000     0.12500    -0.00000     1.00000",
            "    2     1.12500     0.00000     0.50000     0.12500    -0.00000     0.50000",
            "",
            " Strip #  2     # Chordwise =  2   First Vortex =   3",
            "    Xle =   2.00000    Ave. Chord   =    0.2500   Incidence  =    2.0000 deg",
            "    Yle =   0.00000    Strip Width  =   0.12500   Strip Area =    0.031250",
            "    Zle =   0.50000    Strip Dihed. =   90.0000",
            "",
            "    cl  =   0.50000       cd  =   0.25000      cdv =   0.00000",
            "    cn  =   0.50000       ca  =  -0.12500      cnc =   0.12500    wake dnwsh =   0.06250",
            "    cmLE=  -0.12500    cm c/4 =   0.00000",
            "",
            "    I        X           Y           Z           DX        Slope        dCp",
            "    3     2.00000     0.00000     0.50000     0.12500    -0.00000     1.00000",
            "    4     2.12500     0.00000     0.50000     0.12500    -0.00000     0.50000",
            RULE,
        ]
        .join("\n")
            + "\n";
        assert_eq!(text, want);
    }
}
