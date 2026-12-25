//! Triangle quality of a mesh (task T659): the smallest corner angle and
//! the largest edge ratio, with the triangles that have them. A mesher
//! such as OpenFOAM's `snappyHexMesh` struggles with slivers (tiny angles)
//! and long thin triangles (large edge ratios), so `volar stl --info` can
//! show where they are.

use volar_io::stl::Triangle;
use volar_math::Portable;

/// The worst triangles of a mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshQuality {
    /// The smallest corner angle of any triangle, in radians.
    pub min_angle: f64,
    /// The first triangle (index) with that angle.
    pub min_angle_triangle: usize,
    /// The largest ratio of a triangle's longest edge to its shortest.
    pub max_edge_ratio: f64,
    /// The first triangle (index) with that ratio.
    pub max_edge_ratio_triangle: usize,
}

fn sub(p: [f64; 3], q: [f64; 3]) -> [f64; 3] {
    [p[0] - q[0], p[1] - q[1], p[2] - q[2]]
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// The angle between `u` and `v`, as `atan2(|u x v|, u . v)` (accurate for
/// angles near 0 and pi, unlike `acos`).
fn angle(u: [f64; 3], v: [f64; 3]) -> f64 {
    let c = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    norm(c).patan2(u[0] * v[0] + u[1] * v[1] + u[2] * v[2])
}

/// The three corner angles of a triangle, at its first, second and third
/// corner (radians). A triangle with two equal corners has a 0 angle there
/// and an undefined (0) one at each of the equal corners.
pub fn corner_angles(t: &Triangle) -> [f64; 3] {
    let [a, b, c] = t.vertices;
    [
        angle(sub(b, a), sub(c, a)),
        angle(sub(c, b), sub(a, b)),
        angle(sub(a, c), sub(b, c)),
    ]
}

/// The ratio of a triangle's longest edge to its shortest (infinite when
/// two corners are equal).
pub fn edge_ratio(t: &Triangle) -> f64 {
    let [a, b, c] = t.vertices;
    let e = [norm(sub(b, a)), norm(sub(c, b)), norm(sub(a, c))];
    let hi = e[0].max(e[1]).max(e[2]);
    let lo = e[0].min(e[1]).min(e[2]);
    hi / lo
}

/// [`MeshQuality`] of `triangles`; `None` for no triangles. Ties go to the
/// first triangle.
pub fn mesh_quality(triangles: &[Triangle]) -> Option<MeshQuality> {
    let mut q: Option<MeshQuality> = None;
    for (i, t) in triangles.iter().enumerate() {
        let a = corner_angles(t).into_iter().fold(f64::INFINITY, f64::min);
        let r = edge_ratio(t);
        match &mut q {
            None => {
                q = Some(MeshQuality {
                    min_angle: a,
                    min_angle_triangle: i,
                    max_edge_ratio: r,
                    max_edge_ratio_triangle: i,
                });
            }
            Some(q) => {
                if a < q.min_angle {
                    q.min_angle = a;
                    q.min_angle_triangle = i;
                }
                if r > q.max_edge_ratio {
                    q.max_edge_ratio = r;
                    q.max_edge_ratio_triangle = i;
                }
            }
        }
    }
    q
}
