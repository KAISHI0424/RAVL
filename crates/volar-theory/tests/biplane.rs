//! T435: biplane interference. Two equal elliptic wings (AR 6, span 2)
//! at vertical gap `g`, unstaggered and staggered, against Prandtl's
//! biplane factor ([`biplane_sigma`], computed in the Trefftz plane;
//! Millikan's fit agrees to 1%) and Munk's stagger theorem.
//!
//! With lift coefficients `l1`, `l2` on the two wings (each still
//! elliptically loaded), Prandtl's induced drag is `∝ l1² + 2σ l1 l2 +
//! l2²`; the test compares the pair's far-field `CDi/CL²` with the single
//! wing's, so the lattice's own span efficiency cancels.
//!
//! Findings (4 chordwise vortices, 16 strips per half wing):
//! - With both wings in one `COMPONENT`, the lattice is within 0.7% of
//!   Prandtl's factor (0.5% to 0.8%) at g/b = 0.05 to 0.3, unstaggered and
//!   with the upper wing 0.3 span behind (32 strips, 0.15 span: 0.25%). By
//!   Munk's theorem σ does not depend on stagger, only the lift split
//!   does (the rear wing carries 47% to 79% of the front wing's lift);
//!   near-field over far-field drag stays within 0.4% of its unstaggered
//!   value.
//! - Even unstaggered the two wings differ by 1% to 5% in lift: AVL's
//!   wake runs along x in each wing's plane, not with the stream.
//! - In separate components (AVL's default) the finite core between the
//!   surfaces spoils close gaps: at g/b = 0.05 the factor is 12% short and
//!   the near-field drag 11% above the far-field drag (32 strips: 2%).

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::biplane_sigma;
use volar_theory::wings::EllipticWing;

const GAPS: [f64; 4] = [0.05, 0.1, 0.2, 0.3];
const HEAD: &str = "SURFACE\nWing\n#Nchordwise Cspace\n4 1\n";

/// One elliptic wing (`gap` None) or two, the second (upper) at height
/// `g` and `xs` aft; `one` puts both in COMPONENT 1.
fn text(gap: Option<(f64, f64)>, one: bool) -> String {
    let w = EllipticWing {
        aspect_ratio: 6.0,
        span: 2.0,
        intervals: 16,
        n_span: 1,
        n_chord: 4,
        ..Default::default()
    };
    let mut t = w.avl_text().unwrap();
    assert!(t.contains(HEAD));
    let comp = if one { "COMPONENT\n1\n" } else { "" };
    t = t.replacen(HEAD, &format!("{HEAD}{comp}"), 1);
    if let Some((g, xs)) = gap {
        let surface = t[t.find("SURFACE").unwrap()..].to_string();
        let upper = surface.replacen(
            &format!("{HEAD}{comp}"),
            &format!("SURFACE\nUpper\n4 1\n{comp}TRANSLATE\n{xs} 0.0 {g}\n"),
            1,
        );
        t += &upper;
    }
    t
}

struct Pair {
    /// Far-field `CDi/CL²`.
    k: f64,
    /// Near-field over far-field drag.
    near_far: f64,
    /// Each surface's lift coefficient.
    lifts: Vec<f64>,
}

fn run(text: &str) -> Pair {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.05,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let ff = s.far_field.value;
    Pair {
        k: ff.cd / (ff.cl * ff.cl),
        near_far: s.totals.loads.cd / ff.cd,
        lifts: s.surfaces.iter().map(|x| x.cl).collect(),
    }
}

/// The pair's `CDi/CL²` over the single wing's (same reference area),
/// times 2, and Prandtl's value for the measured lift split.
fn factors(single: &Pair, pair: &Pair, gap_over_span: f64) -> (f64, f64) {
    let (l1, l2) = (pair.lifts[0], pair.lifts[1]);
    let sigma = biplane_sigma(gap_over_span);
    let prandtl = (l1 * l1 + 2.0 * sigma * l1 * l2 + l2 * l2) / ((l1 + l2).powi(2) / 2.0);
    (2.0 * pair.k / single.k, prandtl)
}

#[test]
fn one_component_biplane_against_prandtl_and_munk() {
    let single = run(&text(None, true));
    for gb in GAPS {
        let level = run(&text(Some((2.0 * gb, 0.0)), true));
        let staggered = run(&text(Some((2.0 * gb, 0.6)), true));
        for (name, p) in [("unstaggered", &level), ("staggered", &staggered)] {
            let (lattice, prandtl) = factors(&single, p, gb);
            assert!(
                (lattice / prandtl - 1.0).abs() < 0.01,
                "{name} g/b {gb}: {lattice} against {prandtl}"
            );
        }
        // Equal wings, unstaggered: lifts nearly equal.
        let split = level.lifts[1] / level.lifts[0];
        assert!((split - 1.0).abs() < 0.06, "g/b {gb}: {split}");
        // Staggered: the rear wing sits in the front wing's downwash.
        let split = staggered.lifts[1] / staggered.lifts[0];
        assert!(split > 0.4 && split < 0.9, "g/b {gb}: {split}");
        assert!(
            (staggered.near_far - level.near_far).abs() < 5e-3,
            "g/b {gb}: {} {}",
            staggered.near_far,
            level.near_far
        );
    }
}

#[test]
fn separate_components_spoil_close_gaps() {
    let single = run(&text(None, false));
    let gb = 0.05;
    let pair = run(&text(Some((2.0 * gb, 0.0)), false));
    let (lattice, prandtl) = factors(&single, &pair, gb);
    assert!(lattice / prandtl < 0.9, "{lattice} {prandtl}");
    assert!(pair.near_far > 1.05, "{}", pair.near_far);
    let one = run(&text(Some((2.0 * gb, 0.0)), true));
    assert!(one.near_far < 1.0, "{}", one.near_far);
}
