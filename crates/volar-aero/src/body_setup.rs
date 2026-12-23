//! The body velocities AVL's `SETUP` builds for the solver (T240): the
//! bodies' source and doublet strengths for the six unit flows (`SRDSET`),
//! and the velocities they induce at the control points (`WCSRD_U`, which
//! enter the unit-solution right-hand sides) and at the bound-vortex
//! midpoints (`WVSRD_U`, used for the forces).

use volar_geom::Vec3;
use volar_geom::mesh::Mesh;

use crate::body::{BodyLine, UNIT_COMPONENTS, srdset_after, vsrd_par};
use crate::influence::ImagePlanes;

/// The body lines of `mesh` with their SRDSET strengths. Each body's BLEN is
/// read from the node slot after it, as AVL reads it: the next body's first
/// node, the stray node after an image body, or x = 0 past the last slot.
// Ported from AVL 3.52 asetup.f: SETUP (the SRDSET call)
pub fn body_lines(mesh: &Mesh, beta: f64, xyzref: Vec3, iysym: i32) -> Vec<BodyLine> {
    let mut lines: Vec<BodyLine> = mesh
        .bodies
        .iter()
        .map(|b| {
            let nodes = &mesh.body_nodes[b.first_node..b.first_node + b.n_nodes];
            BodyLine {
                nodes: nodes.iter().map(|n| n.point).collect(),
                radii: nodes.iter().map(|n| n.radius).collect(),
                strengths: Vec::new(),
            }
        })
        .collect();
    let after_x: Vec<f64> = mesh
        .bodies
        .iter()
        .map(|b| {
            mesh.body_nodes
                .get(b.first_node + b.n_nodes)
                .map_or(0.0, |n| n.point.x)
        })
        .collect();
    srdset_after(beta, xyzref, iysym, &mut lines, &after_x);
    lines
}

/// The bodies' unit velocities at every vortex element: entry `i * 6 + iu`
/// of `at_control` is `WCSRD_U(1:3, i+1, iu+1)` (at the control point `RC`)
/// and of `at_bound` is `WVSRD_U(1:3, i+1, iu+1)` (at the bound midpoint
/// `RV`), for unit freestream x, y, z and unit rotations about `xyzref`.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyVelocities {
    /// `WCSRD_U`.
    pub at_control: Vec<Vec3>,
    /// `WVSRD_U`.
    pub at_bound: Vec<Vec3>,
}

/// The [`BodyVelocities`] of `mesh` (rows in parallel, bit-identical to a
/// serial run). `srcore` is the source core factor (`SRCORE`).
// Ported from AVL 3.52 asetup.f: SETUP (the SRDSET and VSRD calls)
pub fn body_velocities(
    mesh: &Mesh,
    beta: f64,
    planes: &ImagePlanes,
    srcore: f64,
    xyzref: Vec3,
) -> BodyVelocities {
    let lines = body_lines(mesh, beta, xyzref, planes.iysym);
    let rc: Vec<Vec3> = mesh.vortices.iter().map(|v| v.control_point).collect();
    let rv: Vec<Vec3> = mesh.vortices.iter().map(|v| v.center).collect();
    BodyVelocities {
        at_control: vsrd_par(beta, planes, srcore, &lines, &rc, UNIT_COMPONENTS),
        at_bound: vsrd_par(beta, planes, srcore, &lines, &rv, UNIT_COMPONENTS),
    }
}

/// The source core factor `SRCORE`: the file's `CORE` line, or AVL's
/// default 1 (`avl.f` DEFINI).
pub fn source_core(header: &volar_io::avl::Header) -> f64 {
    header.core.unwrap_or_default().source_factor
}

#[cfg(test)]
mod tests {
    use super::*;
    use volar_geom::mesh::{Body, BodyNode};

    fn body(first_node: usize) -> Body {
        Body {
            name: "B".into(),
            first_node,
            n_nodes: 3,
            length: 0.0,
            surface_area: 0.0,
            volume: 0.0,
            stray_after: false,
        }
    }

    /// Body 1 lies 0.002 off the y = 0 plane. Its BLEN runs to the next
    /// body's first node (x = 10), so 0.002 <= 0.001 * BLEN puts it on the
    /// plane (half area); measured to x = 0 it would not be.
    #[test]
    fn blen_runs_to_the_next_node_slot() {
        let node = |x: f64, y: f64, r: f64| BodyNode {
            point: Vec3::new(x, y, 0.0),
            radius: r,
        };
        let mesh = Mesh {
            bodies: vec![body(0), body(3)],
            body_nodes: vec![
                node(0.0, 0.002, 0.0),
                node(0.5, 0.002, 0.2),
                node(1.0, 0.002, 0.0),
                node(10.0, 5.0, 0.0),
                node(10.5, 5.0, 0.1),
                node(11.0, 5.0, 0.0),
            ],
            ..Mesh::default()
        };
        let xyzref = Vec3::new(0.25, 0.0, 0.0);
        let got = body_lines(&mesh, 1.0, xyzref, 1);
        let mut want = got.clone();
        for w in &mut want {
            w.strengths.clear();
        }
        let mut zero = want.clone();
        srdset_after(1.0, xyzref, 1, &mut want, &[10.0, 0.0]);
        srdset_after(1.0, xyzref, 1, &mut zero, &[0.0, 0.0]);
        assert_eq!(got, want);
        assert_ne!(got[0], zero[0]);
        // Body 2 is far off the plane either way.
        assert_eq!(got[1], zero[1]);
    }
}
