//! The velocity influence of a set of horseshoe vortices on a set of points,
//! with image vortices for symmetry and ground planes.

use rayon::prelude::*;
use volar_geom::Vec3;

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
    let lattice = Lattice::new(beta, planes, core, vortices, points.len(), self_test);
    let mut out = vec![Vec3::ZERO; points.len() * vortices.len()];
    if !vortices.is_empty() {
        for (i, (point, row)) in points
            .iter()
            .zip(out.chunks_mut(vortices.len()))
            .enumerate()
        {
            lattice.fill_row(i, point, row);
        }
    }
    out
}

/// [`vvor`] with the rows (points) computed in parallel with `rayon`. Every
/// entry is computed by the same code in the same order as in [`vvor`], so the
/// result is bit-identical to it.
pub fn vvor_par(
    beta: f64,
    planes: &ImagePlanes,
    core: &CoreSize,
    vortices: &[Horseshoe],
    points: &[FieldPoint],
    self_test: bool,
) -> Vec<Vec3> {
    let lattice = Lattice::new(beta, planes, core, vortices, points.len(), self_test);
    let mut out = vec![Vec3::ZERO; points.len() * vortices.len()];
    if !vortices.is_empty() {
        out.par_chunks_mut(vortices.len())
            .zip(points.par_iter())
            .enumerate()
            .for_each(|(i, (row, point))| lattice.fill_row(i, point, row));
    }
    out
}

/// `f` of every row of [`vvor`]'s matrix, in point order, without holding
/// the matrix: each row is bit-identical to the full result's, computed in a
/// buffer of its thread (rows in parallel, as [`vvor_par`]).
pub fn vvor_map_rows<T: Send>(
    beta: f64,
    planes: &ImagePlanes,
    core: &CoreSize,
    vortices: &[Horseshoe],
    points: &[FieldPoint],
    self_test: bool,
    f: impl Fn(&[Vec3]) -> T + Sync + Send,
) -> Vec<T> {
    let lattice = Lattice::new(beta, planes, core, vortices, points.len(), self_test);
    points
        .par_iter()
        .enumerate()
        .map_init(
            || vec![Vec3::ZERO; vortices.len()],
            |row, (i, point)| {
                // fill_row writes every entry.
                lattice.fill_row(i, point, row);
                f(row)
            },
        )
        .collect()
}

/// The inputs of [`vvor`] that every row shares.
struct Lattice<'a> {
    beta: f64,
    planes: &'a ImagePlanes,
    core: &'a CoreSize,
    vortices: &'a [Horseshoe],
    self_test: bool,
    same_count: bool,
}

impl<'a> Lattice<'a> {
    fn new(
        beta: f64,
        planes: &'a ImagePlanes,
        core: &'a CoreSize,
        vortices: &'a [Horseshoe],
        npoints: usize,
        self_test: bool,
    ) -> Self {
        Self {
            beta,
            planes,
            core,
            vortices,
            self_test,
            same_count: npoints == vortices.len(),
        }
    }

    /// Row `i` of the result: the velocities at `point` from every vortex.
    // Ported from AVL 3.52 aic.f: VVOR (the loop body over vortices J for one point I)
    fn fill_row(&self, i: usize, point: &FieldPoint, row: &mut [Vec3]) {
        for (j, slot) in row.iter_mut().enumerate().take(self.vortices.len()) {
            *slot = self.entry(i, point, j);
        }
    }

    /// Entry (`i`, `j`): the velocity at `point` (point `i`) from vortex
    /// `j` with its images.
    // Ported from AVL 3.52 aic.f: VVOR (the loop body for one I, J)
    fn entry(&self, i: usize, point: &FieldPoint, j: usize) -> Vec3 {
        let (beta, planes, core, self_test, same_count) = (
            self.beta,
            self.planes,
            self.core,
            self.self_test,
            self.same_count,
        );
        let hv = &self.vortices[j];
        let fysym = f64::from(planes.iysym);
        let fzsym = f64::from(planes.izsym);
        let yoff = 2.0 * planes.ysym;
        let zoff = 2.0 * planes.zsym;
        let p = point.r;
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
        u + ui
    }
}

/// Some entries of [`vvor`]'s result, each computed by the same code as
/// there (so bit-identical to the full result's entry): for each point
/// `i`, the whole row `i` when `i` is in `rows`, else the entries of the
/// vortices `cols` in that order. Rows run in parallel.
///
/// # Panics
/// When an index is out of range.
pub fn vvor_rows_cols(
    beta: f64,
    planes: &ImagePlanes,
    core: &CoreSize,
    vortices: &[Horseshoe],
    points: &[FieldPoint],
    self_test: bool,
    rows: &[usize],
    cols: &[usize],
) -> Vec<Vec<Vec3>> {
    let lattice = Lattice::new(beta, planes, core, vortices, points.len(), self_test);
    let mut whole = vec![false; points.len()];
    for &i in rows {
        whole[i] = true;
    }
    points
        .par_iter()
        .enumerate()
        .map(|(i, point)| {
            if whole[i] {
                let mut row = vec![Vec3::ZERO; vortices.len()];
                lattice.fill_row(i, point, &mut row);
                row
            } else {
                cols.iter().map(|&j| lattice.entry(i, point, j)).collect()
            }
        })
        .collect()
}

/// Fortran's `MAX(A, B)` for the finite, non-negative values AVL passes here:
/// the larger value.
fn fortran_max(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vortex::PI4INV;
    use proptest::prelude::*;
    use volar_testdata::probe_rows;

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

    fn assert_bits_eq(a: &[Vec3], b: &[Vec3], what: &str) {
        assert_eq!(a.len(), b.len(), "{what}: lengths");
        for (k, (x, y)) in a.iter().zip(b).enumerate() {
            for d in 0..3 {
                assert_eq!(
                    x[d].to_bits(),
                    y[d].to_bits(),
                    "{what}: entry {k}, component {d}"
                );
            }
        }
    }

    #[test]
    fn parallel_is_bit_identical_on_every_probe_case() {
        for (n, c) in cases().iter().enumerate() {
            let args = (
                c.beta,
                &c.planes,
                &c.core,
                &c.vortices[..],
                &c.points[..],
                c.self_test,
            );
            let par = vvor_par(args.0, args.1, args.2, args.3, args.4, args.5);
            assert_bits_eq(&par, &c.wc, &format!("case {} against AVL", n + 1));
            let ser = vvor(args.0, args.1, args.2, args.3, args.4, args.5);
            assert_bits_eq(&par, &ser, &format!("case {} against serial", n + 1));
        }
    }

    /// A deterministic pseudo-random lattice of `n` horseshoes in 3 components,
    /// with control points at 3/4 chord of each (Park-Miller, as the probes).
    fn random_lattice(n: usize, seed: u64) -> (Vec<Horseshoe>, Vec<FieldPoint>) {
        let mut state = seed;
        let mut rnd = || {
            state = state * 48271 % 2_147_483_647;
            2.0 * state as f64 / 2_147_483_647.0 - 1.0
        };
        let mut vortices = Vec::with_capacity(n);
        let mut points = Vec::with_capacity(n);
        for k in 0..n {
            let component = (k % 3) as i32 + 1;
            let a = Vec3::new(rnd(), 5.0 * rnd(), rnd());
            let b = a + Vec3::new(0.1 * rnd(), 0.05 + 0.2 * rnd().abs(), 0.1 * rnd());
            let chord = 0.2 + 0.5 * rnd().abs();
            vortices.push(Horseshoe {
                a,
                b,
                component,
                chord,
            });
            let mid = (a + b) * 0.5;
            points.push(FieldPoint {
                r: mid + Vec3::new(0.5 * chord, 0.0, 0.0),
                component,
            });
        }
        (vortices, points)
    }

    #[test]
    fn parallel_is_bit_identical_on_a_500_vortex_lattice() {
        let (vortices, points) = random_lattice(500, 17_320_508);
        let core = CoreSize {
            chord_fraction: 0.25,
            width_fraction: 2.0,
        };
        let all_planes = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)];
        for (iysym, izsym) in all_planes {
            let planes = ImagePlanes {
                iysym,
                ysym: 0.0,
                izsym,
                zsym: -0.7,
            };
            for (beta, self_test) in [(1.0, true), (0.6, false)] {
                let ser = vvor(beta, &planes, &core, &vortices, &points, self_test);
                let par = vvor_par(beta, &planes, &core, &vortices, &points, self_test);
                assert_eq!(ser.len(), 250_000);
                assert!(ser.iter().all(|v| v.is_finite()));
                assert_bits_eq(
                    &par,
                    &ser,
                    &format!("planes ({iysym}, {izsym}) beta {beta}"),
                );
            }
        }
        // Fewer points than vortices (no inter-component cores) and the reverse.
        let core0 = CoreSize {
            chord_fraction: 0.0,
            width_fraction: 2.0,
        };
        let planes = ImagePlanes {
            iysym: 1,
            ysym: 0.0,
            izsym: 0,
            zsym: 0.0,
        };
        for (nv, np) in [(500, 37), (37, 500)] {
            let (v, _) = random_lattice(nv, 7);
            let (_, p) = random_lattice(np, 11);
            let ser = vvor(0.8, &planes, &core0, &v, &p, false);
            let par = vvor_par(0.8, &planes, &core0, &v, &p, false);
            assert_eq!(ser.len(), nv * np);
            assert_bits_eq(&par, &ser, &format!("{np} points x {nv} vortices"));
        }
    }

    #[test]
    fn empty_inputs_give_empty_results() {
        let (v, p) = random_lattice(4, 3);
        let planes = ImagePlanes {
            iysym: 1,
            ysym: 0.0,
            izsym: 1,
            zsym: 0.0,
        };
        let core = CoreSize {
            chord_fraction: 0.0,
            width_fraction: 2.0,
        };
        for f in [vvor, vvor_par] {
            assert!(f(1.0, &planes, &core, &v, &[], false).is_empty());
            assert!(f(1.0, &planes, &core, &[], &p, false).is_empty());
            assert!(f(1.0, &planes, &core, &[], &[], true).is_empty());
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

    /// Distance from `p` to the nearest leg (bound segment or trailing ray
    /// towards +x) of the horseshoe from `a` to `b`, in coordinates with x
    /// divided by `beta` (the space where `vorvelc` works).
    fn leg_distance(p: Vec3, a: Vec3, b: Vec3, beta: f64) -> f64 {
        let s = |q: Vec3| Vec3::new(q.x / beta, q.y, q.z);
        let (p, a, b) = (s(p), s(a), s(b));
        let ab = b - a;
        let t = if ab.length_squared() > 0.0 {
            ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let ray = |q: Vec3| (p - (q + Vec3::new((p.x - q.x).max(0.0), 0.0, 0.0))).length();
        (p - (a + t * ab)).length().min(ray(a)).min(ray(b))
    }

    /// Distance from `p` to every leg of a horseshoe and of its images.
    fn image_leg_distance(p: Vec3, hv: &Horseshoe, planes: &ImagePlanes, beta: f64) -> f64 {
        let my = |q: Vec3| Vec3::new(q.x, 2.0 * planes.ysym - q.y, q.z);
        let mz = |q: Vec3| Vec3::new(q.x, q.y, 2.0 * planes.zsym - q.z);
        let (a, b) = (hv.a, hv.b);
        [
            (a, b),
            (my(a), my(b)),
            (mz(a), mz(b)),
            (my(mz(a)), my(mz(b))),
        ]
        .iter()
        .map(|&(a, b)| leg_distance(p, a, b, beta))
        .fold(f64::INFINITY, f64::min)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        /// T154: on the plane y = ysym, a wall (`iysym = 1`) leaves no velocity
        /// through the plane (v = 0), and a free surface (`iysym = -1`) leaves
        /// no velocity along it (u = w = 0), whatever the z image does. The
        /// check is to 1e-13 of one leg's velocity scale 2 PI4INV / (beta d).
        #[test]
        fn y_image_plane_boundary_condition(
            hv in horseshoe(), x in coord(), z in coord(), ysym in -1.0f64..1.0,
            iysym in prop_oneof![Just(1), Just(-1)], izsym in -1i32..=1, zsym in -1.0f64..1.0,
            beta in 0.3f64..=1.0, cc in 0.0f64..0.5, cw in 0.0f64..3.0, comp in 1i32..3,
        ) {
            let planes = ImagePlanes { iysym, ysym, izsym, zsym };
            let p = Vec3::new(x, ysym, z);
            let d = image_leg_distance(p, &hv, &planes, beta);
            prop_assume!(d >= 0.05);
            let core = CoreSize { chord_fraction: cc, width_fraction: cw };
            let pt = FieldPoint { r: p, component: comp };
            let v = vvor(beta, &planes, &core, &[hv], &[pt], false)[0];
            let tol = 1e-13 * 2.0 * PI4INV / (beta * d);
            if iysym == 1 {
                prop_assert!(v.y.abs() <= tol, "v = {:?}, tol {:e}", v, tol);
            } else {
                prop_assert!(v.x.abs() <= tol && v.z.abs() <= tol, "v = {:?}, tol {:e}", v, tol);
            }
        }

        /// The same for the plane z = zsym: a ground plane (`izsym = 1`) gives
        /// w = 0 on it, a free surface (`izsym = -1`) gives u = v = 0.
        #[test]
        fn z_image_plane_boundary_condition(
            hv in horseshoe(), x in coord(), y in coord(), zsym in -1.0f64..1.0,
            izsym in prop_oneof![Just(1), Just(-1)], iysym in -1i32..=1, ysym in -1.0f64..1.0,
            beta in 0.3f64..=1.0, cc in 0.0f64..0.5, cw in 0.0f64..3.0, comp in 1i32..3,
        ) {
            let planes = ImagePlanes { iysym, ysym, izsym, zsym };
            let p = Vec3::new(x, y, zsym);
            let d = image_leg_distance(p, &hv, &planes, beta);
            prop_assume!(d >= 0.05);
            let core = CoreSize { chord_fraction: cc, width_fraction: cw };
            let pt = FieldPoint { r: p, component: comp };
            let v = vvor(beta, &planes, &core, &[hv], &[pt], false)[0];
            let tol = 1e-13 * 2.0 * PI4INV / (beta * d);
            if izsym == 1 {
                prop_assert!(v.z.abs() <= tol, "v = {:?}, tol {:e}", v, tol);
            } else {
                prop_assert!(v.x.abs() <= tol && v.y.abs() <= tol, "v = {:?}, tol {:e}", v, tol);
            }
        }

        /// The parallel version equals the serial one bit for bit.
        #[test]
        fn parallel_equals_serial(
            vortices in proptest::collection::vec(horseshoe(), 0..12),
            pts in proptest::collection::vec((vec3(), 1i32..3), 0..12),
            iysym in -1i32..=1, izsym in -1i32..=1, ysym in -1.0f64..1.0, zsym in -1.0f64..1.0,
            beta in 0.2f64..=1.0, cc in 0.0f64..0.5, cw in 0.0f64..3.0, self_test in any::<bool>(),
        ) {
            let points: Vec<FieldPoint> =
                pts.iter().map(|&(r, component)| FieldPoint { r, component }).collect();
            let planes = ImagePlanes { iysym, ysym, izsym, zsym };
            let core = CoreSize { chord_fraction: cc, width_fraction: cw };
            let ser = vvor(beta, &planes, &core, &vortices, &points, self_test);
            let par = vvor_par(beta, &planes, &core, &vortices, &points, self_test);
            prop_assert_eq!(ser.len(), par.len());
            for (x, y) in ser.iter().zip(&par) {
                for d in 0..3 {
                    // NaN (a point on a trailing leg with no core) keeps its bits too.
                    prop_assert_eq!(x[d].to_bits(), y[d].to_bits());
                }
            }
        }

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
