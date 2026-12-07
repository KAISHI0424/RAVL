//! T372: the neutral point by its definition, on the first run case of
//! the six solver samples (at the state AVL printed).
//!
//! The task was written as "with Xref at AVL's neutral point, Cm_alpha is
//! zero". That only holds at zero angle of attack. Moving the reference
//! point by dx changes the pitching moment by dx times the z force, so
//! the slope vanishes where `Cm_alpha + dx/Cref * CFz_alpha = 0`, with
//! the slope of the *body-axis* z force. AVL's `XNP` divides by the lift
//! slope `CL_alpha` instead, which differs from `CFz_alpha` by the lift's
//! rotation with alpha. And one part of the force has no moment in AVL:
//! the baseline drag `CDREF` (the run case's `CDo`) is added to the force
//! only, as if it acted at the reference point, so its share of the z
//! force does not enter the transfer. So the checks here are:
//!
//! 1. the transfer identity itself, to rounding, with the z force of the
//!    lattice and the bodies; with the whole z force it is off by exactly
//!    the baseline drag's share;
//! 2. the slope is zero at the point the identity gives (the task's
//!    1e-10 of `CL_alpha`), and a point 1e-6 chord away fails;
//! 3. what AVL's `XNP` is instead: about it the slope is
//!    `Cm_alpha (1 - CFz_alpha/CL_alpha)`, zero only for the flat wing at
//!    zero angle of attack (testdes);
//! 4. AVL's `XNP` therefore moves when it is evaluated about another
//!    reference point, by a known amount.

use ravl_aero::{
    AxisOptions, OperatingPoint, UNITS, force_derivatives, moment_derivatives, references, solve,
    stability_rates, stability_summary, vinfab,
};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::case::{Case, RunFile, load};
use ravl_io::run::tables::Parameter;
use ravl_testdata::{MrfFile, SOLVER_CASES, reference_case, runs_dir};

/// The samples whose run case 1 has a baseline drag (`CDo`).
const BASELINE_DRAG: [&str; 3] = ["plane", "bd", "supra"];

const DTR: f64 = std::f64::consts::PI / 180.0;

fn load_case(name: &str) -> (Case, Mesh) {
    let dir = runs_dir();
    let path = dir.join(format!("{name}.avl"));
    let case = load(&path).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let latin1 = ravl_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(&case.avl, &dir, latin1).unwrap_or_else(|e| panic!("{name}: {e}"));
    (case, mesh)
}

/// The state of run case 1 as AVL printed it.
fn printed_point(case: &Case, st: &MrfFile, what: &str) -> OperatingPoint {
    let s = |k: &str| st.scalar(k).unwrap_or_else(|| panic!("{what}: no {k}"));
    let refs = references(&case.avl.header);
    let dir = AxisOptions::default().dir();
    OperatingPoint {
        alpha: s("Alpha") * DTR,
        beta: s("Beta") * DTR,
        wrot: Vec3::new(
            dir * s("pb/2V") * 2.0 / refs.bref,
            s("qc/2V") * 2.0 / refs.cref,
            dir * s("rb/2V") * 2.0 / refs.bref,
        ),
        delcon: st.controls.iter().map(|c| c.1).collect(),
        mach: s("Mach"),
        xyz_ref: [s("Xref"), s("Yref"), s("Zref")],
        cdref: match &case.run {
            RunFile::Read { tables, .. } => tables.parval[0][Parameter::Cd0 as usize],
            _ => case.avl.header.cdp_used(),
        },
    }
}

/// The slopes at one reference point.
#[derive(Debug, Clone, Copy)]
struct Slopes {
    /// `Cm_alpha` about the reference point.
    cm_al: f64,
    /// `CL_alpha`.
    cl_al: f64,
    /// The alpha slope of the body-axis z force `CFTOT(3)` without the
    /// baseline drag: the part that has a moment.
    cfz_al: f64,
    /// The baseline drag's share of that slope, `CDREF * d(V_z |V|)`.
    cfz_al_cdref: f64,
    /// AVL's `XNP`.
    xnp: f64,
}

struct Sample {
    name: &'static str,
    case: Case,
    mesh: Mesh,
    point: OperatingPoint,
    cref: f64,
}

impl Sample {
    fn new(name: &'static str) -> Self {
        let (case, mesh) = load_case(name);
        let st = &reference_case(name).unwrap().stability[0];
        let point = printed_point(&case, st, name);
        let cref = references(&case.avl.header).cref;
        Sample {
            name,
            case,
            mesh,
            point,
            cref,
        }
    }

    /// The slopes with the reference point's x at `xref`.
    fn at(&self, xref: f64) -> Slopes {
        let mut p = self.point.clone();
        p.xyz_ref[0] = xref;
        let refs = references(&self.case.avl.header);
        let dir = AxisOptions::default().dir();
        let sol = solve(
            &self.case.avl,
            &self.mesh,
            &p,
            &vec![0.0; self.mesh.n_designs],
        )
        .unwrap_or_else(|e| panic!("{}: {e}", self.name));
        let fs = vinfab(p.alpha, p.beta);
        let rates = stability_rates(p.wrot, p.alpha, dir);
        let t = &sol.totals;
        // The chain rule over the six unit sensitivities.
        let (va, wa) = (fs.v_alpha, rates.wrot_a);
        let (va, wa) = ([va.x, va.y, va.z], [wa.x, wa.y, wa.z]);
        let cfz_u: [f64; UNITS] = std::array::from_fn(|k| t.derivs.u[k].cf.z);
        let cfz_al_all: f64 = (0..3)
            .map(|k| cfz_u[k] * va[k] + cfz_u[3 + k] * wa[k])
            .sum();
        // AERO adds CDREF*V*|V| to the force and nothing to the moment.
        let v = [fs.v.x, fs.v.y, fs.v.z];
        let vmag = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        let v_va: f64 = v.iter().zip(va).map(|(a, b)| a * b).sum();
        let cfz_al_cdref = p.cdref * (vmag * va[2] + v[2] * v_va / vmag);
        let cfz_al = cfz_al_all - cfz_al_cdref;
        Slopes {
            cm_al: moment_derivatives(t, &fs, &rates, p.alpha, dir, refs)
                .cm
                .alpha,
            cl_al: force_derivatives(t, &fs, &rates, refs).cl.alpha,
            cfz_al,
            cfz_al_cdref,
            xnp: stability_summary(t, &fs, &rates, p.alpha, xref, refs)
                .neutral_point
                .expect("a lift slope"),
        }
    }

    fn xref(&self) -> f64 {
        self.point.xyz_ref[0]
    }
}

/// Every first run case is without rotation, so moving the reference
/// point does not change the flow (with rates it would: they turn the
/// aircraft about that point).
#[test]
fn the_cases_have_no_rotation() {
    for name in SOLVER_CASES {
        let s = Sample::new(name);
        let w = s.point.wrot;
        assert!(
            w.x.abs().max(w.y.abs()).max(w.z.abs()) < 1e-12,
            "{name}: {w:?}"
        );
    }
}

/// Check 1: `Cm_alpha(x + dx) = Cm_alpha(x) + dx/Cref * CFz_alpha`, and the two
/// force slopes do not depend on the reference point. The z force is the
/// one of the lattice and the bodies: with the baseline drag's share the
/// identity is missed by just that share.
#[test]
fn moving_the_reference_point_moves_the_slope_by_the_z_force_slope() {
    let mut worst = 0.0f64;
    let mut with_baseline_drag = Vec::new();
    for name in SOLVER_CASES {
        let s = Sample::new(name);
        let here = s.at(s.xref());
        let scale = here.cm_al.abs().max(here.cfz_al.abs());
        for chords in [-0.3, 0.1, 1.7] {
            let dx = chords * s.cref;
            let there = s.at(s.xref() + dx);
            let predicted = here.cm_al + dx / s.cref * here.cfz_al;
            let err = (there.cm_al - predicted).abs() / scale;
            assert!(err < 1e-12, "{name} {chords}: {err:e}");
            // The other sign would be off by twice the transfer.
            let wrong = here.cm_al - dx / s.cref * here.cfz_al;
            assert!((there.cm_al - wrong).abs() / scale > 0.1 * chords.abs());
            for (a, b) in [(there.cl_al, here.cl_al), (there.cfz_al, here.cfz_al)] {
                assert!((a - b).abs() < 1e-12 * b.abs(), "{name} {chords}");
            }
            worst = worst.max(err);
            // The baseline drag has no moment.
            let whole = predicted + dx / s.cref * here.cfz_al_cdref;
            let miss = (there.cm_al - whole).abs() / scale;
            if s.point.cdref == 0.0 {
                assert_eq!(here.cfz_al_cdref, 0.0, "{name}");
            } else {
                assert!(miss > 1e-5 * chords.abs(), "{name} {chords}: {miss:e}");
            }
        }
        if s.point.cdref != 0.0 {
            with_baseline_drag.push(name);
        }
    }
    assert_eq!(with_baseline_drag, BASELINE_DRAG);
    eprintln!("transfer identity: worst {worst:e}");
}

/// Check 2: The point where the slope vanishes, and the task's bound there.
#[test]
fn the_slope_is_zero_at_the_point_the_identity_gives() {
    for name in SOLVER_CASES {
        let s = Sample::new(name);
        let here = s.at(s.xref());
        let x0 = s.xref() - s.cref * here.cm_al / here.cfz_al;
        let at = s.at(x0);
        let limit = 1e-10 * at.cl_al.abs();
        assert!(at.cm_al.abs() < limit, "{name}: {:e}", at.cm_al);
        // A point 1e-6 chord away is caught, on either side.
        for side in [-1.0, 1.0] {
            let off = s.at(x0 + side * 1e-6 * s.cref);
            assert!(off.cm_al.abs() > 1000.0 * limit, "{name}: {:e}", off.cm_al);
            assert_eq!(off.cm_al.signum(), side * here.cfz_al.signum(), "{name}");
        }
    }
}

/// Check 3: AVL's `XNP` divides by the lift slope: about it the pitching-moment
/// slope is `Cm_alpha * (1 - CFz_alpha/CL_alpha)`. Only the flat wing at
/// zero angle of attack (testdes) has the two slopes equal.
#[test]
fn avls_neutral_point_uses_the_lift_slope() {
    let mut residuals = Vec::new();
    for name in SOLVER_CASES {
        let s = Sample::new(name);
        let here = s.at(s.xref());
        let formula = s.xref() - s.cref * here.cm_al / here.cl_al;
        assert!(
            (here.xnp - formula).abs() <= 4.0 * f64::EPSILON * formula.abs().max(s.cref),
            "{name}"
        );
        let at = s.at(here.xnp);
        let predicted = here.cm_al * (1.0 - here.cfz_al / here.cl_al);
        assert!(
            (at.cm_al - predicted).abs() < 1e-12 * here.cm_al.abs(),
            "{name}: {:e} vs {predicted:e}",
            at.cm_al
        );
        let ratio = (at.cm_al / at.cl_al).abs();
        if name == "testdes" {
            assert_eq!(s.point.alpha, 0.0);
            assert!(ratio < 1e-14, "{name}: {ratio:e}");
            assert!((here.cfz_al - here.cl_al).abs() < 1e-14 * here.cl_al.abs());
        } else {
            // Far above the 1e-10 the task had in mind.
            assert!(ratio > 5e-5, "{name}: {ratio:e}");
        }
        residuals.push(format!("{name} {ratio:.1e}"));
    }
    eprintln!(
        "|Cm_alpha/CL_alpha| about AVL's XNP: {}",
        residuals.join(", ")
    );
}

/// Check 4: So AVL's neutral point depends on the reference point it is
/// computed about: about itself it moves by `-Cref * Cm_alpha/CL_alpha`
/// with the slope left there.
#[test]
fn avls_neutral_point_moves_with_the_reference_point() {
    for name in SOLVER_CASES {
        let s = Sample::new(name);
        let first = s.at(s.xref()).xnp;
        let at = s.at(first);
        let moved = at.xnp - first;
        assert!(
            (moved + s.cref * at.cm_al / at.cl_al).abs()
                <= 4.0 * f64::EPSILON * first.abs().max(1.0),
            "{name}"
        );
        if name == "testdes" {
            assert!(moved.abs() < 1e-14 * s.cref, "{name}: {moved:e}");
        } else {
            assert!(moved.abs() > 5e-5 * s.cref, "{name}: {moved:e}");
        }
    }
}
