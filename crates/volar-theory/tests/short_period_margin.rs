//! T468: the short period of the wing-tail pair of T416 against its static
//! margin.
//!
//! T416's wing (AR 6, span 2 m, chord c = 1/3 m) and tail (chord 0.45 c, AR
//! 5.3) at tail arm 4 c, 0.6 c above the wing, with an all-moving tail and a
//! mass table whose nose weight sets the CG, trimmed in level flight at
//! 20 m/s in free air. The short period among the modes of SYSMAT's 12-state
//! system against Etkin and Reid's two degrees of freedom (alpha and q,
//! *Dynamics of Flight*, 3rd ed., section 6.3) from the lattice's own
//! `CL_α`, `CL_q`, `Cm_α`, `Cm_q` and `CD`.
//!
//! Findings, at static margins of 31.2%, 21.1% and 11.0% of the chord:
//! - The mode slows down and damps more as the margin shrinks: 6.80, 6.20
//!   and 5.45 rad/s, damping ratio 0.669, 0.728 and 0.821.
//! - The approximation is 2.1% high in frequency and 0.03% to 0.3% in
//!   damping ratio (the row's 5% holds).
//! - The frequency is high because SYSMAT also carries AVL's apparent mass
//!   (0.231 kg on 7.2) and inertia (0.043 kg m² on about 2.6). With them
//!   in the formula it is 0.3% to 0.4% low, more at the smaller margins,
//!   where the mode is slow enough for the speed and the pitch angle to
//!   take a small part.

use std::path::Path;

use volar_aero::{
    OperatingPoint, Solution, force_derivatives, moment_derivatives, references, solve,
    stability_rates, vinfab,
};
use volar_dyn::names::short_period;
use volar_dyn::sysmat::ip;
use volar_dyn::{SysInputs, eigenmodes, sysmat};
use volar_geom::Vec3;
use volar_geom::apparent::apparent_mass;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_io::mass::parse_mass;

/// Wing chord (T416: AR 6, span 2).
const C: f64 = 2.0 / 6.0;
const TAIL_CHORD: f64 = 0.15;
const TAIL_SEMISPAN: f64 = 0.4;
/// Tail arm between the quarter chords and tail height, wing chords.
const ARM: f64 = 4.0;
const HEIGHT: f64 = 0.6;
/// Flight speed, m/s.
const VEE: f64 = 20.0;

/// The airplane's masses: a nose weight at `x_nose`, the wing and the tail.
fn mass_table(x_nose: f64) -> String {
    format!(
        "Lunit = 1.0 m
Munit = 1.0 kg
Tunit = 1.0 s
g = 9.81
rho = 1.225
# mass x y z Ixx Iyy Izz
3.0 {x_nose} 0.0 0.0 0.0 0.01 0.01 ! nose
1.0 0.45 0.0 0.0 0.02 2.0 2.0 ! fuselage
3.0 0.15 0.0 0.0 1.0 0.03 1.03 ! wing
0.2 1.4 0.0 0.2 0.01 0.0004 0.0104 ! tail
"
    )
}

/// The pair of T416 with an all-moving tail (`elevator`), moments about `cg`.
fn pair(cg: [f64; 3]) -> (AvlFile, Mesh) {
    let xt = C / 4.0 + ARM * C - TAIL_CHORD / 4.0;
    let z = HEIGHT * C;
    let text = format!(
        "WT\n0.0\n0 0 0.0\n{} {C} 2.0\n{} {} {}\n\
         SURFACE\nWing\n8 1.0 32 1.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 {C} 0.0\nSECTION\n0.0 1.0 0.0 {C} 0.0\n\
         SURFACE\nTail\n6 1.0 12 1.0\nYDUPLICATE\n0.0\n\
         SECTION\n{xt} 0.0 {z} {TAIL_CHORD} 0.0\nCONTROL\nelevator 1.0 0.0 0 1 0 1.0\n\
         SECTION\n{xt} {TAIL_SEMISPAN} {z} {TAIL_CHORD} 0.0\nCONTROL\nelevator 1.0 0.0 0 1 0 1.0\n",
        2.0 * C,
        cg[0],
        cg[1],
        cg[2],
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

/// Frequency `|λ|` and damping ratio of a complex pair from the trace and
/// determinant of its 2 by 2 matrix.
fn pair_of(trace: f64, det: f64) -> [f64; 2] {
    assert!(trace * trace < 4.0 * det, "no oscillation");
    [det.sqrt(), -trace / (2.0 * det.sqrt())]
}

#[test]
fn short_period_against_the_static_margin() {
    // (nose weight x, [static margin, ωn rad/s and ζ of the full mode, of the
    // two degrees of freedom, and of those with the apparent mass])
    let cases = [
        (
            -0.12,
            [0.3118, 6.79665, 0.66858, 6.94039, 0.66877, 6.77713, 0.66805],
        ),
        (
            -0.04,
            [0.2111, 6.19899, 0.72788, 6.32707, 0.72883, 6.17630, 0.72804],
        ),
        (
            0.04,
            [0.1105, 5.45106, 0.82066, 5.56244, 0.82317, 5.42847, 0.82226],
        ),
    ];
    println!("margin   mode wn, zeta     two DOF wn, zeta   with apparent mass");
    let mut last: Option<[f64; 2]> = None;
    for (x_nose, want) in cases {
        let file = parse_mass(&mass_table(x_nose));
        assert!(file.warnings.is_empty(), "{:?}", file.warnings);
        let p = file.properties().unwrap();
        let (m, inertia) = (p.mass, p.tensor());
        let (rho, g) = (file.density.value, file.gravity.value);
        let (f, mesh) = pair(p.cg);
        let refs = references(&f.header);
        let qs = 0.5 * rho * VEE * VEE * refs.sref;
        let cl = m * g / qs;
        let (op, s) = trimmed(&f, &mesh, cl);
        let app = apparent_mass(&mesh, 1.0);

        // VOLAR's full mode: SYSMAT's 12-state system in level flight.
        let mut parval = [0.0; ip::TOT];
        parval[ip::ALFA] = op.alpha.to_degrees();
        parval[ip::THE] = op.alpha.to_degrees();
        parval[ip::VEE] = VEE;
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
        let modes = eigenmodes(&sys.a, VEE, refs.bref, 1.0).unwrap();
        let k = short_period(&modes, VEE).expect("a short period");
        let l = modes[k].value;
        let wn = l.re.hypot(l.im);
        let full = [wn, -l.re / wn];

        // Etkin and Reid's two degrees of freedom, alpha and q.
        let rates = stability_rates(Vec3::ZERO, op.alpha, -1.0);
        let v = vinfab(op.alpha, 0.0);
        let fd = force_derivatives(t, &v, &rates, refs);
        let md = moment_derivatives(t, &v, &rates, op.alpha, -1.0, refs);
        let half = refs.cref / (2.0 * VEE);
        let two_dof = |mz: f64, iy: f64| {
            let za = -qs * (fd.cl.alpha + t.loads.cd) / (mz * VEE);
            let zq = (m * VEE - qs * fd.cl.q * half) / (mz * VEE);
            let ma = qs * refs.cref * md.cm.alpha / iy;
            let mq = qs * refs.cref * md.cm.q * half / iy;
            pair_of(za + mq, za * mq - zq * ma)
        };
        let plain = two_dof(m, inertia[1][1]);
        let with_app = two_dof(
            m + rho * app.mass[2][2],
            inertia[1][1] + rho * app.inertia[1][1],
        );
        let margin = -md.cm.alpha / fd.cl.alpha;
        println!(
            "{margin:.4}   {:.4} {:.4}     {:.4} {:.4}      {:.4} {:.4}",
            full[0], full[1], plain[0], plain[1], with_app[0], with_app[1]
        );
        let got = [
            vec![margin],
            full.to_vec(),
            plain.to_vec(),
            with_app.to_vec(),
        ]
        .concat();
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < 1e-4, "{x_nose}: {got:?}");
        }
        for i in 0..2 {
            // The row's 5%, and what is left with the apparent mass.
            assert!((plain[i] / full[i] - 1.0).abs() < 0.05, "{x_nose}: {got:?}");
            assert!(
                (with_app[i] / full[i] - 1.0).abs() < 5e-3,
                "{x_nose}: {got:?}"
            );
        }
        // A smaller margin gives a slower mode with more damping.
        if let Some([wn, zeta]) = last {
            assert!(full[0] < wn && full[1] > zeta, "{x_nose}: {got:?}");
        }
        last = Some(full);
        // The apparent mass and inertia of the findings.
        assert!((rho * app.mass[2][2] - 0.23112).abs() < 1e-5);
        assert!((rho * app.inertia[1][1] - 0.04294).abs() < 1e-5);
        assert!((m - 7.2).abs() < 1e-12);
    }
}
