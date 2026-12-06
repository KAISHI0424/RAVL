//! AVL's Trefftz-plane far-field forces (`TPFORC` in atpforc.f), in parts:
//! the Prandtl-Glauert matrix (`PGMAT`) and the wake trace of each strip
//! (T327).

use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;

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
