//! Velocities at points off the configuration (AVL's off-body flow
//! survey, OPER's `OB`): `OBAIC`'s influence matrices at given points and
//! `OBVELSUM`'s sums at a solution, and `OUTOB`'s listing. The menu is
//! [`crate::obmenu`].

use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::fortran_fmt::{fortran_f, fortran_g, fortran_i};
use volar_math::Portable;

use crate::body::{BodyLine, UNIT_COMPONENTS, vsrd_par};
use crate::exec::AxisOptions;
use crate::gamsum::Flow;
use crate::influence::{CoreSize, FieldPoint, ImagePlanes, vvor_par};
use crate::lattice::horseshoes;
use crate::outtot::axis_type;
use crate::sfforc::References;
use crate::velsum::{at_state, sum_rows};

/// `NOBMAX`: the most points AVL's survey holds.
pub const MAX_POINTS: usize = 1000;

/// `VOB_GAM` and `WOBSRD_U`: the velocity each unit horseshoe, and the
/// bodies at each unit flow component, induce at the survey's points.
#[derive(Debug, Clone, PartialEq)]
pub struct OffBodyMatrices {
    /// `VOB_GAM(1:3, i, j)` at `i * n + j`, `n` the vortex count.
    pub horseshoes: Vec<Vec3>,
    /// `WOBSRD_U(1:3, i, iu)` at `i * 6 + iu`.
    pub bodies: Vec<Vec3>,
    /// The vortex count.
    pub n: usize,
}

/// The velocities at one point of the survey, over the freestream speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OffBodyVelocity {
    /// `VOB`: induced by the horseshoes.
    pub horseshoes: Vec3,
    /// `WOBSRD`: induced by the bodies.
    pub bodies: Vec3,
    /// `WOB`: the total, with the freestream. The rotation of the
    /// configuration is not in it, as in AVL: it is the velocity in axes
    /// that do not turn.
    pub total: Vec3,
}

/// The [`OffBodyMatrices`] of `mesh` at `points`. `beta` is sqrt(1 -
/// Mach^2), `lines` the bodies with their source and doublet strengths
/// ([`crate::body_lines`]) and `srcore` the source core factor.
///
/// AVL quirk kept: its `VVOR` uses the vortex cores meant for control
/// points whenever the number of points equals the number of vortices,
/// with point `i` taken as vortex `i`'s component.
// Ported from AVL 3.52 obsetup.f: OBAIC
#[must_use]
pub fn off_body_matrices(
    mesh: &Mesh,
    beta: f64,
    planes: &ImagePlanes,
    core: &CoreSize,
    srcore: f64,
    lines: &[BodyLine],
    points: &[Vec3],
) -> OffBodyMatrices {
    let vortices = horseshoes(mesh);
    let at: Vec<FieldPoint> = points
        .iter()
        .enumerate()
        .map(|(i, &r)| FieldPoint {
            r,
            component: vortices.get(i).map_or(0, |v| v.component),
        })
        .collect();
    OffBodyMatrices {
        horseshoes: vvor_par(beta, planes, core, &vortices, &at, false),
        bodies: vsrd_par(beta, planes, srcore, lines, points, UNIT_COMPONENTS),
        n: vortices.len(),
    }
}

/// The velocities at the points of `m` with the circulations `gam`
/// ([`crate::Prepared::circulations`]) in the flow `flow`.
///
/// # Panics
/// If `gam` does not hold one circulation per vortex of `m`.
// Ported from AVL 3.52 obsetup.f: OBVELSUM
#[must_use]
pub fn off_body_velocities(m: &OffBodyMatrices, gam: &[f64], flow: &Flow) -> Vec<OffBodyVelocity> {
    let points = m.bodies.len() / UNIT_COMPONENTS;
    let mut v = sum_rows(&m.horseshoes, m.n, gam);
    v.resize(points, Vec3::ZERO);
    v.into_iter()
        .zip(m.bodies.chunks(UNIT_COMPONENTS))
        .map(|(v, units)| {
            let b = at_state(units, flow);
            let f = flow.vinf;
            OffBodyVelocity {
                horseshoes: v,
                bodies: b,
                total: Vec3::new(v.x + b.x + f.x, v.y + b.y + f.y, v.z + b.z + f.z),
            }
        })
        .collect()
}

/// What the head of the survey's listing says of the flight state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurveyState {
    /// `SREF`, `CREF`, `BREF`.
    pub refs: References,
    /// `XYZREF`.
    pub xyz_ref: [f64; 3],
    /// `LNASA_SA`, which names the axes.
    pub axes: AxisOptions,
    /// `ALFA`, radians.
    pub alpha: f64,
    /// `BETA`, radians.
    pub beta: f64,
    /// `AMACH`.
    pub mach: f64,
}

/// `DTR` as AVL sets it.
const DTR: f64 = std::f64::consts::PI / 180.0;

/// One line of [`off_body_listing`]: `X Y Z Vx Vy Vz Vmag Mach Alfa Beta
/// Cp0` at the point `p` for the freestream Mach number `mach`.
// Ported from AVL 3.52 obsetup.f: OUTOB (the values written)
#[must_use]
pub fn survey_row(mach: f64, p: Vec3, v: &OffBodyVelocity) -> [f64; 11] {
    let w = v.total;
    let size = (w.x * w.x + w.y * w.y + w.z * w.z).sqrt();
    [
        p.x,
        p.y,
        p.z,
        w.x,
        w.y,
        w.z,
        size,
        mach * size,
        w.z.patan2(w.x) / DTR,
        w.y.patan2(w.x) / DTR,
        1.0 - size * size,
    ]
}

/// `n` points from `a` to `b`, both included. One point alone is `0/0` in
/// AVL, so not a number.
// Ported from AVL 3.52 obsetup.f: OBOPER (L)
#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn line_points(a: Vec3, b: Vec3, n: usize) -> Vec<Vec3> {
    (0..n)
        .map(|i| {
            let frac = i as f64 / (n as f64 - 1.0);
            let at = |a: f64, b: f64| (1.0 - frac) * a + frac * b;
            Vec3::new(at(a.x, b.x), at(a.y, b.y), at(a.z, b.z))
        })
        .collect()
}

/// `ni` points between corners 1 and 2 (and 4 and 3), for each of them `nj`
/// between corners 1 and 4 (and 2 and 3).
// Ported from AVL 3.52 obsetup.f: OBOPER (G)
#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn grid_points(p: &[Vec3; 4], ni: usize, nj: usize) -> Vec<Vec3> {
    let along = |i: usize, n: usize| -1.0 + 2.0 * i as f64 / (n as f64 - 1.0);
    let mut out = Vec::with_capacity(ni * nj);
    for i in 0..ni {
        let fi = along(i, ni);
        for j in 0..nj {
            let fj = along(j, nj);
            let at = |c: fn(&Vec3) -> f64| {
                ((1.0 - fi) * (1.0 - fj) * c(&p[0])
                    + (1.0 + fi) * (1.0 - fj) * c(&p[1])
                    + (1.0 + fi) * (1.0 + fj) * c(&p[2])
                    + (1.0 - fi) * (1.0 + fj) * c(&p[3]))
                    / 4.0
            };
            out.push(Vec3::new(at(|v| v.x), at(|v| v.y), at(|v| v.z)));
        }
    }
    out
}

/// OPER's `F` listing of an off-body survey: at each of `points` the total
/// velocity over the freestream speed, its size, the Mach number (the
/// freestream's times that size), the flow angles `atan2(Vz, Vx)` and
/// `atan2(Vy, Vx)` in degrees, and `Cp0 = 1 - V^2`.
// Ported from AVL 3.52 obsetup.f: OUTOB
#[must_use]
pub fn off_body_listing(
    state: &SurveyState,
    points: &[Vec3],
    velocities: &[OffBodyVelocity],
) -> String {
    const RULE: &str = " ---------------------------------------------------------------\n";
    let g = |v: f64| fortran_g(v, 12, 4);
    let f = |v: f64| fortran_f(v, 12, 4);
    let (r, x) = (state.refs, state.xyz_ref);
    let mut out = format!(
        "{RULE}\n**** AVL Off-Body Flow Survey ****\n     {}\n     Sref ={} Cref ={} Bref ={}\n     Xref ={} Yref ={} Zref ={}\n",
        axis_type(state.axes),
        g(r.sref),
        f(r.cref),
        f(r.bref),
        f(x[0]),
        f(x[1]),
        f(x[2])
    );
    out += &format!(
        "\n  Alpha ={}     Beta ={}     Minf ={}\n",
        fortran_f(state.alpha / DTR, 10, 4),
        fortran_f(state.beta / DTR, 10, 4),
        fortran_f(state.mach, 10, 4)
    );
    out += "\n   I            X            Y          Z           Vx           Vy           Vz         Vmag         Mach         Alfa         Beta          Cp0\n";
    for (i, (p, v)) in points.iter().zip(velocities).enumerate() {
        #[allow(clippy::cast_possible_wrap)]
        let mut line = fortran_i(i as i64 + 1, 4);
        for value in survey_row(state.mach, *p, v) {
            line.push(' ');
            line += &fortran_f(value, 12, 6);
        }
        out += &line;
        out.push('\n');
    }
    out += RULE;
    out
}

/// The survey OPER's `OB` keeps while AVL runs: its points, the matrices
/// while they are valid (`LOBAIC`) and the velocities last summed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Survey {
    /// `ROB(1:3, 1:NOB)`.
    pub points: Vec<Vec3>,
    /// `VOB_GAM` and `WOBSRD_U`, `None` when `LOBAIC` is false.
    pub matrices: Option<OffBodyMatrices>,
    /// `WOB` and its parts, as last summed.
    pub velocities: Vec<OffBodyVelocity>,
    /// `LOBVEL`: the velocities are the last solution's.
    pub summed: bool,
    /// `AMACH`: the Mach number of the last `EXEC`.
    pub mach: f64,
    /// `XYZREF`, as the last `EXEC` or `RE` menu left it.
    pub xyz_ref: [f64; 3],
}

impl Survey {
    /// `LOBAIC` and `LOBVEL` false: the points, the Mach number, the
    /// image planes or the core sizes changed.
    pub fn reset(&mut self) {
        self.matrices = None;
        self.summed = false;
    }

    /// What `EXEC` at `mach` and `xyz_ref` does to the survey: a new Mach
    /// number resets the matrices; `solved` (a converged trim, or one that
    /// ran out of steps) asks for new sums. A trim that stops with "Cannot
    /// trim" leaves the old velocities valid, as AVL does.
    // Ported from AVL 3.52 aoper.f: EXEC (LOBAIC, LOBVEL)
    pub fn executed(&mut self, mach: f64, xyz_ref: [f64; 3], solved: bool) {
        #[allow(clippy::float_cmp)]
        if mach != self.mach {
            self.reset();
        }
        self.mach = mach;
        self.xyz_ref = xyz_ref;
        if solved {
            self.summed = false;
        }
    }
}
