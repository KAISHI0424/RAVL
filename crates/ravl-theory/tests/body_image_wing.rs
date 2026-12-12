//! T2024: how bd's fuselage pod reaches the wing through its ground
//! image, against the image slender-body field.
//!
//! The test puts a ground plane (`IZSYM = 1`) 0.5, 1, 2 and 3 pod
//! diameters below the pod's axis and takes AVL's body velocity at the
//! wing's control points (`WCSRD_U`, [`body_velocities`]) with the ground
//! minus the same in free air: that is the field of the image body alone.
//! It splits it into the crossflow part (unit free stream along z) and
//! the displacement part (unit free stream along x).
//!
//! Theory (Milne-Thomson, *Theoretical Hydrodynamics*, method of images;
//! Katz & Plotkin §3.3 and §3.5; Ashley & Landahl ch. 6): a plane wall
//! reflects a source line as a source line of the same sign and a
//! doublet line pointing along the wall's normal as one of the opposite
//! sign. So the image's crossflow normalwash is minus
//! [`analytic::doublet_line_velocity`] on the mirrored axis, and its
//! displacement normalwash is [`analytic::source_line_velocity`] there
//! (20 000 midpoint steps each).
//!
//! The gap at each control point is `|w_avl − w_theory|` over the size
//! `|v|` of the theoretical image velocity there: the normalwash alone
//! crosses zero on the line where the wing passes the image's dipole
//! cone, so a ratio of the w values themselves means nothing near it.
//!
//! Findings:
//! - AVL mirrors the body correctly in the ground plane: the crossflow
//!   image changes sign and the source image keeps it, as theory says.
//! - Beyond 15 body radii from the image axis the image normalwash is
//!   slender-body theory within 0.7% (crossflow) and 0.2% (displacement)
//!   at every height. From 4 radii out the crossflow gap grows to 8%
//!   (h/D = 1) because AVL's body strengths are constant on each of its
//!   11 segments, as in free air (T2009).
//! - At the root strip the image's crossflow normalwash is 0.91 of the
//!   pod's own at h/D = 0.5, 0.54 at 1, 0.20 at 2 and 0.09 at 3 (largest
//!   |w| on the strip): close to the ground the image matters as much as
//!   the body, and it fades roughly as the inverse square of the height.

use ravl_aero::{BodyVelocities, body_velocities, image_planes, source_core};
use ravl_geom::Vec3;
use ravl_geom::mesh::{BodyNode, Mesh};
use ravl_io::avl::parse_avl;
use ravl_theory::analytic;

/// Ground heights below the pod axis, in pod diameters.
const HEIGHTS: [f64; 4] = [0.5, 1.0, 2.0, 3.0];

/// bd with the ground plane `(izsym, zsym)`: its mesh and body velocities.
fn bd(izsym: i32, zsym: f64) -> (Mesh, BodyVelocities) {
    let path = ravl_testdata::sample_path("bd.avl");
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let mut f = parse_avl(&text).unwrap();
    f.header.izsym = izsym;
    f.header.zsym = zsym;
    let mesh = Mesh::from_avl(&f, path.parent().unwrap(), false).unwrap();
    let r = f.header.xyz_ref;
    let bv = body_velocities(
        &mesh,
        1.0,
        &image_planes(&f.header),
        source_core(&f.header),
        Vec3::new(r[0], r[1], r[2]),
    );
    (mesh, bv)
}

/// Gaps and sizes at one height.
struct Height {
    hd: f64,
    /// Largest gaps beyond 4 and 15 body radii: (crossflow, displacement).
    near: (f64, f64),
    far: (f64, f64),
    n_near: usize,
    n_far: usize,
    /// Image crossflow normalwash over the pod's own at the root
    /// strip's control points (largest |w| of each).
    root_ratio: f64,
}

fn heights() -> Vec<Height> {
    let (mesh, free) = bd(0, 0.0);
    assert_eq!(mesh.bodies.len(), 1);
    let b = &mesh.bodies[0];
    let nodes: Vec<BodyNode> = mesh.body_nodes[b.first_node..b.first_node + b.n_nodes].to_vec();
    let rmax = nodes.iter().map(|n| n.radius).fold(0.0, f64::max);
    let d = 2.0 * rmax;
    let za = nodes[nodes.len() / 2].point.z;
    let mag = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let mut out = Vec::new();
    for hd in HEIGHTS {
        let zg = za - hd * d;
        let (gmesh, ground) = bd(1, zg);
        assert_eq!(gmesh.vortices.len(), mesh.vortices.len());
        let image: Vec<[f64; 3]> = nodes
            .iter()
            .map(|n| [n.point.x, 2.0 * zg - n.point.z, n.radius])
            .collect();
        let zi = 2.0 * zg - za;
        let mut h = Height {
            hd,
            near: (0.0, 0.0),
            far: (0.0, 0.0),
            n_near: 0,
            n_far: 0,
            root_ratio: 0.0,
        };
        for (k, st) in mesh.strips.iter().filter(|s| s.surface == 0).enumerate() {
            let (mut wi, mut wo) = (0.0f64, 0.0f64);
            for i in st.first_vortex..st.first_vortex + st.n_vortices {
                let p = mesh.vortices[i].control_point;
                assert_eq!(p, gmesh.vortices[i].control_point);
                let wc = ground.at_control[i * 6 + 2].z - free.at_control[i * 6 + 2].z;
                let wa = ground.at_control[i * 6].z - free.at_control[i * 6].z;
                wi = wi.max(wc.abs());
                wo = wo.max(free.at_control[i * 6 + 2].z.abs());
                let c = analytic::doublet_line_velocity(&image, [p.x, p.y, p.z], 20_000);
                let a = analytic::source_line_velocity(&image, [p.x, p.y, p.z], 20_000);
                let ec = (wc + c[2]).abs() / mag(c);
                let ea = (wa - a[2]).abs() / mag(a);
                let dist = (p.y * p.y + (p.z - zi).powi(2)).sqrt() / rmax;
                if dist > 4.0 {
                    h.near = (h.near.0.max(ec), h.near.1.max(ea));
                    h.n_near += 1;
                }
                if dist > 15.0 {
                    h.far = (h.far.0.max(ec), h.far.1.max(ea));
                    h.n_far += 1;
                }
            }
            if k == 0 {
                h.root_ratio = wi / wo;
            }
        }
        out.push(h);
    }
    out
}

#[test]
fn bd_body_image_at_the_wing_is_the_image_slender_body() {
    let hs = heights();
    let mut last = f64::INFINITY;
    for h in &hs {
        println!(
            "h/D {:.1}: beyond 4R ({} pts) crossflow {:.4} displacement {:.4}; \
             beyond 15R ({} pts) {:.4} {:.4}; root image/own {:.3}",
            h.hd, h.n_near, h.near.0, h.near.1, h.n_far, h.far.0, h.far.1, h.root_ratio
        );
        assert!(h.n_near > 150 && h.n_far > 100, "{} {}", h.n_near, h.n_far);
        assert!(h.far.0 < 0.008 && h.far.1 < 0.003, "{:?}", h.far);
        assert!(h.near.0 < 0.09 && h.near.1 < 0.03, "{:?}", h.near);
        // The image weakens with height.
        assert!(h.root_ratio < last, "{} {last}", h.root_ratio);
        last = h.root_ratio;
    }
}
