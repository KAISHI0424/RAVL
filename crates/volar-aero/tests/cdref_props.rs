//! T833: the totals are affine in the baseline drag `CDREF` (the run
//! case's `CDo`). At any state, a solve with `CDREF = c` equals the solve
//! with `CDREF = 0` plus AERO's terms alone:
//!
//! - `CF += c V |V|`, `CD += c |V|^2`, `CY += c V_y |V|`,
//!   `CDVTOT += c |V|^2`; the moments and `CL` stay;
//! - for the u, v, w columns: `CF_U(l, iu) += c (delta(l, iu) |V| +
//!   V_l V_iu / |V|)` and `CD_U(iu) += 2 c V_iu`; every other sensitivity
//!   stays.
//!
//! On vanilla and bd (a body) at random states and random `c`, to 1e-12 of
//! the totals' largest value. A dropped term (`CYTOT`'s, say) is off by
//! `c V_y |V|`, far above that.

use proptest::prelude::*;
use volar_aero::{OperatingPoint, Prepared, Solution};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::runs_dir;

type AvlFile = volar_io::avl::AvlFile;

const TOL: f64 = 1e-12;

/// A sample with its setup at the file's Mach number and reference point.
struct Sample {
    file: AvlFile,
    mesh: Mesh,
    prepared: Prepared,
}

fn sample(case: &str) -> Sample {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap();
    let r = file.header.xyz_ref;
    let prepared = Prepared::new(&file, &mesh, file.header.mach, r, r).unwrap();
    Sample {
        file,
        mesh,
        prepared,
    }
}

fn samples() -> &'static [Sample; 2] {
    static CACHE: std::sync::OnceLock<[Sample; 2]> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| [sample("vanilla"), sample("bd")])
}

fn solve_at(s: &Sample, alpha: f64, beta: f64, w: [f64; 3], cdref: f64) -> Solution {
    let p = OperatingPoint {
        alpha,
        beta,
        wrot: Vec3::new(w[0], w[1], w[2]),
        delcon: vec![0.0; s.mesh.n_controls],
        mach: s.file.header.mach,
        xyz_ref: s.file.header.xyz_ref,
        cdref,
    };
    s.prepared
        .solve(&s.file, &s.mesh, &p, &vec![0.0; s.mesh.n_designs])
        .unwrap()
}

/// CFX, CFY, CFZ, CMX, CMY, CMZ, CL, CD, CY of the totals, then the same
/// for each of the six unit sensitivities, then CDVTOT.
fn values(s: &Solution) -> Vec<f64> {
    let l = &s.totals.loads;
    let mut out = vec![
        l.cf.x, l.cf.y, l.cf.z, l.cm.x, l.cm.y, l.cm.z, l.cl, l.cd, l.cy,
    ];
    for u in &s.totals.derivs.u {
        out.extend([
            u.cf.x, u.cf.y, u.cf.z, u.cm.x, u.cm.y, u.cm.z, u.cl, u.cd, u.cy,
        ]);
    }
    out.push(s.totals.cdv);
    out
}

/// AERO's `CDREF` terms in [`values`]' order, for freestream `v`.
fn cdref_terms(v: Vec3, c: f64) -> Vec<f64> {
    let v = [v.x, v.y, v.z];
    let vsq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    let vmag = vsq.sqrt();
    let mut out = vec![
        c * v[0] * vmag,
        c * v[1] * vmag,
        c * v[2] * vmag,
        0.0,
        0.0,
        0.0,
        0.0,
        c * vsq,
        c * v[1] * vmag,
    ];
    for iu in 0..6 {
        for k in 0..9 {
            out.push(match (k, iu) {
                (0..=2, 0..=2) => {
                    let diag = if k == iu { c * vmag } else { 0.0 };
                    diag + c * v[k] * v[iu] / vmag
                }
                (7, 0..=2) => c * 2.0 * v[iu],
                _ => 0.0,
            });
        }
    }
    out.push(c * vsq);
    out
}

/// The largest miss of `with - without - terms`, as a part of the
/// largest value of `with`.
fn miss(with: &[f64], without: &[f64], terms: &[f64]) -> f64 {
    let peak = with.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    with.iter()
        .zip(without)
        .zip(terms)
        .fold(0.0f64, |m, ((a, b), t)| m.max((a - b - t).abs()))
        / peak
}

fn state() -> impl Strategy<Value = (f64, f64, [f64; 3], f64)> {
    (
        -10.0f64..15.0,
        -10.0f64..10.0,
        prop::array::uniform3(-0.1f64..0.1),
        -0.05f64..0.1,
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn the_totals_are_affine_in_cdref((a, b, w, c) in state()) {
        let dtr = std::f64::consts::PI / 180.0;
        for s in samples() {
            let without = solve_at(s, a * dtr, b * dtr, w, 0.0);
            let with = solve_at(s, a * dtr, b * dtr, w, c);
            let terms = cdref_terms(with.flow.vinf, c);
            let m = miss(&values(&with), &values(&without), &terms);
            prop_assert!(m <= TOL, "miss {:e} at c = {}", m, c);
        }
    }
}

#[test]
fn a_dropped_term_shows() {
    // Leaving out CYTOT's term misses by about c V_y |V| over the peak.
    let s = &samples()[0];
    let dtr = std::f64::consts::PI / 180.0;
    let (alpha, beta, c) = (4.0 * dtr, 6.0 * dtr, 0.05);
    let without = solve_at(s, alpha, beta, [0.0; 3], 0.0);
    let with = solve_at(s, alpha, beta, [0.0; 3], c);
    let mut terms = cdref_terms(with.flow.vinf, c);
    assert!(miss(&values(&with), &values(&without), &terms) <= TOL);
    terms[8] = 0.0;
    assert!(miss(&values(&with), &values(&without), &terms) > 1e-4);
}
