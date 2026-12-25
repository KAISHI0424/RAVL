//! The listing of AVL's `FSB` command (`OUTSTRPB` in aoutput.f): each
//! surface's forces and moments in body axes (referred to `SREF`, `CREF`,
//! `BREF` about `XYZREF`), then each strip's body-axis forces and moments
//! about its quarter-chord point, referred to the strip's own area and
//! chord, with its normal and axial force. AVL writes no MRF file for it.

use volar_geom::mesh::Mesh;
use volar_io::fortran_fmt::{fortran_f, fortran_g, fortran_i};
use volar_math::Portable;

use crate::exec::{AxisOptions, Solution};
use crate::outtot::{axis_type, byte_field};
use crate::sfforc::{References, strips_local};

/// The rule above and below the listing.
const RULE: &str = " ---------------------------------------------------------------";

/// `DTR` as AVL sets it (`PI/180`).
const DTR: f64 = std::f64::consts::PI / 180.0;

/// One strip's line of the listing, as AVL holds the numbers (the writer
/// applies `DIR`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyStripRow {
    /// `RLE(1)+0.25*CHORD`, `RLE(2)`, `RLE(3)`: the quarter-chord point.
    pub xc4: f64,
    pub y: f64,
    pub z: f64,
    /// `CHORD`, `WSTRIP*CHORD`.
    pub chord: f64,
    pub area: f64,
    /// `-ATAN2(ENSY, ENSZ)/DTR` and `AINC/DTR`, in degrees.
    pub dihedral: f64,
    pub incidence: f64,
    /// `CF_LSTRP`: the body-axis force over the strip's area.
    pub cf: [f64; 3],
    /// `CM_LSTRP`: the body-axis moment about the quarter chord over the
    /// strip's area and chord.
    pub cm: [f64; 3],
    /// `CN_LSTRP`, `CA_LSTRP`: the normal and axial force, turned with
    /// the strip's incidence.
    pub cn: f64,
    pub ca: f64,
}

/// One surface's block of the listing.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyStripSurface<'a> {
    /// `STITLE` (printed in 40 bytes).
    pub name: &'a str,
    /// `NK`, `NJ` and `JFRST` (from 1).
    pub n_chord: usize,
    pub n_span: usize,
    pub first_strip: usize,
    /// `SSURF`, `CAVESURF`.
    pub area: f64,
    pub mean_chord: f64,
    /// `CFSURF`, `CMSURF` as AVL holds them (the writer applies `DIR`).
    pub cf: [f64; 3],
    pub cm: [f64; 3],
    pub strips: Vec<BodyStripRow>,
}

/// Every surface's block from a solution; `xyz_ref` is the reference
/// point the solution was summed about.
///
/// # Panics
/// If `solution` was not solved on `mesh`.
#[must_use]
pub fn body_strip_blocks<'a>(
    mesh: &'a Mesh,
    solution: &Solution,
    xyz_ref: [f64; 3],
) -> Vec<BodyStripSurface<'a>> {
    assert_eq!(
        solution.strips.len(),
        mesh.strips.len(),
        "one force per strip"
    );
    let local = strips_local(mesh, &solution.strips, &solution.flow, xyz_ref);
    let rows: Vec<BodyStripRow> = mesh
        .strips
        .iter()
        .zip(&solution.strips)
        .zip(&local)
        .map(|((s, f), l)| BodyStripRow {
            xc4: s.le.x + 0.25 * s.chord,
            y: s.le.y,
            z: s.le.z,
            chord: s.chord,
            area: s.width * s.chord,
            dihedral: -s.trefftz_normal_y.patan2(s.trefftz_normal_z) / DTR,
            incidence: s.incidence / DTR,
            cf: [f.cf.x, f.cf.y, f.cf.z],
            cm: [f.cm_c4.x, f.cm_c4.y, f.cm_c4.z],
            cn: l.cn,
            ca: l.ca,
        })
        .collect();
    mesh.surfaces
        .iter()
        .zip(&solution.surfaces)
        .map(|(sf, l)| BodyStripSurface {
            name: &sf.name,
            n_chord: sf.n_chord,
            n_span: sf.n_span,
            first_strip: sf.first_strip + 1,
            area: sf.area,
            mean_chord: sf.mean_chord,
            cf: [l.cf.x, l.cf.y, l.cf.z],
            cm: [l.cm.x, l.cm.y, l.cm.z],
            strips: rows[sf.first_strip..sf.first_strip + sf.n_span].to_vec(),
        })
        .collect()
}

/// OUTSTRPB's text, the listing AVL's `FSB` command writes.
///
/// # Panics
/// If a block's `strips` do not number `n_span`.
// Ported from AVL 3.52 aoutput.f: OUTSTRPB
#[must_use]
pub fn strip_forces_body_text(
    refs: References,
    xyz_ref: [f64; 3],
    axes: AxisOptions,
    blocks: &[BodyStripSurface],
) -> String {
    let g = |x: f64| fortran_g(x, 12, 5);
    let f = fortran_f;
    let i = |k: usize, w: usize| fortran_i(k as i64, w);
    let dir = axes.dir();
    let sa = axis_type(axes);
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
        out += &format!(
            "\n  Surface #{}     {}\n",
            i(n + 1, 2),
            byte_field(b.name, 40)
        );
        out += &format!(
            "     # Chordwise ={}   # Spanwise ={}     First strip ={}\n",
            i(b.n_chord, 3),
            i(b.n_span, 3),
            i(b.first_strip, 3)
        );
        out += &format!(
            "     Surface area Ssurf ={}     Ave. chord Cave ={}\n",
            f(b.area, 12, 6),
            f(b.mean_chord, 12, 6)
        );
        out += &format!(
            "\n Body Axes Forces referred to Sref, Cref, Bref about Xref, Yref, Zref\n {sa}\n"
        );
        for (a, x, c, y) in [
            ("CFXsurf  =", dir * b.cf[0], "CMXsurf  =", dir * b.cm[0]),
            ("CFYsurf  =", b.cf[1], "CMYsurf  =", b.cm[1]),
            ("CFZsurf  =", dir * b.cf[2], "CMZsurf  =", dir * b.cm[2]),
        ] {
            out += &format!("     {a}{}     {c}{}\n", g(x), g(y));
        }
        // FORMAT 215 ends with `' ',A` but OUTSTRPB gives it no item, so
        // the second line is the lone blank.
        out += "\n Body Axes Strip Forces referred to Strip Area, Chord, about strip c/4\n \n";
        out += "    j      Xc/4       Yc/4       Zc/4       Chord      Area      Dihedral    Incid       CFXstrp      CFYstrp      CFZstrp      CMXstrp      CMYstrp      CMZstrp      CNRMstrp     CAXLstrp\n";
        for (jj, s) in b.strips.iter().enumerate() {
            out += &format!("  {}", i(b.first_strip + jj, 4));
            for x in [s.xc4, s.y, s.z, s.chord, s.area, s.dihedral, s.incidence] {
                out += " ";
                out += &f(x, 10, 5);
            }
            out += "   ";
            for x in [
                dir * s.cf[0],
                s.cf[1],
                dir * s.cf[2],
                dir * s.cm[0],
                s.cm[1],
                dir * s.cm[2],
                s.cn,
                s.ca,
            ] {
                out += " ";
                out += &g(x);
            }
            out += "\n";
        }
    }
    out += RULE;
    out += "\n";
    out
}
