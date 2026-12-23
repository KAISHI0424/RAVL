//! Watertight check for STL output (task T129).
//!
//! A CFD mesher such as OpenFOAM's `snappyHexMesh` needs a closed surface:
//! every edge shared by exactly two triangles that run it in opposite
//! directions, no zero-area triangles, and normals that point outward. This
//! module checks a triangle list for exactly that, before VOLAR writes it with
//! [`volar_io::stl`].
//!
//! Vertices are matched by their exact coordinates (with `-0.0` equal to
//! `0.0`), as an STL reader does: two corners a rounding error apart are two
//! different vertices, and the edge between them stays open.

use std::collections::HashMap;
use std::fmt;
use volar_io::stl::Triangle;

/// A closed, outward-facing mesh: its counts, volume and area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Watertight {
    /// Number of triangles (faces).
    pub triangles: usize,
    /// Number of distinct vertices.
    pub vertices: usize,
    /// Number of edges (each shared by two triangles).
    pub edges: usize,
    /// Enclosed volume (positive).
    pub volume: f64,
    /// Surface area.
    pub area: f64,
}

impl Watertight {
    /// Euler characteristic `V - E + F`: 2 for a closed surface without
    /// holes (a sphere), 0 for a torus, `2 - 2g` for `g` handles, and
    /// `2 k` for `k` separate spheres.
    pub fn euler(&self) -> i64 {
        self.vertices as i64 - self.edges as i64 + self.triangles as i64
    }
}

/// Why a mesh is not watertight. Triangle numbers are 0-based.
#[derive(Debug, Clone, PartialEq)]
pub enum WatertightError {
    /// No triangles at all.
    Empty,
    /// A triangle whose corners lie on one line (or coincide).
    ZeroArea { triangle: usize },
    /// A triangle with the same three corners as an earlier one, in either
    /// direction.
    Duplicate { first: usize, second: usize },
    /// Two triangles that run the same edge in the same direction: one of
    /// them is flipped, or more than two triangles meet at the edge.
    SameDirection {
        first: usize,
        second: usize,
        from: [f64; 3],
        to: [f64; 3],
    },
    /// An edge that no other triangle runs in the opposite direction: a hole.
    OpenEdge {
        triangle: usize,
        from: [f64; 3],
        to: [f64; 3],
    },
    /// The enclosed volume is not positive: the normals point inward.
    Inward { volume: f64 },
}

fn point(p: &[f64; 3]) -> String {
    format!("({:e} {:e} {:e})", p[0], p[1], p[2])
}

impl fmt::Display for WatertightError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "mesh has no triangles"),
            Self::ZeroArea { triangle } => write!(f, "triangle {triangle} has zero area"),
            Self::Duplicate { first, second } => {
                write!(f, "triangle {second} repeats triangle {first}")
            }
            Self::SameDirection {
                first,
                second,
                from,
                to,
            } => write!(
                f,
                "triangles {first} and {second} both run edge {} -> {}: a flipped face or an edge of more than two triangles",
                point(from),
                point(to)
            ),
            Self::OpenEdge { triangle, from, to } => write!(
                f,
                "open edge {} -> {} of triangle {triangle}: no triangle runs it the other way",
                point(from),
                point(to)
            ),
            Self::Inward { volume } => write!(
                f,
                "enclosed volume {volume:e} is not positive: the normals point inward"
            ),
        }
    }
}

impl std::error::Error for WatertightError {}

/// Exact key of a vertex: coordinate bits, `-0.0` made `0.0`.
type Key = [u64; 3];

fn key(p: &[f64; 3]) -> Key {
    p.map(|x| if x == 0.0 { 0 } else { x.to_bits() })
}

/// Check that `triangles` form a closed, outward-facing surface.
///
/// The checks run in this order and the first failure is returned: empty
/// mesh, zero-area triangles, duplicated triangles, edges run twice the same
/// way, open edges, then the sign of the volume. Within a check, triangles
/// and their edges `a->b`, `b->c`, `c->a` are taken in order.
pub fn check(triangles: &[Triangle]) -> Result<Watertight, WatertightError> {
    if triangles.is_empty() {
        return Err(WatertightError::Empty);
    }
    for (t, tri) in triangles.iter().enumerate() {
        if tri.normal() == [0.0; 3] {
            return Err(WatertightError::ZeroArea { triangle: t });
        }
    }
    let mut seen: HashMap<[Key; 3], usize> = HashMap::new();
    for (t, tri) in triangles.iter().enumerate() {
        let mut k = tri.vertices.map(|p| key(&p));
        k.sort_unstable();
        if let Some(&first) = seen.get(&k) {
            return Err(WatertightError::Duplicate { first, second: t });
        }
        seen.insert(k, t);
    }
    let edges_of = |tri: &Triangle| {
        let [a, b, c] = tri.vertices;
        [(a, b), (b, c), (c, a)]
    };
    let mut directed: HashMap<(Key, Key), usize> = HashMap::new();
    for (t, tri) in triangles.iter().enumerate() {
        for (from, to) in edges_of(tri) {
            if let Some(&first) = directed.get(&(key(&from), key(&to))) {
                return Err(WatertightError::SameDirection {
                    first,
                    second: t,
                    from,
                    to,
                });
            }
            directed.insert((key(&from), key(&to)), t);
        }
    }
    for (t, tri) in triangles.iter().enumerate() {
        for (from, to) in edges_of(tri) {
            if !directed.contains_key(&(key(&to), key(&from))) {
                return Err(WatertightError::OpenEdge {
                    triangle: t,
                    from,
                    to,
                });
            }
        }
    }
    let mut volume = 0.0;
    let mut area = 0.0;
    for tri in triangles {
        let [a, b, c] = tri.vertices;
        let bxc = [
            b[1] * c[2] - b[2] * c[1],
            b[2] * c[0] - b[0] * c[2],
            b[0] * c[1] - b[1] * c[0],
        ];
        volume += a[0] * bxc[0] + a[1] * bxc[1] + a[2] * bxc[2];
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        area += 0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    }
    // Sum of triple products, divided once: exact for integer meshes.
    volume /= 6.0;
    if volume.is_nan() || volume <= 0.0 {
        return Err(WatertightError::Inward { volume });
    }
    let vertices: std::collections::HashSet<Key> = triangles
        .iter()
        .flat_map(|t| t.vertices.iter().map(key))
        .collect();
    Ok(Watertight {
        triangles: triangles.len(),
        vertices: vertices.len(),
        edges: directed.len() / 2,
        volume,
        area,
    })
}
