//! Lofting a wing surface into a closed triangle mesh, for STL export
//! (tasks T601-T604, split from T125).
//!
//! Each section's airfoil ([`SectionShape`], chord fractions in the
//! section's `(x, z)` plane) is placed in space as AVL places the section
//! ([`PlacedSection`]: leading edge, chord, incidence) into a [`Ring`] of
//! 3D points.
//!
//! The section plane stays parallel to AVL's x-z plane, as AVL's own
//! sections do (dihedral moves the leading edges, not the section planes).

use crate::Vec3;
use crate::placement::PlacedSection;
use crate::section::SectionShape;

/// A section's surface points in space, station by station from the
/// leading edge to the trailing edge.
#[derive(Debug, Clone, PartialEq)]
pub struct Ring {
    /// Upper-surface points.
    pub upper: Vec<Vec3>,
    /// Lower-surface points.
    pub lower: Vec<Vec3>,
}

/// The point at chord fraction `x` and height `z` (in chords) of the
/// section `at`, turned by its incidence about the leading edge as AVL
/// turns the chord line (`CHCOS`, `CHSIN`: a positive incidence raises the
/// leading edge, so the trailing edge goes down):
///
/// `X = Xle + x CHCOS + z CHSIN`, `Y = Yle`, `Z = Zle - x CHSIN + z CHCOS`.
///
/// That is the section turned by its incidence and scaled by its chord. At
/// zero incidence it is AVL's thickness-node placement (`amake.f`:
/// `ZUPN1 = Zle + ZU*CHORD1`); AVL leaves those nodes unturned at other
/// incidences, which only its pressure output uses. A negative chord (a
/// negative x `SCALE`) turns the section half a turn, z included, as in AVL.
pub fn place_point(at: &PlacedSection, x: f64, z: f64) -> Vec3 {
    Vec3::new(
        at.le.x + x * at.chcos + z * at.chsin,
        at.le.y,
        at.le.z - x * at.chsin + z * at.chcos,
    )
}

/// The ring of `shape` placed as `at`: every upper and lower point of the
/// shape through [`place_point`].
pub fn section_ring(shape: &SectionShape, at: &PlacedSection) -> Ring {
    let n = shape.stations();
    Ring {
        upper: (0..n)
            .map(|i| place_point(at, shape.x_upper[i], shape.z_upper[i]))
            .collect(),
        lower: (0..n)
            .map(|i| place_point(at, shape.x_lower[i], shape.z_lower[i]))
            .collect(),
    }
}

/// Leading- and trailing-edge gaps up to this fraction of a ring's chord
/// are closed into one vertex by [`loft_rings`]. Sample airfoils (`d81.avl`)
/// end with gaps of about 1e-17 chords, rounding noise of the camber-line
/// extraction.
pub const EDGE_TOLERANCE: f64 = 1e-12;

/// A triangle mesh with shared vertices. Each triangle lists three vertex
/// indices, counter-clockwise seen from outside (its normal, by the
/// right-hand rule, points out).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct IndexedMesh {
    /// The vertices.
    pub vertices: Vec<Vec3>,
    /// The triangles, as indices into `vertices`.
    pub triangles: Vec<[usize; 3]>,
}

impl IndexedMesh {
    /// Enclosed volume (divergence theorem), positive when the triangles
    /// face outward.
    pub fn volume(&self) -> f64 {
        self.triangles
            .iter()
            .map(|&[a, b, c]| {
                let (a, b, c) = (self.vertices[a], self.vertices[b], self.vertices[c]);
                a.dot(b.cross(c))
            })
            .sum::<f64>()
            / 6.0
    }

    /// The triangles as STL triangles (corners in order, so the STL
    /// normal points out), for [`ravl_io::stl`] and
    /// [`crate::watertight::check`].
    pub fn stl_triangles(&self) -> Vec<ravl_io::stl::Triangle> {
        self.triangles
            .iter()
            .map(|&[a, b, c]| {
                ravl_io::stl::Triangle::new(
                    self.vertices[a].to_array(),
                    self.vertices[b].to_array(),
                    self.vertices[c].to_array(),
                )
            })
            .collect()
    }

    /// The `YDUPLICATE` image of this mesh about the plane y = `ydup`,
    /// placed as AVL places image surfaces and bodies (`SDUPL`, `BDUPL`:
    /// `-y + YOFF` with `YOFF = 2 Ydup`): x and z kept, y mirrored, and each
    /// triangle's last two corners swapped so it still faces outward.
    /// Vertex `i` of the image is the image of vertex `i`.
    // Ported from AVL 3.52 amake.f: SDUPL, BDUPL (YOFF = 2.0*YDUPL; -Y + YOFF)
    pub fn mirrored_y(&self, ydup: f64) -> IndexedMesh {
        IndexedMesh {
            vertices: self
                .vertices
                .iter()
                .map(|&v| crate::vec::mirror_y(v, ydup))
                .collect(),
            triangles: self.triangles.iter().map(|&[a, b, c]| [a, c, b]).collect(),
        }
    }

    /// Total surface area.
    pub fn area(&self) -> f64 {
        self.triangles
            .iter()
            .map(|&[a, b, c]| {
                let (a, b, c) = (self.vertices[a], self.vertices[b], self.vertices[c]);
                0.5 * (b - a).cross(c - a).length()
            })
            .sum()
    }
}

/// A point's `YDUPLICATE` image about y = `ydup` ([`crate::vec::mirror_y`],
/// AVL's `-y + 2 Ydup`), as an array.
pub fn mirror_point_y(p: [f64; 3], ydup: f64) -> [f64; 3] {
    crate::vec::mirror_y(p.into(), ydup).to_array()
}

/// [`IndexedMesh::mirrored_y`] for STL triangles (a body mesh,
/// [`crate::body_mesh::body_mesh`]): every corner mirrored, the last two
/// corners swapped.
pub fn mirror_triangles_y(
    triangles: &[ravl_io::stl::Triangle],
    ydup: f64,
) -> Vec<ravl_io::stl::Triangle> {
    triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.vertices;
            ravl_io::stl::Triangle::new(
                mirror_point_y(a, ydup),
                mirror_point_y(c, ydup),
                mirror_point_y(b, ydup),
            )
        })
        .collect()
}

/// Why rings can't be lofted.
#[derive(Debug, Clone, PartialEq)]
pub enum LoftError {
    /// Fewer than 2 rings.
    TooFewRings(usize),
    /// A ring with fewer than 2 stations, or upper and lower lists of
    /// different lengths.
    BadRing { ring: usize },
    /// Ring `ring` has a different number of stations than the first.
    StationMismatch {
        ring: usize,
        stations: usize,
        expected: usize,
    },
    /// The surfaces of ring `ring` touch at an interior station (or the
    /// ring is flat): the solid would pinch there.
    Pinched { ring: usize, station: usize },
}

impl std::fmt::Display for LoftError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoftError::TooFewRings(n) => write!(f, "{n} sections: lofting needs at least 2"),
            LoftError::BadRing { ring } => {
                write!(f, "section {} has a malformed outline", ring + 1)
            }
            LoftError::StationMismatch {
                ring,
                stations,
                expected,
            } => write!(
                f,
                "section {} has {stations} stations, the first has {expected}",
                ring + 1
            ),
            LoftError::Pinched { ring, station } => write!(
                f,
                "section {}: upper and lower surfaces touch at station {}",
                ring + 1,
                station + 1
            ),
        }
    }
}

impl std::error::Error for LoftError {}

/// The closed, outward-facing triangle mesh lofted through `rings` in
/// order: straight (ruled) between neighbouring rings, which is the
/// station-by-station linear blend of their shapes
/// ([`crate::blend::blend_sections`]), closed at both ends by a tip cap
/// that joins each station's upper and lower points.
///
/// Where a ring's upper and lower points coincide at the leading or
/// trailing edge, within [`EDGE_TOLERANCE`] of its chord (a sharp edge),
/// they are one vertex (the upper point); a blunt edge gets a
/// strip of its own. The tip caps are split at the stations, which keeps
/// them inside the outline for sections whose surfaces don't fold over
/// ([`crate::outline::closed_outline`] checks that). Triangles are turned
/// so the volume is positive, whatever the order of the rings.
///
/// # Errors
/// [`LoftError`] for fewer than 2 rings, malformed or mismatched rings and
/// rings whose surfaces touch between the edges.
pub fn loft_rings(rings: &[Ring]) -> Result<IndexedMesh, LoftError> {
    if rings.len() < 2 {
        return Err(LoftError::TooFewRings(rings.len()));
    }
    let n = rings[0].upper.len();
    let mut mesh = IndexedMesh::default();
    // ids[k] = (upper ids, lower ids) of ring k.
    let mut ids: Vec<(Vec<usize>, Vec<usize>)> = Vec::with_capacity(rings.len());
    for (k, r) in rings.iter().enumerate() {
        if r.upper.len() < 2 || r.lower.len() != r.upper.len() {
            return Err(LoftError::BadRing { ring: k });
        }
        if r.upper.len() != n {
            return Err(LoftError::StationMismatch {
                ring: k,
                stations: r.upper.len(),
                expected: n,
            });
        }
        if let Some(station) = (1..n - 1).find(|&i| r.upper[i] == r.lower[i]) {
            return Err(LoftError::Pinched { ring: k, station });
        }
        if n == 2 && r.upper[0] == r.lower[0] && r.upper[1] == r.lower[1] {
            return Err(LoftError::Pinched {
                ring: k,
                station: 0,
            });
        }
        let mut up = Vec::with_capacity(n);
        let mut lo = Vec::with_capacity(n);
        for &p in &r.upper {
            up.push(mesh.vertices.len());
            mesh.vertices.push(p);
        }
        // Edge points closer than EDGE_TOLERANCE of the chord are one
        // vertex (a sharp edge): a gap of rounding noise would leave a
        // sliver strip that single-precision STL flattens to zero area.
        let tol = EDGE_TOLERANCE * (r.upper[n - 1] - r.upper[0]).length();
        for (i, (&low, &upper_id)) in r.lower.iter().zip(&up).enumerate() {
            if (i == 0 || i == n - 1) && (low - r.upper[i]).length() <= tol {
                lo.push(upper_id);
            } else {
                lo.push(mesh.vertices.len());
                mesh.vertices.push(low);
            }
        }
        ids.push((up, lo));
    }
    let mut quad = |a: usize, b: usize, c: usize, d: usize| {
        for t in [[a, b, c], [a, c, d]] {
            if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
                mesh.triangles.push(t);
            }
        }
    };
    for w in ids.windows(2) {
        let ((u0, l0), (u1, l1)) = (&w[0], &w[1]);
        for i in 0..n - 1 {
            quad(u0[i], u0[i + 1], u1[i + 1], u1[i]);
            quad(l0[i], l1[i], l1[i + 1], l0[i + 1]);
        }
        // Trailing and leading edges (dropped where both rings are sharp).
        quad(u1[n - 1], u0[n - 1], l0[n - 1], l1[n - 1]);
        quad(u0[0], u1[0], l1[0], l0[0]);
    }
    let (first, last) = (&ids[0], &ids[ids.len() - 1]);
    for i in 0..n - 1 {
        quad(first.0[i + 1], first.0[i], first.1[i], first.1[i + 1]);
        quad(last.0[i], last.0[i + 1], last.1[i + 1], last.1[i]);
    }
    if mesh.volume() < 0.0 {
        for t in &mut mesh.triangles {
            t.swap(1, 2);
        }
    }
    Ok(mesh)
}

/// Why a surface has no closed wing mesh.
#[derive(Debug, Clone, PartialEq)]
pub enum WingMeshError {
    /// A section's airfoil could not be read into a shape.
    Shape {
        /// Section index in the surface (from 0).
        section: usize,
        /// The section's line in the `.avl` file.
        line: usize,
    },
    /// A section's shape has no closed outline (flat, crossed, pinched or
    /// folded).
    Outline {
        /// Section index in the surface (from 0).
        section: usize,
        /// The section's line in the `.avl` file.
        line: usize,
        /// Why.
        error: crate::outline::OutlineError,
    },
    /// The rings could not be lofted.
    Loft(LoftError),
}

impl std::fmt::Display for WingMeshError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WingMeshError::Shape { line, .. } => {
                write!(
                    f,
                    "section at line {line}: airfoil shape could not be built"
                )
            }
            WingMeshError::Outline { line, error, .. } => {
                write!(f, "section at line {line}: {error}")
            }
            WingMeshError::Loft(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for WingMeshError {}

/// The closed triangle mesh of one surface of an `.avl` file read from
/// folder `dir` (for `AFILE`s): every section's airfoil
/// ([`crate::section::section_shape`]) placed as AVL places it
/// ([`crate::placement::surface_intervals`]: `SCALE`, `TRANSLATE`, `ANGLE`,
/// leading edge, chord and incidence) and lofted with [`loft_rings`]. The
/// surface itself only: a `YDUPLICATE` image is not included.
///
/// # Errors
/// [`WingMeshError`] when a section has no shape or no closed outline (for
/// example AVL's default flat section), or the rings can't be lofted.
pub fn wing_mesh(
    surface: &ravl_io::avl::Surface,
    dir: &std::path::Path,
) -> Result<IndexedMesh, WingMeshError> {
    let intervals = crate::placement::surface_intervals(surface);
    let mut rings = Vec::with_capacity(surface.sections.len());
    for (k, sec) in surface.sections.iter().enumerate() {
        let shape = crate::section::section_shape(sec, dir).map_err(|_| WingMeshError::Shape {
            section: k,
            line: sec.line,
        })?;
        crate::outline::closed_outline(&shape).map_err(|error| WingMeshError::Outline {
            section: k,
            line: sec.line,
            error,
        })?;
        let at = match intervals.get(k) {
            Some(i) => i.left,
            None => match intervals.last() {
                Some(i) => i.right,
                None => return Err(WingMeshError::Loft(LoftError::TooFewRings(1))),
            },
        };
        rings.push(section_ring(&shape, &at));
    }
    loft_rings(&rings).map_err(WingMeshError::Loft)
}
