//! AVL's Trefftz-plane far-field forces (`TPFORC` in atpforc.f), in parts:
//! the Prandtl-Glauert matrix (`PGMAT`) and the wake trace of each strip
//! (T327), the strip circulations and the wake's velocities on the trace
//! (T328).

use std::f64::consts::PI;

use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;

use crate::gamsum::Circulation;
use crate::influence::{CoreSize, ImagePlanes};
use crate::unit::UNITS;

/// `PGMAT`'s Prandtl-Glauert transformation `(xi, eta, zeta) = P (x, y, z)`
/// and its derivatives with respect to Mach, alpha and beta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PgMatrix {
    /// `P(K, L)` as `p[K - 1][L - 1]`.
    pub p: [[f64; 3]; 3],
    /// `P_M`: d`P`/d(Mach).
    pub p_m: [[f64; 3]; 3],
    /// `P_A`: d`P`/d(alpha).
    pub p_a: [[f64; 3]; 3],
    /// `P_B`: d`P`/d(beta).
    pub p_b: [[f64; 3]; 3],
}

impl PgMatrix {
    /// `P` applied to `r`, summed as AVL does
    /// (`P(K,1)*R(1) + P(K,2)*R(2) + P(K,3)*R(3)`).
    #[must_use]
    pub fn apply(&self, r: Vec3) -> Vec3 {
        let row = |k: usize| self.p[k][0] * r.x + self.p[k][1] * r.y + self.p[k][2] * r.z;
        Vec3::new(row(0), row(1), row(2))
    }
}

/// `PGMAT(MACH, ALFA, BETA)`: angles in radians. At Mach >= 1 the
/// entries holding `1/sqrt(1 - Mach^2)` are not finite, as in AVL.
// Ported from AVL 3.52 atpforc.f: PGMAT
#[must_use]
pub fn pg_matrix(mach: f64, alfa: f64, beta: f64) -> PgMatrix {
    let binv = 1.0 / (1.0 - mach * mach).sqrt();
    let bi_m = mach * (binv * binv * binv);
    let (sina, cosa) = (alfa.sin(), alfa.cos());
    let (sinb, cosb) = (beta.sin(), beta.cos());
    PgMatrix {
        p: [
            [cosa * cosb * binv, -sinb * binv, sina * cosb * binv],
            [cosa * sinb, cosb, sina * sinb],
            [-sina, 0.0, cosa],
        ],
        p_m: [
            [cosa * cosb * bi_m, -sinb * bi_m, sina * cosb * bi_m],
            [0.0; 3],
            [0.0; 3],
        ],
        p_a: [
            [-sina * cosb * binv, 0.0, cosa * cosb * binv],
            [-sina * sinb, 0.0, cosa * sinb],
            [-cosa, 0.0, -sina],
        ],
        p_b: [
            [-cosa * sinb * binv, -cosb * binv, -sina * sinb * binv],
            [cosa * cosb, -sinb, sina * cosb],
            [0.0; 3],
        ],
    }
}

/// One strip's wake trace in the Trefftz plane: its last vortex's
/// bound-leg ends (`RT1`, `RT2`) and control point (`RTC`) in PGMAT's
/// axes, and the trace's normal (`NY`, `NZ`) in the y-z plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TraceStrip {
    /// `RT1(1:3, j)`.
    pub rt1: Vec3,
    /// `RT2(1:3, j)`.
    pub rt2: Vec3,
    /// `RTC(1:3, j)`.
    pub rtc: Vec3,
    /// `NY = -DZT / DST`.
    pub ny: f64,
    /// `NZ = DYT / DST`.
    pub nz: f64,
}

impl TraceStrip {
    /// The trace of a strip whose last vortex's leg ends and control point
    /// are already in PGMAT's axes; the normal as TPFORC computes it.
    #[must_use]
    pub fn from_points(rt1: Vec3, rt2: Vec3, rtc: Vec3) -> TraceStrip {
        let dyt = rt2.y - rt1.y;
        let dzt = rt2.z - rt1.z;
        let dst = (dyt * dyt + dzt * dzt).sqrt();
        TraceStrip {
            rt1,
            rt2,
            rtc,
            ny: -dzt / dst,
            nz: dyt / dst,
        }
    }

    /// `DYT`, `DZT`: the trace's extent in y and z.
    #[must_use]
    pub fn extent(&self) -> (f64, f64) {
        (self.rt2.y - self.rt1.y, self.rt2.z - self.rt1.z)
    }
}

/// TPFORC's wake trace of every strip of `mesh` at `mach` (alpha = beta =
/// 0 in PGMAT, so only x is scaled, by `1/sqrt(1 - Mach^2)`). A strip
/// whose trace has no y-z extent gets a NaN normal, as in AVL.
///
/// # Panics
/// If a strip has no vortex.
// Ported from AVL 3.52 atpforc.f: TPFORC (wind-axis trace, normals)
#[must_use]
pub fn trefftz_trace(mesh: &Mesh, mach: f64) -> Vec<TraceStrip> {
    let p = pg_matrix(mach, 0.0, 0.0);
    mesh.strips
        .iter()
        .map(|s| {
            assert!(s.n_vortices > 0, "a strip without vortices");
            let v = &mesh.vortices[s.first_vortex + s.n_vortices - 1];
            TraceStrip::from_points(p.apply(v.left), p.apply(v.right), p.apply(v.control_point))
        })
        .collect()
}

/// One strip's total circulation (`GAMS`) and its sensitivities: the sum
/// of its vortices' `GAM`, `GAM_U`, `GAM_D`, `GAM_G` in chordwise order.
#[derive(Debug, Clone, PartialEq)]
pub struct StripCirculation {
    /// `GAMS(j)`.
    pub gams: f64,
    /// `GAMS_U(j, 1:6)`.
    pub gams_u: [f64; UNITS],
    /// `GAMS_D(j, n)` per control variable.
    pub gams_d: Vec<f64>,
    /// `GAMS_G(j, n)` per design variable.
    pub gams_g: Vec<f64>,
}

/// TPFORC's `GAMS`: every strip's circulation summed over its vortices
/// (every strip, whether or not its surface counts in the total loads).
// Ported from AVL 3.52 atpforc.f: TPFORC (strip circulations)
#[must_use]
pub fn strip_circulations(mesh: &Mesh, circ: &Circulation) -> Vec<StripCirculation> {
    mesh.strips
        .iter()
        .map(|s| {
            let range = s.first_vortex..s.first_vortex + s.n_vortices;
            let sum = |g: &[f64]| g[range.clone()].iter().fold(0.0, |a, x| a + x);
            StripCirculation {
                gams: sum(&circ.gam),
                gams_u: std::array::from_fn(|u| sum(&circ.gam_u[u])),
                gams_d: circ.gam_d.iter().map(|g| sum(g)).collect(),
                gams_g: circ.gam_g.iter().map(|g| sum(g)).collect(),
            }
        })
        .collect()
}

/// The crossflow velocity the trailing wake induces at one strip's trace
/// centre (`RTC`), its sensitivities, and the wake downwash `DWWAKE`.
#[derive(Debug, Clone, PartialEq)]
pub struct TraceVelocity {
    /// `VY`.
    pub vy: f64,
    /// `VZ`.
    pub vz: f64,
    /// `DWWAKE(j) = -(NY*VY + NZ*VZ)`.
    pub dwwake: f64,
    /// `VY_U(1:6)`.
    pub vy_u: [f64; UNITS],
    /// `VZ_U(1:6)`.
    pub vz_u: [f64; UNITS],
    /// `VY_D(n)` per control variable.
    pub vy_d: Vec<f64>,
    /// `VZ_D(n)`.
    pub vz_d: Vec<f64>,
    /// `VY_G(n)` per design variable.
    pub vy_g: Vec<f64>,
    /// `VZ_G(n)`.
    pub vz_g: Vec<f64>,
}

/// TPFORC's Trefftz-plane velocities: at each strip's trace centre, the
/// 2D vortex pairs of every strip's trace (`trace`, from
/// [`trefftz_trace`]) with strength `GAMS` (`gams`, from
/// [`strip_circulations`]), plus their images in `planes`. Wakes of other
/// components get AVL's core, `max(VRCOREC * chord, VRCOREW * width)`;
/// image wakes get none.
///
/// AVL quirk kept: for the image in both planes (`IYSYM` and `IZSYM` both
/// set), the velocity adds the pair but its sensitivities subtract it.
///
/// # Panics
/// If `trace` or `gams` does not hold one entry per strip.
// Ported from AVL 3.52 atpforc.f: TPFORC (loops 30 and 40, velocities)
#[must_use]
pub fn trace_velocities(
    mesh: &Mesh,
    trace: &[TraceStrip],
    gams: &[StripCirculation],
    planes: ImagePlanes,
    core: CoreSize,
) -> Vec<TraceVelocity> {
    let ns = mesh.strips.len();
    assert_eq!(trace.len(), ns, "one trace per strip");
    assert_eq!(gams.len(), ns, "one circulation per strip");
    let hpi = 1.0 / (2.0 * PI);
    let yoff = 2.0 * planes.ysym;
    let zoff = 2.0 * planes.zsym;
    let (iy, iz) = (f64::from(planes.iysym), f64::from(planes.izsym));
    let comp = |j: usize| mesh.surfaces[mesh.strips[j].surface].component;
    (0..ns)
        .map(|jc| {
            let (yc, zc) = (trace[jc].rtc.y, trace[jc].rtc.z);
            let nd = gams[jc].gams_d.len();
            let ng = gams[jc].gams_g.len();
            let mut v = TraceVelocity {
                vy: 0.0,
                vz: 0.0,
                dwwake: 0.0,
                vy_u: [0.0; UNITS],
                vz_u: [0.0; UNITS],
                vy_d: vec![0.0; nd],
                vz_d: vec![0.0; nd],
                vy_g: vec![0.0; ng],
                vz_g: vec![0.0; ng],
            };
            for (jv, (t, g)) in trace.iter().zip(gams).enumerate() {
                let (r1, r2) = (t.rt1, t.rt2);
                let dsyz = ((r2.y - r1.y) * (r2.y - r1.y) + (r2.z - r1.z) * (r2.z - r1.z)).sqrt();
                let rcore = if comp(jc) == comp(jv) {
                    0.0
                } else {
                    (core.chord_fraction * mesh.strips[jv].chord).max(core.width_fraction * dsyz)
                };
                let rc2 = rcore * rcore;
                let rc4 = rc2 * rc2;
                // The real wake, with the core.
                let (dy1, dy2, dz1, dz2) = (yc - r1.y, yc - r2.y, zc - r1.z, zc - r2.z);
                let s1 = dy1 * dy1 + dz1 * dz1;
                let s2 = dy2 * dy2 + dz2 * dz2;
                let rsq1 = (s1 * s1 + rc4).sqrt();
                let rsq2 = (s2 * s2 + rc4).sqrt();
                let ay = dz1 / rsq1 - dz2 / rsq2;
                let az = -dy1 / rsq1 + dy2 / rsq2;
                v.add(g, hpi, ay, az, None, None);
                // An image pair: plain 2D vortices, no core.
                let image = |y1: f64, y2: f64, z1: f64, z2: f64| {
                    let (dy1, dy2, dz1, dz2) = (yc - y1, yc - y2, zc - z1, zc - z2);
                    let rsq1 = dy1 * dy1 + dz1 * dz1;
                    let rsq2 = dy2 * dy2 + dz2 * dz2;
                    (dz1 / rsq1 - dz2 / rsq2, -dy1 / rsq1 + dy2 / rsq2)
                };
                if planes.izsym != 0 {
                    let (ay, az) = image(r1.y, r2.y, zoff - r1.z, zoff - r2.z);
                    v.sub(g, hpi, ay, az, iz);
                }
                if planes.iysym != 0 {
                    let (ay, az) = image(yoff - r1.y, yoff - r2.y, r1.z, r2.z);
                    v.sub(g, hpi, ay, az, iy);
                    if planes.izsym != 0 {
                        let (ay, az) = image(yoff - r1.y, yoff - r2.y, zoff - r1.z, zoff - r2.z);
                        v.add(g, hpi, ay, az, Some(iy), Some(iz));
                    }
                }
            }
            v.dwwake = -(trace[jc].ny * v.vy + trace[jc].nz * v.vz);
            v
        })
        .collect()
}

impl TraceVelocity {
    /// `V = V + HPI*G*A` (no image), or, for the image in both planes,
    /// `V = V + HPI*G*A*IYSYM*IZSYM` with the sensitivities SUBTRACTED, as
    /// AVL writes them.
    fn add(
        &mut self,
        g: &StripCirculation,
        hpi: f64,
        ay: f64,
        az: f64,
        iy: Option<f64>,
        iz: Option<f64>,
    ) {
        match (iy, iz) {
            (Some(iy), Some(iz)) => {
                self.vy += hpi * g.gams * ay * iy * iz;
                self.vz += hpi * g.gams * az * iy * iz;
                let pairs = [
                    (&mut self.vy_u[..], &mut self.vz_u[..], &g.gams_u[..]),
                    (&mut self.vy_d[..], &mut self.vz_d[..], &g.gams_d[..]),
                    (&mut self.vy_g[..], &mut self.vz_g[..], &g.gams_g[..]),
                ];
                for (vy, vz, gs) in pairs {
                    for ((y, z), &s) in vy.iter_mut().zip(vz.iter_mut()).zip(gs) {
                        *y -= hpi * s * ay * iy * iz;
                        *z -= hpi * s * az * iy * iz;
                    }
                }
            }
            _ => {
                self.vy += hpi * g.gams * ay;
                self.vz += hpi * g.gams * az;
                let pairs = [
                    (&mut self.vy_u[..], &mut self.vz_u[..], &g.gams_u[..]),
                    (&mut self.vy_d[..], &mut self.vz_d[..], &g.gams_d[..]),
                    (&mut self.vy_g[..], &mut self.vz_g[..], &g.gams_g[..]),
                ];
                for (vy, vz, gs) in pairs {
                    for ((y, z), &s) in vy.iter_mut().zip(vz.iter_mut()).zip(gs) {
                        *y += hpi * s * ay;
                        *z += hpi * s * az;
                    }
                }
            }
        }
    }

    /// `V = V - HPI*G*A*ISYM`, sensitivities alike.
    fn sub(&mut self, g: &StripCirculation, hpi: f64, ay: f64, az: f64, sym: f64) {
        self.vy -= hpi * g.gams * ay * sym;
        self.vz -= hpi * g.gams * az * sym;
        let pairs = [
            (&mut self.vy_u[..], &mut self.vz_u[..], &g.gams_u[..]),
            (&mut self.vy_d[..], &mut self.vz_d[..], &g.gams_d[..]),
            (&mut self.vy_g[..], &mut self.vz_g[..], &g.gams_g[..]),
        ];
        for (vy, vz, gs) in pairs {
            for ((y, z), &s) in vy.iter_mut().zip(vz.iter_mut()).zip(gs) {
                *y -= hpi * s * ay * sym;
                *z -= hpi * s * az * sym;
            }
        }
    }
}
