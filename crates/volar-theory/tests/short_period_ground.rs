//! T2097: the short-period mode of a wing-tail pair near the ground.
//!
//! The pair of T2094 (flat AR 8 wing of chord 0.25 m; flat AR 4 tail 4
//! wing chords behind and one above) with an all-moving tail and a mass
//! table (2.7 kg, CG on the wing's quarter chord), trimmed in level
//! flight at 20 m/s over AVL's ground plane at wing h/c 0.25 and 1 and in
//! free air. The short period among the modes of SYSMAT's 12-state system
//! against Etkin and Reid's two degrees of freedom (alpha and q, *Dynamics
//! of Flight*, 3rd ed., section 6.3) from AVL's own `CL_α`, `CL_q`,
//! `Cm_α`, `Cm_q` and `CD`, with the table's mass and inertia alone and
//! with AVL's apparent mass and inertia added.
//!
//! Findings:
//! - The ground makes the mode faster: 21.03 rad/s in free air, 22.85 at
//!   h/c 1 and 26.10 at 0.25 (×1.241, as the root of `Cm_α` and of the
//!   `CL_α Cm_q` product grow); its damping ratio stays near 0.76 (0.764,
//!   0.754, 0.776).
//! - The textbook formula with the table's mass is 8.6% high in frequency
//!   at every height (0.3% to 0.8% in damping ratio), past the row's 5%.
//!   The gap is the apparent mass SYSMAT adds: 0.151 kg on 2.7 (5.6%) and
//!   0.0393 kg m² on 0.334 (11.8%).
//! - With the apparent mass and inertia in the formula, frequency and
//!   damping ratio are within 0.03% at every height: the speed and pitch
//!   angle hardly take part in this mode. AVL's apparent mass has no
//!   ground term, so it is the same at every height.
//!
//! T2649: the same pair as a hydrofoil boat's, in water (1000 kg/m³, 540 kg,
//! 12 m/s), under a free surface at high Froude number (AVL's `iZsym` −1)
//! 0.25 and 1 wing chords above the tail, and without one:
//! - The surface slows the mode, as the ground speeds it up: 31.03 rad/s
//!   without it, 28.65 at depth 1 and 24.77 at 0.25 (×0.80).
//! - It is close to critically damped (ratios 1.004, 0.998 and 0.973), so
//!   without the surface it is two decays, not an oscillation.
//! - The water's apparent mass is 123 kg on 540 and its pitch inertia 32.1
//!   kg m² on 66.8. Left out, the formula is 35% high in frequency; with
//!   them it is within 0.02% at each depth.

use std::path::Path;

use volar_aero::{
    OperatingPoint, Solution, force_derivatives, moment_derivatives, references, solve,
    stability_rates, vinfab,
};
use volar_dyn::names::lateral_share;
use volar_dyn::sysmat::ip;
use volar_dyn::{SysInputs, eigenmodes, sysmat};
use volar_geom::Vec3;
use volar_geom::apparent::apparent_mass;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_io::mass::parse_mass;

const C_W: f64 = 0.25;
const C_T: f64 = 0.2;
const B_T: f64 = 0.8;
const X_T: f64 = 1.0;
const ZT: f64 = 1.0;
const NC: usize = 8;
/// Flight speed, m/s.
const VEE: f64 = 20.0;

/// The airplane's masses: a nose weight that puts the CG on the wing's
/// quarter chord, the wing and the tail.
const MASS: &str = "Lunit = 1.0 m
Munit = 1.0 kg
Tunit = 1.0 s
g = 9.81
rho = 1.225
# mass x y z Ixx Iyy Izz
1.0 -0.23875 0.0 0.0 0.0 0.002 0.002 ! nose
1.5 0.125 0.0 0.0 0.5 0.008 0.508 ! wing
0.2 1.1 0.0 0.25 0.01 0.0007 0.0107 ! tail
";

/// A hydrofoil boat on the same pair, in water: 200 times the masses.
const BOAT: &str = "Lunit = 1.0 m
Munit = 1.0 kg
Tunit = 1.0 s
g = 9.81
rho = 1000.0
# mass x y z Ixx Iyy Izz
200.0 -0.23875 0.0 0.0 0.0 0.4 0.4 ! nose
300.0 0.125 0.0 0.0 100.0 1.6 101.6 ! wing
40.0 1.1 0.0 0.25 2.0 0.14 2.14 ! tail
";

/// The pair with an all-moving tail (`elevator`), moments about `cg`;
/// `plane` is the `.avl` header's symmetry line.
fn pair(plane: &str, cg: [f64; 3]) -> (AvlFile, Mesh) {
    let z = ZT * C_W;
    let text = format!(
        "WT\n0.0\n{plane}\n{} {C_W} 2.0\n{} {} {}\n\
         SURFACE\nWing\n{NC} 0.0 24 -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 {C_W} 0.0\nSECTION\n0.0 1.0 0.0 {C_W} 0.0\n\
         SURFACE\nTail\n{NC} 0.0 12 -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n{X_T} 0.0 {z} {C_T} 0.0\nCONTROL\nelevator 1.0 0.0 0 1 0 1.0\n\
         SECTION\n{X_T} {} {z} {C_T} 0.0\nCONTROL\nelevator 1.0 0.0 0 1 0 1.0\n",
        2.0 * C_W,
        cg[0],
        cg[1],
        cg[2],
        B_T / 2.0,
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    (f, mesh)
}

/// The pair trimmed to `cl` with no pitching moment, by Newton steps in
/// `(alpha, elevator)`.
fn trimmed(f: &AvlFile, mesh: &Mesh, cl: f64) -> (OperatingPoint, Solution) {
    let mut op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let residual = |s: &Solution| [s.totals.loads.cl - cl, s.totals.loads.cm.y];
    for _ in 0..8 {
        let s = solve(f, mesh, &op, &[]).unwrap();
        let r = residual(&s);
        if r[0].abs() < 1e-12 && r[1].abs() < 1e-12 {
            return (op, s);
        }
        let (da, de) = (1e-4, 1e-2);
        let mut at = op.clone();
        at.alpha += da;
        let ra = residual(&solve(f, mesh, &at, &[]).unwrap());
        let mut at = op.clone();
        at.delcon[0] += de;
        let re = residual(&solve(f, mesh, &at, &[]).unwrap());
        let (a, c) = ((ra[0] - r[0]) / da, (ra[1] - r[1]) / da);
        let (b, d) = ((re[0] - r[0]) / de, (re[1] - r[1]) / de);
        let det = a * d - b * c;
        op.alpha -= (d * r[0] - b * r[1]) / det;
        op.delcon[0] -= (a * r[1] - c * r[0]) / det;
    }
    panic!("no trim");
}

/// Undamped frequency and damping ratio of two eigenvalues from the trace and
/// determinant of their 2 by 2 matrix; the ratio is over 1 for two decays.
fn pair_of(trace: f64, det: f64) -> [f64; 2] {
    assert!(trace < 0.0 && det > 0.0, "{trace} {det}");
    [det.sqrt(), -trace / (2.0 * det.sqrt())]
}

/// The short period of the pair at speed `vee` as [ωn, ζ] of the full mode,
/// of the two degrees of freedom and of those with the apparent mass; and
/// that mass and pitch inertia.
struct ShortPeriod {
    values: [f64; 6],
    apparent: [f64; 2],
}

fn short_period(plane: &str, masses: &str, vee: f64) -> ShortPeriod {
    let file = parse_mass(masses);
    assert!(file.warnings.is_empty(), "{:?}", file.warnings);
    let p = file.properties().unwrap();
    let (m, inertia) = (p.mass, p.tensor());
    let (rho, g) = (file.density.value, file.gravity.value);
    assert!((p.cg[0] - 0.25 * C_W).abs() < 1e-12, "{:?}", p.cg);
    let (f, mesh) = pair(plane, p.cg);
    let refs = references(&f.header);
    let qs = 0.5 * rho * vee * vee * refs.sref;
    let cl = m * g / qs;
    let (op, s) = trimmed(&f, &mesh, cl);
    let app = apparent_mass(&mesh, 1.0);

    // VOLAR's full mode: SYSMAT's 12-state system in level flight.
    let mut parval = [0.0; ip::TOT];
    parval[ip::ALFA] = op.alpha.to_degrees();
    parval[ip::THE] = op.alpha.to_degrees();
    parval[ip::VEE] = vee;
    parval[ip::RHO] = rho;
    parval[ip::GEE] = g;
    parval[ip::MASS] = m;
    for (k, (i, j)) in [(0, 0), (1, 1), (2, 2), (0, 1), (1, 2), (2, 0)]
        .into_iter()
        .enumerate()
    {
        parval[ip::IXX + k] = inertia[i][j];
    }
    parval[ip::XCG..ip::XCG + 3].copy_from_slice(&p.cg);
    let v3 = |x: Vec3| [x.x, x.y, x.z];
    let t = &s.totals;
    let inputs = SysInputs {
        parval,
        unitl: 1.0,
        sref: refs.sref,
        cref: refs.cref,
        bref: refs.bref,
        amass: app.mass,
        ainer: app.inertia,
        vinf: v3(s.flow.vinf),
        wrot: v3(s.flow.wrot),
        cftot: v3(t.loads.cf),
        cmtot: v3(t.loads.cm),
        cftot_u: std::array::from_fn(|u| v3(t.derivs.u[u].cf)),
        cmtot_u: std::array::from_fn(|u| v3(t.derivs.u[u].cm)),
        cftot_d: t.derivs.d.iter().map(|d| v3(d.cf)).collect(),
        cmtot_d: t.derivs.d.iter().map(|d| v3(d.cm)).collect(),
    };
    let sys = sysmat(&inputs).unwrap();
    let modes = eigenmodes(&sys.a, vee, refs.bref, 1.0).unwrap();
    // The two fastest of the longitudinal modes: a complex pair, or two
    // decays when the damping is past critical. Either way their sum and
    // product give the frequency and the damping ratio.
    let mut fast: Vec<_> = modes
        .iter()
        .filter(|mode| lateral_share(mode, vee) < 0.5)
        .map(|mode| mode.value)
        .collect();
    fast.sort_by(|x, y| y.re.hypot(y.im).total_cmp(&x.re.hypot(x.im)));
    let (x, y) = (fast[0], fast[1]);
    assert!(x.im == -y.im, "{x:?} {y:?}");
    let full = pair_of(x.re + y.re, x.re * y.re - x.im * y.im);

    // Etkin and Reid's two degrees of freedom, alpha and q.
    let rates = stability_rates(Vec3::ZERO, op.alpha, -1.0);
    let v = vinfab(op.alpha, 0.0);
    let fd = force_derivatives(t, &v, &rates, refs);
    let md = moment_derivatives(t, &v, &rates, op.alpha, -1.0, refs);
    let half = refs.cref / (2.0 * vee);
    let two_dof = |mz: f64, iy: f64| {
        let za = -qs * (fd.cl.alpha + t.loads.cd) / (mz * vee);
        let zq = (m * vee - qs * fd.cl.q * half) / (mz * vee);
        let ma = qs * refs.cref * md.cm.alpha / iy;
        let mq = qs * refs.cref * md.cm.q * half / iy;
        pair_of(za + mq, za * mq - zq * ma)
    };
    let plain = two_dof(m, inertia[1][1]);
    let with_app = two_dof(
        m + rho * app.mass[2][2],
        inertia[1][1] + rho * app.inertia[1][1],
    );
    println!(
        "{plane}: alpha {:.4} deg, elevator {:.4} deg; CL_a {:.4} CL_q {:.4} Cm_a {:.4} Cm_q {:.4}; short period wn, zeta {:.4} {:.4}; two DOF {:.4} {:.4}, with apparent mass {:.4} {:.4}",
        op.alpha.to_degrees(),
        op.delcon[0],
        fd.cl.alpha,
        fd.cl.q,
        md.cm.alpha,
        md.cm.q,
        full[0],
        full[1],
        plain[0],
        plain[1],
        with_app[0],
        with_app[1],
    );
    ShortPeriod {
        values: [full, plain, with_app].concat().try_into().unwrap(),
        apparent: [rho * app.mass[2][2], rho * app.inertia[1][1]],
    }
}

#[test]
fn short_period_near_the_ground() {
    // (h/c, [ωn rad/s, ζ] of the full mode, of the two degrees of freedom,
    // and of those with the apparent mass)
    let cases = [
        (
            Some(0.25),
            [26.10214, 0.77566, 28.34997, 0.77815, 26.09791, 0.77577],
        ),
        (
            Some(1.0),
            [22.85436, 0.75356, 24.82161, 0.75891, 22.84983, 0.75365],
        ),
        (
            None,
            [21.03060, 0.76426, 22.84020, 0.77047, 21.02582, 0.76432],
        ),
    ];
    for (hc, want) in cases {
        let plane = match hc {
            Some(h) => format!("0 1 {}", -h * C_W),
            None => "0 0 0.0".to_string(),
        };
        let ShortPeriod {
            values: got,
            apparent,
        } = short_period(&plane, MASS, VEE);
        let [full, plain, with_app] = [0, 2, 4].map(|i| [got[i], got[i + 1]]);
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < 1e-4, "{hc:?}: {got:?}");
        }
        // The apparent mass is the free-air one at every height.
        assert!((apparent[0] - 0.15105).abs() < 1e-5);
        assert!((apparent[1] - 0.03927).abs() < 1e-5);
        for i in 0..2 {
            // The row's 5% holds once the apparent mass is in.
            assert!((with_app[i] / full[i] - 1.0).abs() < 3e-4, "{hc:?}");
        }
        // Without it the measured gap: frequency 8.6% high.
        assert!((plain[0] / full[0] - 1.086).abs() < 1e-3, "{hc:?}");
        assert!((plain[1] / full[1] - 1.0).abs() < 0.01, "{hc:?}");
    }
}

/// T2649: the pair as a hydrofoil boat's under a free surface.
#[test]
fn short_period_under_a_free_surface() {
    // The plane is above the raised tail: the depth in wing chords counts
    // from the tail. The values are in the order of `short_period_near_the_ground`.
    let cases = [
        (
            Some(0.25),
            [24.77390, 0.97300, 33.40203, 0.98853, 24.77614, 0.97312],
        ),
        (
            Some(1.0),
            [28.65377, 0.99829, 38.63501, 1.02166, 28.65773, 0.99834],
        ),
        (
            None,
            [31.02885, 1.00382, 41.83628, 1.02752, 31.03229, 1.00387],
        ),
    ];
    for (depth, want) in cases {
        let plane = match depth {
            Some(d) => format!("0 -1 {}", (ZT + d) * C_W),
            None => "0 0 0.0".to_string(),
        };
        let ShortPeriod {
            values: got,
            apparent,
        } = short_period(&plane, BOAT, 12.0);
        let [full, plain, with_app] = [0, 2, 4].map(|i| [got[i], got[i + 1]]);
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < 1e-4, "{depth:?}: {got:?}");
        }
        // Water's apparent mass, the same at every depth.
        assert!((apparent[0] - 123.30751).abs() < 1e-4, "{apparent:?}");
        assert!((apparent[1] - 32.05618).abs() < 1e-4, "{apparent:?}");
        for i in 0..2 {
            // The row's 1% holds with the apparent mass.
            assert!((with_app[i] / full[i] - 1.0).abs() < 3e-4, "{depth:?}");
        }
        // Without it a third too fast.
        assert!((plain[0] / full[0] - 1.348).abs() < 1e-3, "{depth:?}");
        assert!((plain[1] / full[1] - 1.02).abs() < 5e-3, "{depth:?}");
    }
}
