//! Surface pressures on the thick outer mould line (OML), AVL's `CPOM`
//! (`aoml.f`).
//!
//! The vortex lattice gives the pressure difference between the upper and
//! the lower surface of the wing. The part both share, from the airfoil's
//! thickness, comes from a two-dimensional panel solution in each strip:
//! constant-source panels along the thickness (half the distance between
//! the two surfaces, the camber left out), mirrored below the chord line,
//! at zero incidence ([`thickness_pressures`]). The two surfaces' pressures
//! are then `Cpt - dCp / 2` above and `Cpt + dCp / 2` below: a positive
//! load `dCp` lifts, so the upper surface has the lower pressure.
//!
//! AVL 3.52 has these two signs the other way round: in its `cpoml.dat` the
//! upper surface of every lifting wing has the higher pressure.
//! [`OmlSurface`] holds the right ones, and [`oml_text`] swaps the two
//! columns to give AVL's file.
//!
//! [`oml_surfaces`] puts them on the outer surface's grid, and [`oml_text`]
//! writes AVL's `cpoml.dat`.

use std::fmt;

use volar_geom::Vec3;
use volar_geom::mesh::{AftNode, Mesh, Strip, Surface, VortexElement};
use volar_io::fortran_fmt::{fortran_es, fortran_i};

use crate::linsolve::Lu;
use crate::outtot::byte_field;

/// The velocity `[u, w]` a two-dimensional constant-source panel of unit
/// strength from `p1` to `p2` induces at `p` (points as `[x, z]`). On the
/// panel itself the normal part is half the strength, its sign the side's.
// Ported from AVL 3.52 aoml.f: SRCPANEL
#[must_use]
pub fn source_panel(p: [f64; 2], p1: [f64; 2], p2: [f64; 2]) -> [f64; 2] {
    let ([x, z], [x1, z1], [x2, z2]) = (p, p1, p2);
    // Panel coordinates, offset from endpoint 1 (keeps off atan's cut).
    let den = ((x2 - x1) * (x2 - x1) + (z2 - z1) * (z2 - z1)).sqrt();
    let cs = (x2 - x1) / den;
    let sn = (z2 - z1) / den;
    let xp = cs * (x - x1) + sn * (z - z1);
    let zp = -sn * (x - x1) + cs * (z - z1);
    let r1sq = xp * xp + zp * zp;
    let r2sq = (xp - den) * (xp - den) + zp * zp;
    let th1 = zp.atan2(xp);
    let th2 = zp.atan2(xp - den);
    let pi = std::f64::consts::PI;
    let up = (r1sq / r2sq).ln() / (4.0 * pi);
    let wp = (th2 - th1) / (2.0 * pi);
    [cs * up - sn * wp, sn * up + cs * wp]
}

fn node_x(a: &AftNode) -> f64 {
    a.xy[0]
}

fn node_lower(a: &AftNode) -> f64 {
    a.z_lower
}

fn node_upper(a: &AftNode) -> f64 {
    a.z_upper
}

/// The mean of a value over the two edges' nodes.
fn mid(n: &[AftNode; 2], f: fn(&AftNode) -> f64) -> f64 {
    0.5 * (f(&n[0]) + f(&n[1]))
}

/// Half a thickness below this part of the chord is round-off.
const FLAT: f64 = 1e-12;

/// The pressure coefficient from the airfoil's thickness at each vortex
/// element (`CPT`): the same on the upper and the lower surface, at zero
/// incidence and without compressibility. A strip whose panels have no
/// solution gets NaN, as AVL's division by zero gives.
///
/// The thickness is that of the strip's middle, the mean of its two edges,
/// taken in the x-z plane also on a surface with dihedral, as AVL keeps it.
///
/// Where that thickness is nothing but round-off (d81's fuselage, 1e-17 of
/// the chord: half the difference of two equal heights), AVL's system is
/// singular but for the same round-off, and its pressures are noise that
/// changes with the machine: -652 on one strip, 1 on its mirror image. Here
/// such a strip is flat, with no pressure from its thickness (T2801).
// Ported from AVL 3.52 aoml.f: CPTHK
#[must_use]
pub fn thickness_pressures(mesh: &Mesh) -> Vec<f64> {
    let mut cpt = vec![0.0; mesh.vortices.len()];
    for strip in &mesh.strips {
        let r = strip.first_vortex..strip.first_vortex + strip.n_vortices;
        let nodes: Vec<&[AftNode; 2]> = mesh.vortices[r.clone()]
            .iter()
            .map(|v| &v.aft_nodes)
            .collect();
        cpt[r].copy_from_slice(&strip_thickness_pressures(strip, &nodes));
    }
    cpt
}

/// [`thickness_pressures`] of one strip, from its elements' aft nodes.
fn strip_thickness_pressures(strip: &Strip, nodes: &[&[AftNode; 2]]) -> Vec<f64> {
    let nvc = nodes.len();
    if nvc == 0 {
        return Vec::new();
    }
    let xle = 0.5 * (strip.le_left.x + strip.le_right.x);
    let zle = 0.5 * (strip.le_left.z + strip.le_right.z);
    let mut aic = vec![0.0; nvc * nvc];
    let mut bic = vec![0.0; nvc * nvc];
    let mut rhs = vec![0.0; nvc];
    let mut qsinf = vec![0.0; nvc];
    // The panels' ends on the thickness surface, from the leading edge.
    let mut ends = vec![[0.0, 0.0]];
    ends.extend(nodes.iter().map(|n| {
        let x = mid(n, node_x) - xle;
        let lo = mid(n, node_lower) - zle;
        let up = mid(n, node_upper) - zle;
        [x, 0.5 * (up - lo)]
    }));
    let half = ends.iter().fold(0.0f64, |a, e| a.max(e[1].abs()));
    if half > 0.0 && half <= FLAT * strip.chord {
        return vec![0.0; nvc];
    }
    for ii in 0..nvc {
        let n = nodes[ii];
        // The control point (the panel's centre) and the panel's extent.
        let center = |f: fn(&AftNode) -> f64, le: f64| {
            if ii == 0 {
                0.5 * (le + 0.5 * (f(&n[0]) + f(&n[1]))) - le
            } else {
                let p = nodes[ii - 1];
                0.25 * (f(&p[0]) + f(&p[1]) + f(&n[0]) + f(&n[1])) - le
            }
        };
        let extent = |f: fn(&AftNode) -> f64, le: f64| {
            if ii == 0 {
                0.5 * (f(&n[0]) + f(&n[1])) - le
            } else {
                let p = nodes[ii - 1];
                0.5 * (f(&n[0]) - f(&p[0]) + f(&n[1]) - f(&p[1]))
            }
        };
        let x = center(node_x, xle);
        let z = 0.5 * (center(node_upper, zle) - center(node_lower, zle));
        let dx = extent(node_x, xle);
        let dz = 0.5 * (extent(node_upper, zle) - extent(node_lower, zle));
        // The panel's tangent and normal; the freestream is along x.
        let den = (dx * dx + dz * dz).sqrt();
        let (esx, esz) = (dx / den, dz / den);
        let (enx, enz) = (-esz, esx);
        rhs[ii] = enx;
        qsinf[ii] = esx;
        for jj in 0..nvc {
            let (p1, p2) = (ends[jj], ends[jj + 1]);
            let [u, w] = if jj == ii {
                // AVL's trick: a point just below its own panel would see
                // the other side's velocity.
                [0.5 * enx, 0.5 * enz]
            } else {
                source_panel([x, z], p1, p2)
            };
            let [ui, wi] = source_panel([x, z], [p1[0], -p1[1]], [p2[0], -p2[1]]);
            aic[ii * nvc + jj] = enx * u + enz * w + enx * ui + enz * wi;
            bic[ii * nvc + jj] = esx * u + esz * w + esx * ui + esz * wi;
        }
    }
    let solved = Lu::from_rows(nvc, &aic).and_then(|lu| lu.solve(&rhs));
    let Ok(source) = solved else {
        return vec![f64::NAN; nvc];
    };
    bic.chunks_exact(nvc)
        .zip(&qsinf)
        .map(|(b, &q)| {
            let qs = b.iter().zip(&source).fold(q, |s, (b, g)| s + b * -g);
            1.0 - qs * qs
        })
        .collect()
}

/// Why AVL's `CPOM` writes nothing: a surface is built from only a part of
/// its airfoils (`NACA X1 X2` or `AFIL X1 X2` lines).
// Ported from AVL 3.52 aoml.f: CPOML
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartialAirfoil;

impl fmt::Display for PartialAirfoil {
    /// The two lines AVL prints.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            " ERROR in CPOML: implemented only for surfaces defined using full range of input \
             airfoils\n   returning without writing OML output\n",
        )
    }
}

impl std::error::Error for PartialAirfoil {}

/// One lifting surface's outer mould line, its strips from left to right.
#[derive(Debug, Clone, PartialEq)]
pub struct OmlSurface {
    /// The surface's name.
    pub name: String,
    /// The component index of the file.
    pub component: i32,
    /// Strips along the span and elements along the chord.
    pub n_span: usize,
    pub n_chord: usize,
    /// True for a `YDUPLICATE` image.
    pub reflected: bool,
    /// The strip edge of each `SECTION`, counted from 1 at the left.
    pub sections: Vec<usize>,
    /// The grid's points, edge by edge from the left, each from the leading
    /// to the trailing edge (`n_chord + 1` of them): `x_lo, x_up, y_lo,
    /// y_up, z_lo, z_up`.
    pub grid: Vec<[f64; 6]>,
    /// Each element's centre and pressures, strip by strip from the left:
    /// `x_lo, x_up, y_lo, y_up, z_lo, z_up, cp_lo, cp_up` (the pressures
    /// by surface, not swapped as in AVL's file).
    pub elements: Vec<[f64; 8]>,
    /// Each element's strip and vortex, over the whole mesh, from 0.
    pub ids: Vec<[usize; 2]>,
    /// Every strip's own two edges (the left and the right one as its
    /// sections run), strip by strip as `elements`, with the points of an
    /// edge as in `grid`. AVL's `grid` has each strip's first edge and the
    /// last strip's second one: on a surface it walks against its sections'
    /// order without an image (a fin from its root up) that leaves out the
    /// outermost edge and folds back at the other end.
    pub edges: Vec<[Vec<[f64; 6]>; 2]>,
}

/// A point of the lower and the upper surface before the strip's turns.
#[derive(Clone, Copy)]
struct Raw {
    x: f64,
    y: f64,
    lo: f64,
    up: f64,
}

/// The cosine and sine of the strip's dihedral at an element.
fn dihedral(n: &[AftNode; 2]) -> (f64, f64) {
    let dy = n[1].xy[1] - n[0].xy[1];
    let dz = 0.5 * (n[1].z_lower - n[0].z_lower) + 0.5 * (n[1].z_upper - n[0].z_upper);
    let len = (dy * dy + dz * dz).sqrt();
    (dy / len, dz / len)
}

/// Turn a point about the strip's leading edge: in y-z until the airfoil
/// stands square to the dihedral, then in x-z by the incidence. The strip's
/// first element's centre (`first`) keeps the heights from before the first
/// turn in the second one, as AVL has it.
fn turned(p: Raw, le: Vec3, incidence: f64, (csd, snd): (f64, f64), first: bool) -> [f64; 6] {
    let (csa, sna) = (incidence.cos(), incidence.sin());
    let side = |z0: f64| {
        let y = le.y + (p.y - le.y) * csd - (z0 - le.z) * snd;
        let zd = le.z - (p.y - le.y) * snd + (z0 - le.z) * csd;
        let z = if first { z0 } else { zd };
        [
            le.x + (p.x - le.x) * csa + (z - le.z) * sna,
            y,
            le.z - (p.x - le.x) * sna + (z - le.z) * csa,
        ]
    };
    let (lo, up) = (side(p.lo), side(p.up));
    [lo[0], up[0], lo[1], up[1], lo[2], up[2]]
}

/// One edge of a strip: its leading edge, then every element's aft node.
fn edge_points(strip: &Strip, elements: &[VortexElement], edge: usize) -> Vec<[f64; 6]> {
    let le = [strip.le_left, strip.le_right][edge];
    let mut out = vec![[le.x, le.x, le.y, le.y, le.z, le.z]];
    out.extend(elements.iter().map(|v| {
        let a = &v.aft_nodes[edge];
        let raw = Raw {
            x: a.xy[0],
            y: a.xy[1],
            lo: a.z_lower,
            up: a.z_upper,
        };
        let angle = strip.incidence_edges[edge];
        turned(raw, le, angle, dihedral(&v.aft_nodes), false)
    }));
    out
}

/// The centre of each element of a strip.
fn element_centers(strip: &Strip, elements: &[VortexElement]) -> Vec<[f64; 6]> {
    let le = Vec3::new(
        0.5 * (strip.le_left.x + strip.le_right.x),
        0.5 * (strip.le_left.y + strip.le_right.y),
        0.5 * (strip.le_left.z + strip.le_right.z),
    );
    let mut before = Raw {
        x: le.x,
        y: le.y,
        lo: le.z,
        up: le.z,
    };
    let mut out = Vec::with_capacity(elements.len());
    for (k, v) in elements.iter().enumerate() {
        let n = &v.aft_nodes;
        let aft = Raw {
            x: mid(n, node_x),
            y: mid(n, |a| a.xy[1]),
            lo: mid(n, node_lower),
            up: mid(n, node_upper),
        };
        let center = Raw {
            x: 0.5 * (before.x + aft.x),
            y: 0.5 * (before.y + aft.y),
            lo: 0.5 * (before.lo + aft.lo),
            up: 0.5 * (before.up + aft.up),
        };
        out.push(turned(center, le, strip.incidence, dihedral(n), k == 0));
        before = aft;
    }
    out
}

/// The outer mould line of every surface with the pressures of a solution:
/// `dcp` is each vortex element's load coefficient (`DCP`, zero before the
/// first solution). Prandtl-Glauert's compressibility is in `dcp` only.
///
/// AVL reads elements of other surfaces for a strip without elements
/// (`Nchordwise` 0) and strips of other surfaces for a surface without
/// strips; here such a strip has only its leading edge, such a surface no
/// points.
///
/// # Errors
/// [`PartialAirfoil`] when a surface uses only a part of its airfoils.
///
/// # Panics
/// If `dcp` doesn't have one value per vortex element.
// Ported from AVL 3.52 aoml.f: CPDUMP
pub fn oml_surfaces(mesh: &Mesh, dcp: &[f64]) -> Result<Vec<OmlSurface>, PartialAirfoil> {
    assert_eq!(dcp.len(), mesh.vortices.len(), "one load per element");
    if mesh.surfaces.iter().any(|s| !s.full_airfoil_range) {
        return Err(PartialAirfoil);
    }
    let cpt = thickness_pressures(mesh);
    let one = |s: &Surface| {
        // AVL walks a surface left to right.
        let mut order: Vec<usize> = (s.first_strip..s.first_strip + s.n_span).collect();
        let mut sections: Vec<usize> = s.section_edges.iter().map(|e| e + 1).collect();
        let left = |j: usize| mesh.strips[j].le_left.y;
        if let [first, .., last] = order[..]
            && left(last) <= left(first)
        {
            order.reverse();
            sections = s
                .section_edges
                .iter()
                .rev()
                .map(|e| s.n_span - e + 1)
                .collect();
        }
        let of = |st: &Strip| st.first_vortex..st.first_vortex + st.n_vortices;
        let mut grid = Vec::with_capacity((s.n_span + 1) * (s.n_chord + 1));
        let mut elements = Vec::with_capacity(s.n_span * s.n_chord);
        let mut ids = Vec::with_capacity(s.n_span * s.n_chord);
        let mut edges = Vec::with_capacity(s.n_span);
        for &j in &order {
            let st = &mesh.strips[j];
            let both = [0, 1].map(|e| edge_points(st, &mesh.vortices[of(st)], e));
            grid.extend(&both[0]);
            edges.push(both);
            let centers = element_centers(st, &mesh.vortices[of(st)]);
            for (c, i) in centers.iter().zip(of(st)) {
                let (lo, up) = (cpt[i] + 0.5 * dcp[i], cpt[i] - 0.5 * dcp[i]);
                elements.push([c[0], c[1], c[2], c[3], c[4], c[5], lo, up]);
                ids.push([j, i]);
            }
        }
        if let Some([_, last]) = edges.last() {
            grid.extend(last);
        }
        OmlSurface {
            name: s.name.clone(),
            component: s.component,
            n_span: s.n_span,
            n_chord: s.n_chord,
            reflected: s.reflected,
            sections,
            grid,
            elements,
            ids,
            edges,
        }
    };
    Ok(mesh.surfaces.iter().map(one).collect())
}

/// The file AVL's `CPOM` writes, in the folder it runs in.
pub const OML_FILE: &str = "cpoml.dat";

/// AVL's `cpoml.dat`: every surface's grid and pressures at full precision,
/// the two pressures swapped as AVL 3.52 has them (its `cp_up` is
/// `Cpt + dCp / 2`).
// Ported from AVL 3.52 aoml.f: CPDUMP
#[must_use]
pub fn oml_text(surfaces: &[OmlSurface]) -> String {
    let int = |n: usize, w: usize| fortran_i(i64::try_from(n).unwrap_or(i64::MAX), w);
    let row = |v: &[f64]| {
        let mut line: String = v.iter().map(|x| fortran_es(*x, 23, 15)).collect();
        line.push('\n');
        line
    };
    let mut out = String::from("CPOML\nVERSION 1.0\n");
    out += &format!("{}        | surfaces\n", int(surfaces.len(), 6));
    for s in surfaces {
        out += &format!("SURFACE\n{}\n", byte_field(&s.name, 40));
        out += &format!("{}        | component\n", fortran_i(s.component.into(), 6));
        out += &format!(
            "{}{}  | elements (span, chord)\n",
            int(s.n_span, 6),
            int(s.n_chord, 6)
        );
        let imags = if s.reflected { "    -1" } else { "     1" };
        out += &format!("{imags}        | imags (<0 if Y-duplicated)\n");
        out += &format!("{}        | section indices\n", int(s.sections.len(), 6));
        // List-directed: 12 columns each.
        out.extend(s.sections.iter().map(|&k| int(k, 12)));
        out += "\nVERTEX_GRID (x_lo, x_up, y_lo, y_up, z_lo, z_up)\n";
        out.extend(s.grid.iter().map(|p| row(p)));
        out += "ELEMENT_CP (x_lo, x_up, y_lo, y_up, z_lo, z_up, cp_lo, cp_up)\n";
        out.extend(s.elements.iter().map(|&[a, b, c, d, e, f, lo, up]| {
            // AVL's CPL is the pressure above, its CPU the one below.
            row(&[a, b, c, d, e, f, up, lo])
        }));
    }
    out
}

/// The header line of [`oml_csv`].
pub const OML_CSV_HEADER: &str = "surface,strip,vortex,x_lo,y_lo,z_lo,x_up,y_up,z_up,cp_lo,cp_up";

/// Every element's centre on the lower and the upper surface and the
/// pressures there as CSV: one line per vortex element in the mesh's order,
/// numbered from 0 as [`crate::loads::write_csv`] numbers them, the numbers
/// in the shortest form that reads back to the same bits.
#[must_use]
pub fn oml_csv(surfaces: &[OmlSurface]) -> String {
    let mut rows: Vec<(usize, [usize; 2], &[f64; 8])> = surfaces
        .iter()
        .enumerate()
        .flat_map(|(k, s)| s.ids.iter().zip(&s.elements).map(move |(i, e)| (k, *i, e)))
        .collect();
    rows.sort_by_key(|r| r.1[1]);
    let mut out = format!("{OML_CSV_HEADER}\n");
    for (surface, [strip, vortex], [xl, xu, yl, yu, zl, zu, cl, cu]) in rows {
        out += &format!(
            "{surface},{strip},{vortex},{xl:?},{yl:?},{zl:?},{xu:?},{yu:?},{zu:?},{cl:?},{cu:?}\n"
        );
    }
    out
}

/// A vortex element of [`oml_vtk`]: its corners' points and its pressures on
/// the lower and the upper surface.
struct Cell {
    surface: usize,
    strip: usize,
    vortex: usize,
    corners: [[usize; 4]; 2],
    cp: [f64; 2],
}

/// The lower and the upper surface of every strip with the pressures there
/// as a VTK legacy `PolyData` file for `ParaView`: VOLAR's own, AVL has no such
/// output.
///
/// Every strip has its own points: its first edge's from the leading to the
/// trailing edge, then its second edge's, on the lower surface, then the
/// same on the upper one ([`OmlSurface::edges`]). A vortex element is two
/// quads, below and above, whose corners turn so that the normals point out
/// of the wing. The elements follow in the mesh's order as in [`oml_csv`],
/// all of the lower surface's first, with five values per quad: `cp`,
/// `side` (0 below, 1 above) and [`oml_csv`]'s `surface`, `strip` and
/// `vortex`. The title names the surfaces by number. Where AVL's
/// interpolation of an airfoil gives no number (d81's fuselage) the file has
/// `nan`, which VTK leaves out.
#[must_use]
pub fn oml_vtk(surfaces: &[OmlSurface]) -> String {
    let mut points: Vec<[f64; 3]> = Vec::new();
    let mut cells: Vec<Cell> = Vec::new();
    for (surface, s) in surfaces.iter().enumerate() {
        let mut elements = s.ids.iter().zip(&s.elements);
        for edges in &s.edges {
            let n = edges[0].len();
            let first = points.len();
            for side in 0..2 {
                let all = edges.iter().flatten();
                points.extend(all.map(|p| [p[side], p[2 + side], p[4 + side]]));
            }
            for (k, (&[strip, vortex], e)) in elements.by_ref().take(n - 1).enumerate() {
                let (a, b) = (first + k, first + n + k);
                let low = [a, b, b + 1, a + 1];
                let up = [a, a + 1, b + 1, b].map(|i| i + 2 * n);
                cells.push(Cell {
                    surface,
                    strip,
                    vortex,
                    corners: [low, up],
                    cp: [e[6], e[7]],
                });
            }
        }
    }
    cells.sort_by_key(|c| c.vortex);
    // VTK's own writer spells a missing number this way.
    let num = |x: f64| {
        if x.is_nan() {
            "nan".to_owned()
        } else {
            format!("{:e}", x + 0.0)
        }
    };
    let names: Vec<String> = surfaces
        .iter()
        .map(|s| {
            let plain = |c: char| {
                if c == ' ' || c.is_ascii_graphic() {
                    c
                } else {
                    '?'
                }
            };
            s.name.trim().chars().map(plain).collect()
        })
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut out = format!(
        "# vtk DataFile Version 3.0\n{}\nASCII\nDATASET POLYDATA\nPOINTS {} double\n",
        volar_io::vtk::title_after("VOLAR pressures: ", &names),
        points.len()
    );
    for [x, y, z] in points {
        out += &format!("{} {} {}\n", num(x), num(y), num(z));
    }
    let n = 2 * cells.len();
    out += &format!("POLYGONS {n} {}\n", 5 * n);
    for side in 0..2 {
        for [a, b, c, d] in cells.iter().map(|c| c.corners[side]) {
            out += &format!("4 {a} {b} {c} {d}\n");
        }
    }
    out += &format!("CELL_DATA {n}\n");
    type Value<'a> = &'a dyn Fn(usize, usize) -> String;
    let columns: [(&str, &str, Value); 5] = [
        ("cp", "double", &|side, k| num(cells[k].cp[side])),
        ("side", "int", &|side, _| side.to_string()),
        ("surface", "int", &|_, k| cells[k].surface.to_string()),
        ("strip", "int", &|_, k| cells[k].strip.to_string()),
        ("vortex", "int", &|_, k| cells[k].vortex.to_string()),
    ];
    for (name, kind, value) in columns {
        out += &format!("SCALARS {name} {kind} 1\nLOOKUP_TABLE default\n");
        for side in 0..2 {
            for k in 0..cells.len() {
                out += &value(side, k);
                out.push('\n');
            }
        }
    }
    out
}
