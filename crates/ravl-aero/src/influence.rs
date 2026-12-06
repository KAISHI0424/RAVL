//! The velocity influence of a set of horseshoe vortices on a set of points,
//! with image vortices for symmetry and ground planes.

use ravl_geom::Vec3;

use crate::vortex::vorvelc;

/// One horseshoe vortex of the lattice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Horseshoe {
    /// `RV1`: start of the bound leg.
    pub a: Vec3,
    /// `RV2`: end of the bound leg.
    pub b: Vec3,
    /// `NCOMPV`: the component (surface group) it belongs to.
    pub component: i32,
    /// `CHORDV`: chord of its strip.
    pub chord: f64,
}

/// A point where velocities are wanted (usually a control point).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldPoint {
    /// `RC`: location.
    pub r: Vec3,
    /// `NCOMPC`: the component it belongs to.
    pub component: i32,
}

/// Image planes, as in the `.avl` header: `iysym`, `izsym` are 0 (none),
/// 1 (regular symmetry, a wall) or -1 (free-surface, antisymmetric).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImagePlanes {
    /// `IYSYM`: image in the plane y = `ysym`.
    pub iysym: i32,
    /// `YSYM`.
    pub ysym: f64,
    /// `IZSYM`: image in the plane z = `zsym` (ground effect).
    pub izsym: i32,
    /// `ZSYM`.
    pub zsym: f64,
}

/// Vortex core sizes for vortices seen from another component.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoreSize {
    /// `VRCOREC`: core radius as a fraction of the strip chord (AVL default 0).
    pub chord_fraction: f64,
    /// `VRCOREW`: core radius as a fraction of the strip width (AVL default 2).
    pub width_fraction: f64,
}

/// The velocity at each point induced by each horseshoe of unit circulation,
/// including the image vortices: entry `i * vortices.len() + j` is
/// `WC_GAM(1:3, i, j)`.
///
/// `beta` = sqrt(1 - Mach^2). Each vortex gets a tiny core, 1e-4 of its
/// spanwise width; when there are as many points as vortices (control points),
/// a vortex seen from a point of another component gets the larger core
/// `max(chord_fraction * chord, width_fraction * width)`. With `self_test`,
/// a point's own bound leg (i = j) is left out. An image bound leg whose
/// midpoint is exactly the point is left out too (regular y symmetry only).
// Ported from AVL 3.52 aic.f: VVOR
pub fn vvor(
    beta: f64,
    planes: &ImagePlanes,
    core: &CoreSize,
    vortices: &[Horseshoe],
    points: &[FieldPoint],
    self_test: bool,
) -> Vec<Vec3> {
    let fysym = f64::from(planes.iysym);
    let fzsym = f64::from(planes.izsym);
    let yoff = 2.0 * planes.ysym;
    let zoff = 2.0 * planes.zsym;
    let same_count = points.len() == vortices.len();

    let mut out = Vec::with_capacity(points.len() * vortices.len());
    for (i, point) in points.iter().enumerate() {
        let p = point.r;
        for (j, hv) in vortices.iter().enumerate() {
            let (r1, r2) = (hv.a, hv.b);
            let dsyz = ((r2.y - r1.y) * (r2.y - r1.y) + (r2.z - r1.z) * (r2.z - r1.z)).sqrt();
            let mut rcore = 0.0001 * dsyz;
            if same_count && point.component != hv.component {
                rcore = fortran_max(core.chord_fraction * hv.chord, core.width_fraction * dsyz);
            }

            // The real vortex.
            let bound = !(self_test && i == j);
            let mut u = vorvelc(p, bound, r1, r2, beta, rcore);
            let mut ui = Vec3::ZERO;

            if planes.iysym != 0 {
                // The y-image vortex.
                let mut bound = true;
                if planes.iysym == 1 {
                    let ave = Vec3::new(
                        0.5 * (r1.x + r2.x),
                        yoff - 0.5 * (r1.y + r2.y),
                        0.5 * (r1.z + r2.z),
                    );
                    if p.x == ave.x && p.y == ave.y && p.z == ave.z {
                        bound = false;
                    }
                }
                ui = vorvelc(
                    p,
                    bound,
                    Vec3::new(r2.x, yoff - r2.y, r2.z),
                    Vec3::new(r1.x, yoff - r1.y, r1.z),
                    beta,
                    rcore,
                ) * fysym;
            }

            if planes.izsym != 0 {
                // The z-image vortex.
                let uii = vorvelc(
                    p,
                    true,
                    Vec3::new(r2.x, r2.y, zoff - r2.z),
                    Vec3::new(r1.x, r1.y, zoff - r1.z),
                    beta,
                    rcore,
                );
                u += uii * fzsym;
                if planes.iysym != 0 {
                    // The y,z-image vortex.
                    let uii = vorvelc(
                        p,
                        true,
                        Vec3::new(r1.x, yoff - r1.y, zoff - r1.z),
                        Vec3::new(r2.x, yoff - r2.y, zoff - r2.z),
                        beta,
                        rcore,
                    );
                    ui += uii * fysym * fzsym;
                }
            }
            out.push(u + ui);
        }
    }
    out
}

/// Fortran's `MAX(A, B)` for the finite, non-negative values AVL passes here:
/// the larger value.
fn fortran_max(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use ravl_testdata::probe_rows;

    struct Case {
        beta: f64,
        planes: ImagePlanes,
        core: CoreSize,
        self_test: bool,
        vortices: Vec<Horseshoe>,
        points: Vec<FieldPoint>,
        wc: Vec<Vec3>,
    }

    /// The VVOR probe's cases (see `tools/probes/src/vvor.f90` for the tags).
    fn cases() -> Vec<Case> {
        let rows = probe_rows("vvor").unwrap();
        let mut cases: Vec<Case> = Vec::new();
        for r in &rows {
            let v3 = |k: usize| Vec3::new(r[k], r[k + 1], r[k + 2]);
            match r[0] as i32 {
                1 => cases.push(Case {
                    beta: r[10],
                    planes: ImagePlanes {
                        iysym: r[4] as i32,
                        ysym: r[5],
                        izsym: r[6] as i32,
                        zsym: r[7],
                    },
                    core: CoreSize {
                        chord_fraction: r[8],
                        width_fraction: r[9],
                    },
                    self_test: r[11] == 1.0,
                    vortices: Vec::new(),
                    points: Vec::new(),
                    wc: Vec::new(),
                }),
                2 => cases.last_mut().unwrap().vortices.push(Horseshoe {
                    a: v3(3),
                    b: v3(6),
                    component: r[9] as i32,
                    chord: r[10],
                }),
                3 => cases.last_mut().unwrap().points.push(FieldPoint {
                    r: v3(3),
                    component: r[6] as i32,
                }),
                4 => cases.last_mut().unwrap().wc.push(v3(4)),
                tag => panic!("unknown tag {tag}"),
            }
        }
        cases
    }

    #[test]
    fn bit_identical_to_avl_for_every_probe_case() {
        let cases = cases();
        assert_eq!(cases.len(), 33);
        for (n, c) in cases.iter().enumerate() {
            let got = vvor(
                c.beta,
                &c.planes,
                &c.core,
                &c.vortices,
                &c.points,
                c.self_test,
            );
            assert_eq!(got.len(), c.wc.len(), "case {}", n + 1);
            for (k, (g, w)) in got.iter().zip(&c.wc).enumerate() {
                let (i, j) = (k / c.vortices.len() + 1, k % c.vortices.len() + 1);
                for d in 0..3 {
                    assert_eq!(
                        g[d].to_bits(),
                        w[d].to_bits(),
                        "case {}, point {i}, vortex {j}, component {d}: {:e} vs AVL {:e}",
                        n + 1,
                        g[d],
                        w[d]
                    );
                }
            }
        }
    }

    #[test]
    fn image_midpoint_rule_changes_the_result() {
        // Case 25 puts point 1 exactly at the y-image of vortex 2's midpoint.
        // Dropping AVL's rule must change that one entry, which the probe pins.
        let c = &cases()[24];
        assert_eq!(c.planes.iysym, 1);
        let p = c.points[0].r;
        let hv = c.vortices[1];
        assert_eq!(
            p,
            Vec3::new(
                0.5 * (hv.a.x + hv.b.x),
                -0.5 * (hv.a.y + hv.b.y),
                0.5 * (hv.a.z + hv.b.z)
            )
        );
        let with_image_bound = vorvelc(
            p,
            true,
            Vec3::new(hv.b.x, -hv.b.y, hv.b.z),
            Vec3::new(hv.a.x, -hv.a.y, hv.a.z),
            1.0,
            0.0,
        );
        let without = vorvelc(
            p,
            false,
            Vec3::new(hv.b.x, -hv.b.y, hv.b.z),
            Vec3::new(hv.a.x, -hv.a.y, hv.a.z),
            1.0,
            0.0,
        );
        assert!((with_image_bound - without).abs().max_element() > 1e-3);
    }

    fn coord() -> impl Strategy<Value = f64> {
        -2.0f64..2.0
    }

    fn vec3() -> impl Strategy<Value = Vec3> {
        (coord(), coord(), coord()).prop_map(|(x, y, z)| Vec3::new(x, y, z))
    }

    fn horseshoe() -> impl Strategy<Value = Horseshoe> {
        (vec3(), vec3(), 1i32..3, 0.1f64..1.0).prop_map(|(a, b, component, chord)| Horseshoe {
            a,
            b,
            component,
            chord,
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        /// With no image planes every entry is the plain horseshoe velocity.
        #[test]
        fn no_planes_is_plain_vorvelc(
            vs in prop::collection::vec(horseshoe(), 1..4),
            ps in prop::collection::vec((vec3(), 1i32..3), 1..4),
            beta in 0.3f64..=1.0,
        ) {
            let points: Vec<FieldPoint> = ps.iter().map(|&(r, component)| FieldPoint { r, component }).collect();
            let planes = ImagePlanes { iysym: 0, ysym: 0.0, izsym: 0, zsym: 0.0 };
            let core = CoreSize { chord_fraction: 0.0, width_fraction: 2.0 };
            let wc = vvor(beta, &planes, &core, &vs, &points, false);
            for (i, p) in points.iter().enumerate() {
                for (j, hv) in vs.iter().enumerate() {
                    let width = Vec3::new(0.0, hv.b.y - hv.a.y, hv.b.z - hv.a.z).length();
                    let rcore = if points.len() == vs.len() && p.component != hv.component {
                        (2.0 * width).max(0.0)
                    } else {
                        0.0001 * width
                    };
                    let want = vorvelc(p.r, true, hv.a, hv.b, beta, rcore);
                    let got = wc[i * vs.len() + j];
                    prop_assert!((got - want).abs().max_element() <= 1e-15 * (1.0 + want.abs().max_element()));
                }
            }
        }

        /// A y-symmetry plane at y = 0 makes the influence on a point equal to
        /// the real vortex at the point plus the real vortex at the mirrored
        /// point (mirrored back), times the symmetry sign.
        #[test]
        fn y_image_equals_mirrored_point(hv in horseshoe(), p in vec3(), sign in prop_oneof![Just(1), Just(-1)]) {
            prop_assume!(p.y.abs() > 1e-3);
            let planes = ImagePlanes { iysym: sign, ysym: 0.0, izsym: 0, zsym: 0.0 };
            let core = CoreSize { chord_fraction: 0.0, width_fraction: 2.0 };
            let pts = [FieldPoint { r: p, component: 1 }, FieldPoint { r: Vec3::new(9.0, 9.0, 9.0), component: 1 }];
            let wc = vvor(1.0, &planes, &core, &[hv], &pts, false);
            let width = Vec3::new(0.0, hv.b.y - hv.a.y, hv.b.z - hv.a.z).length();
            let rc = 0.0001 * width;
            let real = vorvelc(p, true, hv.a, hv.b, 1.0, rc);
            let m = Vec3::new(p.x, -p.y, p.z);
            let at_mirror = vorvelc(m, true, hv.a, hv.b, 1.0, rc);
            let image = Vec3::new(at_mirror.x, -at_mirror.y, at_mirror.z) * f64::from(sign);
            let want = real + image;
            prop_assert!((wc[0] - want).abs().max_element() <= 1e-12 * (1.0 + want.abs().max_element()),
                "{:?} {:?}", wc[0], want);
        }
    }
}
