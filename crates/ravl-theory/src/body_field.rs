//! AVL's body field at the surfaces against slender-body theory (T2009,
//! T2010, T2011): shared by the tests and the theory page's table.

use crate::analytic;
use ravl_aero::{
    Flow, body_velocities, core_size, gamsum, image_planes, normalwash_aic, source_core,
    unit_solutions, velocity_matrices, velsum, vinfab,
};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::parse_avl;

/// 5° in radians.
const ALPHA: f64 = 0.087_266_462_599_716_48;

/// One right-side surface's gap to slender-body theory.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceGap {
    /// Surface name from the `.avl` file.
    pub name: String,
    /// Largest gap over the bound legs beyond 4 body radii from the plane
    /// of symmetry.
    pub near: f64,
    /// Largest gap beyond 15 body radii.
    pub far: f64,
    /// Bound legs beyond 4 radii.
    pub n_near: usize,
    /// Bound legs beyond 15 radii.
    pub n_far: usize,
}

/// The gaps of every right-side surface of sample `case` at α = 5°, and
/// the largest body radius `R` (the distance scale). The body part of
/// AVL's bound-leg velocity is total minus the horseshoes' own velocity
/// (WV − VV), split into the crossflow part (free stream `(0, 0, sin α)`)
/// and the axial part (`(cos α, 0, 0)`); theory is
/// [`analytic::slender_body_velocity`] on every body of the file, summed.
/// A bound leg's gap is the larger of the crossflow ratio's distance from
/// 1 and the axial difference over the largest |u| on its strip.
pub fn gaps(case: &str) -> (Vec<SurfaceGap>, f64) {
    let path = ravl_testdata::sample_path(&format!("{case}.avl"));
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, path.parent().unwrap(), false).unwrap();
    let axes: Vec<Vec<[f64; 3]>> = mesh
        .bodies
        .iter()
        .map(|b| {
            mesh.body_nodes[b.first_node..b.first_node + b.n_nodes]
                .iter()
                .map(|n| [n.point.x, n.point.z, n.radius])
                .collect()
        })
        .collect();
    // Largest radius over all bodies: the distance scale.
    let rmax = axes.iter().flatten().map(|a| a[2]).fold(0.0, f64::max);
    let r = f.header.xyz_ref;
    let planes = image_planes(&f.header);
    let core = core_size(&f.header);
    let aic = normalwash_aic(&mesh, 1.0, &planes, &core);
    let bv = body_velocities(
        &mesh,
        1.0,
        &planes,
        source_core(&f.header),
        Vec3::new(r[0], r[1], r[2]),
    );
    let g0 = unit_solutions(&mesh, &aic, r, Some(&bv.at_control)).unwrap();
    let flow = Flow {
        vinf: vinfab(ALPHA, 0.0).v,
        wrot: Vec3::ZERO,
    };
    let circ = gamsum(&g0, &[], &[], &[], &[], &flow);
    let vm = velocity_matrices(&mesh, 1.0, &planes, &core);
    let body_part = |vinf: Vec3| {
        let v = velsum(
            &vm,
            &circ,
            Some(&bv),
            &Flow {
                vinf,
                wrot: Vec3::ZERO,
            },
        );
        (0..mesh.vortices.len())
            .map(|i| v.total.bound[i] - v.horseshoes.bound[i])
            .collect::<Vec<_>>()
    };
    let (sa, ca) = (ALPHA.sin(), ALPHA.cos());
    let cross = body_part(Vec3::new(0.0, 0.0, sa));
    let axial = body_part(Vec3::new(ca, 0.0, 0.0));
    let mut out = Vec::new();
    for (k, s) in mesh.surfaces.iter().enumerate() {
        let strips: Vec<_> = mesh.strips.iter().filter(|st| st.surface == k).collect();
        let y0 = mesh.vortices[strips[0].first_vortex].center.y;
        if s.reflected || y0 < 0.0 {
            continue;
        }
        let (mut near, mut far, mut n_near, mut n_far) = (0.0f64, 0.0f64, 0, 0);
        for st in strips {
            let range = st.first_vortex..st.first_vortex + st.n_vortices;
            let upeak = range
                .clone()
                .map(|i| axial[i].x.abs() / ca)
                .fold(0.0, f64::max);
            for i in range {
                let p = mesh.vortices[i].center;
                if p.y < 4.0 * rmax {
                    continue;
                }
                let (mut ws, mut us) = (0.0, 0.0);
                for a in &axes {
                    let [w, u] = analytic::slender_body_velocity(a, [p.x, p.y, p.z], 20_000);
                    ws += w;
                    us += u;
                }
                let e = (ws / (cross[i].z / sa) - 1.0)
                    .abs()
                    .max((us - axial[i].x / ca).abs() / upeak);
                near = near.max(e);
                n_near += 1;
                if p.y > 15.0 * rmax {
                    far = far.max(e);
                    n_far += 1;
                }
            }
        }
        out.push(SurfaceGap {
            name: s.name.clone(),
            near,
            far,
            n_near,
            n_far,
        });
    }
    (out, rmax)
}
