//! Element loads for a structural (FEM) model: each vortex's bound-leg
//! force with its point of application, in geometry axes.
//!
//! The force is SFFORC's `FGAM` (`2 GAM (VEFF x G)`): the force per unit
//! dynamic pressure, so a load in newtons is `q` times it (with `q` in
//! pascals and the mesh in metres). It acts at the bound leg's midpoint
//! (`RV`), the point SFFORC takes its moments about. AVL's surface totals
//! are these forces summed, plus the viscous drag of strips with a drag
//! polar ([`viscous_loads`]). With OPER's option `T` (`LTRFORCE`, not the
//! default; [`crate::sfforc::ForceOptions`]) each vortex has two more
//! element loads: the forces on its trailing legs' parts on the surface, at
//! those parts' midpoints.

use crate::exec::OperatingPoint;
use crate::sfforc::VortexForce;
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;

/// One vortex's load.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementLoad {
    /// The surface (as `Mesh::surfaces` counts them, images included).
    pub surface: usize,
    /// The strip, over the whole mesh.
    pub strip: usize,
    /// The vortex, over the whole mesh.
    pub vortex: usize,
    /// Where the force acts: the bound leg's midpoint (`RV`), or a trailing
    /// leg's.
    pub point: Vec3,
    /// The force per unit dynamic pressure (`FGAM`), geometry axes.
    pub force: Vec3,
}

/// Each vortex's load from `forces` (one per vortex of `mesh`, from
/// [`crate::vortex_forces`] or [`crate::Prepared::vortex_forces`]), in
/// the mesh's vortex order. A vortex whose forces have trailing legs
/// ([`crate::sfforc::VortexForce::legs`], T991) gives three loads: its bound
/// leg's, its left leg's and its right leg's.
///
/// # Panics
/// If `forces` does not hold one entry per vortex.
#[must_use]
pub fn element_loads(mesh: &Mesh, forces: &[VortexForce]) -> Vec<ElementLoad> {
    assert_eq!(forces.len(), mesh.vortices.len(), "one force per vortex");
    let mut out = Vec::with_capacity(forces.len());
    for surface in 0..mesh.surfaces.len() {
        for strip in mesh.surface_strips(surface) {
            for vortex in mesh.strip_vortices(strip) {
                let f = &forces[vortex];
                let bound = (mesh.vortices[vortex].center, f.force);
                let legs = f.legs.iter().flat_map(|l| l.iter());
                for (point, force) in std::iter::once(bound).chain(legs.map(|l| (l.point, l.force)))
                {
                    out.push(ElementLoad {
                        surface,
                        strip,
                        vortex,
                        point,
                        force,
                    });
                }
            }
        }
    }
    out
}

/// One strip's viscous drag force (strips with a `CDCL` polar).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViscousLoad {
    /// The surface (as `Mesh::surfaces` counts them, images included).
    pub surface: usize,
    /// The strip, over the whole mesh.
    pub strip: usize,
    /// Where SFFORC applies it: the strip's quarter-chord point at its
    /// leading edge's y and z.
    pub point: Vec3,
    /// The force per unit dynamic pressure (`DCVF` times the strip's
    /// area), along the onset velocity there, geometry axes.
    pub force: Vec3,
}

impl From<ViscousLoad> for ElementLoad {
    /// As an [`ElementLoad`] with `vortex` set to `usize::MAX` (no
    /// vortex), so both kinds sum with [`resultant`].
    fn from(v: ViscousLoad) -> Self {
        Self {
            surface: v.surface,
            strip: v.strip,
            vortex: usize::MAX,
            point: v.point,
            force: v.force,
        }
    }
}

/// The viscous drag of every strip with a `CDCL` polar at `point`, from
/// `forces` (one per vortex of `mesh`, as for [`element_loads`]): SFFORC's
/// viscous terms, which AVL adds to the strip and surface totals. Strips
/// without a polar give none.
///
/// # Errors
/// If a strip's polar is out of order.
///
/// # Panics
/// If `forces` does not hold one entry per vortex.
// Ported from AVL 3.52 aero.f: SFFORC (viscous drag, IF(LVISC.AND.LVISCSTRP(J)))
pub fn viscous_loads(
    mesh: &Mesh,
    forces: &[VortexForce],
    point: &OperatingPoint,
) -> Result<Vec<ViscousLoad>, crate::cdcl::PolarOrderError> {
    use crate::sfforc::{strip_forces, strip_viscous, strips_derivs};
    assert_eq!(forces.len(), mesh.vortices.len(), "one force per vortex");
    let flow = crate::Flow {
        vinf: crate::vinfab(point.alpha, point.beta).v,
        wrot: point.wrot,
    };
    let r = point.xyz_ref;
    let strips = strip_forces(mesh, forces, r);
    let derivs = strips_derivs(mesh, forces, r, point.alpha);
    let mut out = Vec::new();
    for surface in 0..mesh.surfaces.len() {
        for j in mesh.surface_strips(surface) {
            let s = &mesh.strips[j];
            if !s.viscous {
                continue;
            }
            let v = strip_viscous(s, &strips[j], &derivs[j], &flow, r)?;
            let sr = s.chord * s.width;
            out.push(ViscousLoad {
                surface,
                strip: j,
                point: Vec3::new(s.le.x + 0.25 * s.chord, s.le.y, s.le.z),
                force: Vec3::new(v.dcvf.x * sr, v.dcvf.y * sr, v.dcvf.z * sr),
            });
        }
    }
    Ok(out)
}

/// [`viscous_loads`] with each strip's profile drag from `polar(j, cl)`
/// (VOLAR's section polars, as [`crate::Prepared::solve_with_polars`]
/// takes them) instead of its `CDCL`: every strip is asked, and a strip
/// whose answer is `None` gives no load. Section pitching moments are
/// couples, not forces, so they give no load here (the solve's strip
/// moments hold them).
///
/// # Panics
/// If `forces` does not hold one entry per vortex.
pub fn viscous_loads_with(
    mesh: &Mesh,
    forces: &[VortexForce],
    point: &OperatingPoint,
    polar: &crate::sfforc::StripPolarFn<'_>,
) -> Vec<ViscousLoad> {
    use crate::sfforc::{strip_forces, strip_viscous_with, strips_derivs};
    assert_eq!(forces.len(), mesh.vortices.len(), "one force per vortex");
    let flow = crate::Flow {
        vinf: crate::vinfab(point.alpha, point.beta).v,
        wrot: point.wrot,
    };
    let r = point.xyz_ref;
    let strips = strip_forces(mesh, forces, r);
    let derivs = strips_derivs(mesh, forces, r, point.alpha);
    let mut out = Vec::new();
    for surface in 0..mesh.surfaces.len() {
        for j in mesh.surface_strips(surface) {
            let s = &mesh.strips[j];
            let Ok(v) = strip_viscous_with(s, &strips[j], &derivs[j], &flow, r, |cl| {
                polar(j, cl).ok_or(())
            }) else {
                continue;
            };
            let sr = s.chord * s.width;
            out.push(ViscousLoad {
                surface,
                strip: j,
                point: Vec3::new(s.le.x + 0.25 * s.chord, s.le.y, s.le.z),
                force: Vec3::new(v.dcvf.x * sr, v.dcvf.y * sr, v.dcvf.z * sr),
            });
        }
    }
    out
}

/// One body segment's force (BDFORC's per-segment term), from
/// [`crate::Prepared::body_loads`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyLoad {
    /// The body (as `Mesh::bodies` counts them).
    pub body: usize,
    /// The segment of its source line, from node `segment` to the next.
    pub segment: usize,
    /// Where BDFORC applies it: the segment's midpoint.
    pub point: Vec3,
    /// The force per unit dynamic pressure, geometry axes.
    pub force: Vec3,
}

/// The sum of `loads`' forces and their moment about `about`
/// (`sum (point - about) x force`), both per unit dynamic pressure.
#[must_use]
pub fn resultant(loads: &[ElementLoad], about: [f64; 3]) -> (Vec3, Vec3) {
    let (mut f, mut m) = ([0.0; 3], [0.0; 3]);
    for l in loads {
        let r = [
            l.point.x - about[0],
            l.point.y - about[1],
            l.point.z - about[2],
        ];
        let g = [l.force.x, l.force.y, l.force.z];
        for k in 0..3 {
            f[k] += g[k];
        }
        m[0] += r[1] * g[2] - r[2] * g[1];
        m[1] += r[2] * g[0] - r[0] * g[2];
        m[2] += r[0] * g[1] - r[1] * g[0];
    }
    (Vec3::new(f[0], f[1], f[2]), Vec3::new(m[0], m[1], m[2]))
}

/// Why loads cannot be scaled to a dynamic pressure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScaleError {
    /// The dynamic pressure is negative, NaN or infinite.
    DynamicPressure(f64),
}

impl std::fmt::Display for ScaleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DynamicPressure(q) => write!(
                f,
                "dynamic pressure {q} is not a finite number of zero or more"
            ),
        }
    }
}

impl std::error::Error for ScaleError {}

/// `loads` at dynamic pressure `q`: each force times `q`, the points
/// kept. With `q` in pascals and the mesh in metres the forces are in
/// newtons; any consistent units work the same way.
///
/// # Errors
/// [`ScaleError::DynamicPressure`] for a negative, NaN or infinite `q`.
pub fn scaled(loads: &[ElementLoad], q: f64) -> Result<Vec<ElementLoad>, ScaleError> {
    if !(q.is_finite() && q >= 0.0) {
        return Err(ScaleError::DynamicPressure(q));
    }
    Ok(loads
        .iter()
        .map(|l| ElementLoad {
            force: Vec3::new(q * l.force.x, q * l.force.y, q * l.force.z),
            ..*l
        })
        .collect())
}

/// A strip's section pitching couple from VOLAR's section polars (T1118;
/// VOLAR's own, not in AVL): a pure moment, so no force and no point of
/// application in the usual sense; `point` is the strip's quarter-chord
/// point (where [`crate::sfforc::section_moment`] puts it, for a model
/// that wants a node), and the couple's moment about any point is
/// `moment`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoupleLoad {
    /// The surface (as `Mesh::surfaces` counts them, images included).
    pub surface: usize,
    /// The strip, over the whole mesh.
    pub strip: usize,
    /// The strip's quarter-chord point at its leading edge's y and z.
    pub point: Vec3,
    /// The moment per unit dynamic pressure, geometry axes: the section
    /// moment `cm |V_eff|^2` about the strip's spanwise axis times its
    /// area and chord.
    pub moment: Vec3,
}

/// Any of the kinds of load, for one file with every load of a
/// state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Load {
    /// A vortex's bound-leg force ([`element_loads`]).
    Surface(ElementLoad),
    /// A strip's viscous drag ([`viscous_loads`]).
    Viscous(ViscousLoad),
    /// A body segment's force ([`crate::Prepared::body_loads`]).
    Body(BodyLoad),
    /// A strip's section couple (T1118, VOLAR's section polars only).
    Couple(CoupleLoad),
}

/// Every load of one strip as one force and one moment (T2664), for a
/// beam model with a node per strip: from [`strip_loads`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripLoad {
    /// The surface (as `Mesh::surfaces` counts them, images included).
    pub surface: usize,
    /// The strip, over the whole mesh.
    pub strip: usize,
    /// The point `at` of the strip's chord behind its leading edge (`x`
    /// aft, at the leading edge's y and z).
    pub point: Vec3,
    /// The strip's loads' forces summed, geometry axes.
    pub force: Vec3,
    /// Their moment about `point`, a couple's own moment included.
    pub moment: Vec3,
}

/// The surface, viscous and couple loads of `loads` summed strip by strip:
/// one [`StripLoad`] per strip of `mesh` (surface by surface, with a zero
/// force for a strip without loads). Body loads belong to no strip and are
/// left out. The moments are about the point `at` of each strip's chord:
/// 0.25 for the quarter-chord point, or where a beam model's elastic axis
/// lies (0 the leading edge, 1 the trailing edge).
///
/// # Panics
/// If a load names a strip `mesh` lacks.
#[must_use]
pub fn strip_loads(mesh: &Mesh, loads: &[Load], at: f64) -> Vec<StripLoad> {
    let zero = Vec3::new(0.0, 0.0, 0.0);
    let mut sums = vec![(zero, zero); mesh.strips.len()];
    let node = |j: usize| {
        let s = &mesh.strips[j];
        Vec3::new(s.le.x + at * s.chord, s.le.y, s.le.z)
    };
    let add = |a: &mut Vec3, b: Vec3| *a = Vec3::new(a.x + b.x, a.y + b.y, a.z + b.z);
    for l in loads {
        let (j, p, f) = match l {
            Load::Surface(l) => (l.strip, l.point, l.force),
            Load::Viscous(l) => (l.strip, l.point, l.force),
            Load::Couple(l) => {
                add(&mut sums[l.strip].1, l.moment);
                continue;
            }
            Load::Body(_) => continue,
        };
        let n = node(j);
        let r = Vec3::new(p.x - n.x, p.y - n.y, p.z - n.z);
        add(&mut sums[j].0, f);
        add(
            &mut sums[j].1,
            Vec3::new(
                r.y * f.z - r.z * f.y,
                r.z * f.x - r.x * f.z,
                r.x * f.y - r.y * f.x,
            ),
        );
    }
    let mut out = Vec::with_capacity(sums.len());
    for surface in 0..mesh.surfaces.len() {
        for strip in mesh.surface_strips(surface) {
            let (force, moment) = sums[strip];
            out.push(StripLoad {
                surface,
                strip,
                point: node(strip),
                force,
                moment,
            });
        }
    }
    out
}

/// The header line of [`write_strip_csv`].
pub const STRIP_CSV_HEADER: &str = "kind,surface_or_body,strip_or_segment,x,y,z,fx,fy,fz,mx,my,mz";

/// `strips` as CSV (T2664): [`STRIP_CSV_HEADER`], one `strip` line per
/// strip, then one `body` line per body load of `loads` (its force at its
/// own point, so no moment); indices and numbers as [`write_csv`] writes
/// them.
#[must_use]
pub fn write_strip_csv(strips: &[StripLoad], loads: &[Load]) -> String {
    use std::fmt::Write;
    let mut out = format!("{STRIP_CSV_HEADER}\n");
    let mut row = |kind: &str, a: usize, b: usize, v: [Vec3; 3]| {
        let _ = write!(out, "{kind},{a},{b}");
        for v in v {
            let _ = write!(out, ",{:?},{:?},{:?}", v.x, v.y, v.z);
        }
        out.push('\n');
    };
    for s in strips {
        row("strip", s.surface, s.strip, [s.point, s.force, s.moment]);
    }
    for l in loads {
        if let Load::Body(l) = l {
            let none = Vec3::new(0.0, 0.0, 0.0);
            row("body", l.body, l.segment, [l.point, l.force, none]);
        }
    }
    out
}

/// The header line of [`write_csv`].
pub const CSV_HEADER: &str = "kind,surface_or_body,strip_or_segment,vortex,x,y,z,fx,fy,fz";

/// `loads` as CSV for a structural model: [`CSV_HEADER`], then one line
/// per load: its kind (`surface`, `viscous`, `body` or `couple`), the
/// surface and strip (or the body and segment), the vortex (empty for the
/// other kinds), all from 0, then the point and the force (for a
/// `couple`, its moment, in the same three columns) in Rust's shortest
/// form that reads back to the same bits (`{:?}`: `1.5`, `-2.0`, `-0.0`,
/// `1e-300`). Lines end with `\n`.
#[must_use]
pub fn write_csv(loads: &[Load]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(72 * (loads.len() + 1));
    out.push_str(CSV_HEADER);
    out.push('\n');
    for l in loads {
        let (kind, a, b, v, p, f) = match l {
            Load::Surface(l) => (
                "surface",
                l.surface,
                l.strip,
                Some(l.vortex),
                l.point,
                l.force,
            ),
            Load::Viscous(l) => ("viscous", l.surface, l.strip, None, l.point, l.force),
            Load::Body(l) => ("body", l.body, l.segment, None, l.point, l.force),
            Load::Couple(l) => ("couple", l.surface, l.strip, None, l.point, l.moment),
        };
        let v = v.map(|v| v.to_string()).unwrap_or_default();
        let _ = writeln!(
            out,
            "{kind},{a},{b},{v},{:?},{:?},{:?},{:?},{:?},{:?}",
            p.x, p.y, p.z, f.x, f.y, f.z
        );
    }
    out
}

/// Why a loads CSV text cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CsvError {
    /// The first line is not [`CSV_HEADER`] (files written before the
    /// `kind` column included).
    Header,
    /// Line `line` (from 1) is not a load: ten fields, a known kind
    /// (`surface`, `viscous`, `body` or `couple`), two
    /// indices, a vortex index for a surface load and none for the
    /// others, and six numbers.
    Line { line: usize },
}

impl std::fmt::Display for CsvError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Header => write!(f, "the first line is not \"{CSV_HEADER}\""),
            Self::Line { line } => write!(
                f,
                "line {line}: expected a kind (surface, viscous, body or couple), two indices, \
                 a vortex index for a surface load only, and six numbers, separated by commas"
            ),
        }
    }
}

impl std::error::Error for CsvError {}

/// Reads [`write_csv`]'s text back.
///
/// # Errors
/// [`CsvError::Header`] for another first line, [`CsvError::Line`] for a
/// line that is not a load.
pub fn read_csv(text: &str) -> Result<Vec<Load>, CsvError> {
    let mut lines = text.lines();
    if lines.next() != Some(CSV_HEADER) {
        return Err(CsvError::Header);
    }
    let mut out = Vec::new();
    for (k, line) in lines.enumerate() {
        let bad = || CsvError::Line { line: k + 2 };
        let fields: Vec<&str> = line.split(',').collect();
        if fields.len() != 10 {
            return Err(bad());
        }
        let idx = |i: usize| fields[i].parse::<usize>().map_err(|_| bad());
        let num = |i: usize| fields[i].parse::<f64>().map_err(|_| bad());
        let (a, b) = (idx(1)?, idx(2)?);
        let point = Vec3::new(num(4)?, num(5)?, num(6)?);
        let force = Vec3::new(num(7)?, num(8)?, num(9)?);
        let none = || {
            if fields[3].is_empty() {
                Ok(())
            } else {
                Err(bad())
            }
        };
        out.push(match fields[0] {
            "surface" => Load::Surface(ElementLoad {
                surface: a,
                strip: b,
                vortex: idx(3)?,
                point,
                force,
            }),
            "viscous" => {
                none()?;
                Load::Viscous(ViscousLoad {
                    surface: a,
                    strip: b,
                    point,
                    force,
                })
            }
            "body" => {
                none()?;
                Load::Body(BodyLoad {
                    body: a,
                    segment: b,
                    point,
                    force,
                })
            }
            "couple" => {
                none()?;
                Load::Couple(CoupleLoad {
                    surface: a,
                    strip: b,
                    point,
                    moment: force,
                })
            }
            _ => return Err(bad()),
        });
    }
    Ok(out)
}
