//! T2069: the induced drag of a flapped wing near the ground.
//!
//! The AR 8 flapped wing of T2057 (span 2, 8 equally spaced chordwise
//! vortices, 24 strips per side, full-span flap hinged at 0.7 chord)
//! over AVL's ground plane at h/c 0.25 and 1 and in free air, lifted
//! by the flap (±2° at α = 0) or by α (2°, flap 0). AVL's Trefftz-plane
//! values (`far_field`): `CL`, `CDi` and the span efficiency.
//!
//! Theory:
//! - The image lifting line (`analytic::ground_lifting_line_loads`,
//!   section slope 2π, uniform section angle as a full-span flap or α
//!   gives on a rectangular wing).
//! - The combined model of T2030: the 2D plate's slope over the ground
//!   (`analytic::ground_flat_plate_2d`, k = cl_α/2π) as the section slope
//!   of the image lifting line, i.e. the line at AR/k with
//!   `CDi/CL²` divided by k.
//!
//! Findings:
//! - `CDi/CL²` with the flap is 6.2% above that with α at h/c 0.25, 3.2%
//!   at 1 and 1.7% in free air (span efficiency 0.956 against 0.972 in
//!   free air): the flap's span load is a little less elliptic.
//! - The ground's cut of `CDi/CL²` (over free air) is ×0.276 (flap) and
//!   ×0.264 (α) at h/c 0.25; the combined model gives ×0.287, within 4%
//!   and 8%, the plain image lifting line ×0.321 (16% and 22% high). At
//!   h/c 1: ×0.606, ×0.598, combined ×0.615, plain ×0.620.
//! - The row's "within 5% of the image lifting line" holds only in the
//!   ratio form with the combined model for the flap; the plain line is
//!   16% high at h/c 0.25. As in T2030 the gap near the ground is
//!   chord-dominated.
//! - The Trefftz `CL` is odd in δ (the near-field CL is not: T2057's δ²
//!   lift is a near-field local-velocity force) and `CDi` even, to 1e-12.

use std::f64::consts::PI;
use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{ground_flat_plate_2d, ground_lifting_line_loads};

const AR: f64 = 8.0;

/// AVL's Trefftz (CL, CDi, e) at `alpha` and flap `d` (degrees), ground
/// `hc` chords below (None: free air).
fn run(hc: Option<f64>, alpha: f64, d: f64) -> (f64, f64, f64) {
    let c = 2.0 / AR;
    let header = match hc {
        Some(h) => format!("1 1 {}", -h * c),
        None => "1 0 0.0".to_string(),
    };
    let sec =
        |y: f64| format!("SECTION\n0.0 {y} 0.0 {c} 0.0\nCONTROL\nflap 1.0 0.7 0.0 0.0 0.0 1.0\n");
    let text = format!(
        "W\n0.0\n{header}\n{} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n8 0.0 24 -2.0\n{}{}",
        2.0 * c,
        0.25 * c,
        sec(0.0),
        sec(1.0)
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: alpha.to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![d],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let v = solve(&f, &mesh, &op, &[]).unwrap().far_field.value;
    (v.cl, v.cd, v.spanef)
}

/// (plain image lifting line, combined model) `CDi/CL²`.
fn models(hc: Option<f64>) -> (f64, f64) {
    let hb = hc.map_or(1e6, |h| h / AR);
    let k = hc.map_or(1.0, |h| ground_flat_plate_2d(h, 64).0 / (2.0 * PI));
    let (c1, _, d1) = ground_lifting_line_loads(|_| 1.0, AR, hb, |_| 0.05, 64);
    let (c2, _, d2) = ground_lifting_line_loads(|_| 1.0, AR / k, hb, |_| 0.05, 64);
    (d1 / (c1 * c1), d2 / (c2 * c2) / k)
}

#[test]
fn flapped_wing_induced_drag_near_the_ground() {
    let k_of = |cl: f64, cd: f64| cd / (cl * cl);
    let (fp, fm, fa) = (
        run(None, 0.0, 2.0),
        run(None, 0.0, -2.0),
        run(None, 2.0, 0.0),
    );
    let free = (k_of(fp.0, fp.1), k_of(fa.0, fa.1));
    let free_models = models(None);
    // (h/c, flap over α, flap ground cut, α ground cut, combined, plain)
    let want = [
        (Some(0.25), 1.062, 0.2755, 0.2639, 0.2870, 0.3209),
        (Some(1.0), 1.032, 0.6063, 0.5976, 0.6149, 0.6196),
        (None, 1.017, 1.0, 1.0, 1.0, 1.0),
    ];
    assert!((fp.0 + fm.0).abs() < 1e-12 && (fp.1 - fm.1).abs() < 1e-12 * fp.1.abs().max(1e-3));
    assert!(
        (fp.2 - 0.9557).abs() < 5e-4 && (fa.2 - 0.9720).abs() < 5e-4,
        "{fp:?} {fa:?}"
    );
    for (hc, over, cut_f, cut_a, comb, plain) in want {
        let (p, m, a) = (run(hc, 0.0, 2.0), run(hc, 0.0, -2.0), run(hc, 2.0, 0.0));
        assert!(
            (p.0 + m.0).abs() < 1e-12 && (p.1 - m.1).abs() < 1e-12,
            "{hc:?}: {p:?} {m:?}"
        );
        let (kf, ka) = (k_of(p.0, p.1), k_of(a.0, a.1));
        let (pl, co) = models(hc);
        let (cf, ca) = (kf / free.0, ka / free.1);
        let (cc, cp) = (co / free_models.1, pl / free_models.0);
        println!(
            "h/c {hc:?}: CDi/CL^2 flap {kf:.5} alpha {ka:.5} (flap/alpha {:.4}); e {:.4} {:.4}; \
             ground cut flap {cf:.4} alpha {ca:.4}, combined {cc:.4}, plain LL {cp:.4}",
            kf / ka,
            p.2,
            a.2
        );
        assert!((kf / ka - over).abs() < 2e-3, "{hc:?}: {}", kf / ka);
        assert!(
            (cf - cut_f).abs() < 1e-3 && (ca - cut_a).abs() < 1e-3,
            "{hc:?}: {cf} {ca}"
        );
        assert!(
            (cc - comb).abs() < 1e-3 && (cp - plain).abs() < 1e-3,
            "{hc:?}: {cc} {cp}"
        );
    }
}
