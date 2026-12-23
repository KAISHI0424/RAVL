//! T479: Munk's stagger theorem for a 3D canard-wing pair. Two equal
//! elliptic wings (AR 6, span 2, 16 intervals per half, 2 chordwise
//! vortices, y symmetry) 0.5 span apart vertically, the upper one
//! staggered x = −0.5 to +2 (−0.25 to 1 span) behind the lower one, at
//! α = 0. Each wing's incidence is trimmed (Newton on the section
//! incidences) so that each carries CL 0.4 on its own area.
//!
//! Findings:
//! - The total induced drag does not depend on the stagger at fixed lift
//!   split: the Trefftz CD stays within 0.07% from stagger −0.5 to 4 (the
//!   row's 0.5%), and the near-field total within 0.12%. What is left
//!   comes from the trim changing each wing's spanwise load shape a
//!   little (the incidences move by up to 1.5°), which Munk's theorem
//!   holds fixed.
//! - The split between the wings does depend on it: the forward wing
//!   rides in the aft wing's upwash and the aft wing in the forward
//!   wing's downwash, so the forward wing's share of the near-field drag
//!   falls from 0.51 unstaggered to 0.39 at stagger 1 span (and the
//!   lower wing's share rises to 0.59 when it is the aft one, at −0.25
//!   span), while the total holds.
//! - AVL's Trefftz plane sees no stagger at all (its wake runs along x),
//!   so Munk's theorem is built into AVL's Trefftz drag exactly for a
//!   given circulation; the test checks it through the trimmed loads.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::wings::EllipticWing;

const AR: f64 = 6.0;

/// The lower wing (incidence `inc[0]`) and the upper wing (`inc[1]`)
/// at `(stagger, 0, gap)`.
fn text(stagger: f64, gap: f64, inc: [f64; 2]) -> String {
    let w = EllipticWing {
        aspect_ratio: AR,
        span: 2.0,
        intervals: 16,
        n_span: 1,
        n_chord: 2,
        ..Default::default()
    };
    let t = w.avl_text().unwrap();
    assert!(t.contains(" 0.0 1 0\n"));
    let surface = t[t.find("SURFACE").unwrap()..].to_string();
    let front = t.replace(" 0.0 1 0\n", &format!(" {} 1 0\n", inc[0]));
    let aft = surface
        .replacen("SURFACE\nWing\n", "SURFACE\nAft\n", 1)
        .replace(" 0.0 1 0\n", &format!(" {} 1 0\n", inc[1]));
    let i = aft.find("\nSECTION").unwrap();
    let aft = format!(
        "{}\nTRANSLATE\n{} 0.0 {}{}",
        &aft[..i],
        stagger,
        gap,
        &aft[i..]
    );
    front + &aft
}

/// `(CL lower, CL upper, CD_ff, CD, CD lower, CD upper)`.
fn run(stagger: f64, gap: f64, inc: [f64; 2]) -> [f64; 6] {
    let f = parse_avl(&text(stagger, gap, inc)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    [
        s.surfaces[0].cl,
        s.surfaces[1].cl,
        s.far_field.value.cd,
        s.totals.loads.cd,
        s.surfaces[0].cd,
        s.surfaces[1].cd,
    ]
}

/// Incidences (degrees) giving each wing CL `target`, by Newton.
fn trim(stagger: f64, gap: f64, target: f64) -> ([f64; 2], [f64; 6]) {
    let mut inc = [4.0, 4.0];
    for _ in 0..8 {
        let r = run(stagger, gap, inc);
        if (r[0] - target).abs() < 1e-12 && (r[1] - target).abs() < 1e-12 {
            break;
        }
        let h = 0.01;
        let r0 = run(stagger, gap, [inc[0] + h, inc[1]]);
        let r1 = run(stagger, gap, [inc[0], inc[1] + h]);
        let j = [
            [(r0[0] - r[0]) / h, (r1[0] - r[0]) / h],
            [(r0[1] - r[1]) / h, (r1[1] - r[1]) / h],
        ];
        let (e0, e1) = (target - r[0], target - r[1]);
        let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
        inc[0] += (e0 * j[1][1] - e1 * j[0][1]) / det;
        inc[1] += (j[0][0] * e1 - j[1][0] * e0) / det;
    }
    (inc, run(stagger, gap, inc))
}

const STAGGERS: [f64; 6] = [0.0, 0.5, 1.0, 2.0, 4.0, -0.5];

#[test]
fn total_induced_drag_ignores_stagger() {
    let rows: Vec<(f64, [f64; 2], [f64; 6])> = STAGGERS
        .iter()
        .map(|&st| {
            let (inc, r) = trim(st, 1.0, 0.4);
            (st, inc, r)
        })
        .collect();
    let (cdff0, cd0) = (rows[0].2[2], rows[0].2[3]);
    for (st, inc, r) in &rows {
        let share = r[4] / (r[4] + r[5]);
        println!(
            "stagger {st}: incidences {:.3} {:.3}, CD_ff {:.6e} ({:+.3e}), CD {:.6e} ({:+.3e}), lower share {share:.3}",
            inc[0],
            inc[1],
            r[2],
            r[2] / cdff0 - 1.0,
            r[3],
            r[3] / cd0 - 1.0
        );
        assert!(
            (r[0] - 0.4).abs() < 1e-9 && (r[1] - 0.4).abs() < 1e-9,
            "{st}: {r:?}"
        );
        assert!((r[2] / cdff0 - 1.0).abs() < 1e-3, "{st}: CD_ff {}", r[2]);
        assert!((r[3] / cd0 - 1.0).abs() < 2e-3, "{st}: CD {}", r[3]);
    }
    let share = |i: usize| rows[i].2[4] / (rows[i].2[4] + rows[i].2[5]);
    assert!((0.50..0.52).contains(&share(0)), "{}", share(0));
    assert!((0.38..0.40).contains(&share(3)), "{}", share(3));
    assert!((0.58..0.60).contains(&share(5)), "{}", share(5));
}
