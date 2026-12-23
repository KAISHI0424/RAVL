//! T342: property tests on `GAMSUM` with VOLAR's own unit solutions of
//! `vanilla` and `supra` (supra has controls and design variables):
//!
//! - `gamsum` equals a reference written here in AVL's exact order
//!   (`GAM_U = GAM_U_0 + sum GAM_U_D DELCON + sum GAM_U_G DELDES`, then
//!   `GAM = sum GAM_U * (VINF, WROT)` left to right) bit for bit, and the
//!   same reference with the unit sum reversed does not (so the bit check
//!   can see a mutated order);
//! - `GAM`, `GAM_D` and `GAM_G` are linear in (VINF, WROT): doubling both
//!   doubles them bit for bit and leaves `GAM_U` unchanged; the sum of two
//!   states gives the sum of their circulations to round-off;
//! - `GAM` is affine in DELCON and DELDES: its change from the undeflected
//!   state adds over two deflections and doubles with them (to round-off),
//!   and `GAM_D`, `GAM_G` do not depend on the deflections at all (bit for
//!   bit).

use std::sync::OnceLock;

use proptest::prelude::*;
use volar_aero::{
    Circulation, Flow, UNITS, control_unit_solutions, core_size, design_unit_solutions, gamsum,
    image_planes, normalwash_aic, prandtl_glauert, unit_solutions,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::runs_dir;

type Units = [Vec<f64>; UNITS];

/// A sample's unit solutions: `GAM_U_0`, `GAM_U_D`, `GAM_U_G`.
struct Unit {
    g0: Units,
    gd: Vec<Units>,
    gg: Vec<Units>,
}

fn unit(case: &str) -> Unit {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap();
    let m = Mesh::from_avl(&file, &dir, latin1).unwrap();
    let beta = prandtl_glauert(file.header.mach).unwrap();
    let aic = normalwash_aic(
        &m,
        beta,
        &image_planes(&file.header),
        &core_size(&file.header),
    );
    let r = file.header.xyz_ref;
    Unit {
        g0: unit_solutions(&m, &aic, r, None).unwrap(),
        gd: control_unit_solutions(&m, &aic, r, None).unwrap(),
        gg: design_unit_solutions(&m, &aic, r, None).unwrap(),
    }
}

fn cases() -> &'static [Unit; 2] {
    static C: OnceLock<[Unit; 2]> = OnceLock::new();
    C.get_or_init(|| [unit("vanilla"), unit("supra")])
}

fn weights(f: &Flow) -> [f64; UNITS] {
    [f.vinf.x, f.vinf.y, f.vinf.z, f.wrot.x, f.wrot.y, f.wrot.z]
}

/// AVL's GAMSUM written out; `reverse` sums the units last to first.
fn reference(u: &Unit, delcon: &[f64], deldes: &[f64], f: &Flow, reverse: bool) -> Circulation {
    let w = weights(f);
    let n = u.g0[0].len();
    let gam_u: Units = std::array::from_fn(|k| {
        (0..n)
            .map(|i| {
                let mut g = u.g0[k][i];
                for (d, x) in u.gd.iter().zip(delcon) {
                    g += d[k][i] * x;
                }
                for (d, x) in u.gg.iter().zip(deldes) {
                    g += d[k][i] * x;
                }
                g
            })
            .collect()
    });
    let dot = |x: &Units, i: usize| {
        let order: Vec<usize> = if reverse {
            (0..UNITS).rev().collect()
        } else {
            (0..UNITS).collect()
        };
        let mut s = x[order[0]][i] * w[order[0]];
        for &k in &order[1..] {
            s += x[k][i] * w[k];
        }
        s
    };
    Circulation {
        gam: (0..n).map(|i| dot(&gam_u, i)).collect(),
        gam_d: u
            .gd
            .iter()
            .map(|d| (0..n).map(|i| dot(d, i)).collect())
            .collect(),
        gam_g: u
            .gg
            .iter()
            .map(|d| (0..n).map(|i| dot(d, i)).collect())
            .collect(),
        gam_u,
    }
}

fn bits(v: &[f64]) -> Vec<u64> {
    v.iter().map(|x| x.to_bits()).collect()
}

fn same(a: &Circulation, b: &Circulation) -> bool {
    bits(&a.gam) == bits(&b.gam)
        && (0..UNITS).all(|k| bits(&a.gam_u[k]) == bits(&b.gam_u[k]))
        && a.gam_d.len() == b.gam_d.len()
        && a.gam_d
            .iter()
            .zip(&b.gam_d)
            .all(|(x, y)| bits(x) == bits(y))
        && a.gam_g.len() == b.gam_g.len()
        && a.gam_g
            .iter()
            .zip(&b.gam_g)
            .all(|(x, y)| bits(x) == bits(y))
}

/// `|a - b| <= tol * peak` everywhere, peak the largest |a|, |b|.
fn near(what: &str, a: &[f64], b: &[f64], tol: f64) -> Result<(), TestCaseError> {
    let peak = a.iter().chain(b).fold(0.0f64, |m, x| m.max(x.abs()));
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        prop_assert!(
            (x - y).abs() <= tol * peak,
            "{what} {}: {x:e} vs {y:e} (peak {peak:e})",
            i + 1
        );
    }
    Ok(())
}

fn flow() -> impl Strategy<Value = Flow> {
    prop::array::uniform6(-2.0..2.0f64).prop_map(|a| Flow {
        vinf: Vec3::new(a[0], a[1], a[2]),
        wrot: Vec3::new(a[3], a[4], a[5]),
    })
}

fn add(a: &Flow, b: &Flow) -> Flow {
    Flow {
        vinf: a.vinf + b.vinf,
        wrot: a.wrot + b.wrot,
    }
}

fn scale(a: &Flow, s: f64) -> Flow {
    Flow {
        vinf: a.vinf * s,
        wrot: a.wrot * s,
    }
}

#[test]
fn the_samples_have_what_the_properties_need() {
    let s = &cases()[1];
    assert!(!s.gd.is_empty(), "supra has controls");
    assert!(!s.gg.is_empty(), "supra has design variables");
    for u in cases() {
        assert!(u.gd.len() <= 8 && u.gg.len() <= 8, "the strategies draw 8");
        let n = u.g0[0].len();
        assert!(n > 0);
        assert!(
            u.g0.iter()
                .all(|g| g.len() == n && g.iter().all(|x| x.is_finite()))
        );
    }
}

#[test]
fn a_reversed_unit_order_is_seen() {
    // On a fixed state, the reversed sum differs from gamsum somewhere, so
    // the bit-for-bit property below would catch a mutated order.
    let f = Flow {
        vinf: Vec3::new(0.9962, -0.0349, 0.0872),
        wrot: Vec3::new(0.12, -0.05, 0.03),
    };
    for u in cases() {
        let dc: Vec<f64> = (0..u.gd.len()).map(|n| 0.5 * n as f64 - 1.0).collect();
        let dd: Vec<f64> = (0..u.gg.len()).map(|n| 0.25 * (n + 1) as f64).collect();
        let c = gamsum(&u.g0, &u.gd, &u.gg, &dc, &dd, &f);
        assert!(same(&c, &reference(u, &dc, &dd, &f, false)));
        assert!(!same(&c, &reference(u, &dc, &dd, &f, true)));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn gamsum_is_avls_sum_bit_for_bit(
        which in 0usize..2,
        f in flow(),
        dc in prop::collection::vec(-30.0..30.0f64, 8),
        dd in prop::collection::vec(-2.0..2.0f64, 8),
    ) {
        let u = &cases()[which];
        let (dc, dd) = (&dc[..u.gd.len()], &dd[..u.gg.len()]);
        let c = gamsum(&u.g0, &u.gd, &u.gg, dc, dd, &f);
        prop_assert!(same(&c, &reference(u, dc, dd, &f, false)));
    }

    #[test]
    fn doubling_the_flow_doubles_the_circulation_bit_for_bit(
        which in 0usize..2,
        f in flow(),
        dc in prop::collection::vec(-30.0..30.0f64, 8),
        dd in prop::collection::vec(-2.0..2.0f64, 8),
    ) {
        let u = &cases()[which];
        let (dc, dd) = (&dc[..u.gd.len()], &dd[..u.gg.len()]);
        let a = gamsum(&u.g0, &u.gd, &u.gg, dc, dd, &f);
        let b = gamsum(&u.g0, &u.gd, &u.gg, dc, dd, &scale(&f, 2.0));
        let twice = |v: &[f64]| v.iter().map(|x| 2.0 * x).collect::<Vec<_>>();
        prop_assert_eq!(bits(&b.gam), bits(&twice(&a.gam)));
        for (x, y) in b.gam_d.iter().zip(&a.gam_d) {
            prop_assert_eq!(bits(x), bits(&twice(y)));
        }
        for (x, y) in b.gam_g.iter().zip(&a.gam_g) {
            prop_assert_eq!(bits(x), bits(&twice(y)));
        }
        for k in 0..UNITS {
            prop_assert_eq!(bits(&b.gam_u[k]), bits(&a.gam_u[k]));
        }
    }

    #[test]
    fn the_circulation_is_linear_in_the_flow(
        which in 0usize..2,
        f1 in flow(),
        f2 in flow(),
        dc in prop::collection::vec(-30.0..30.0f64, 8),
        dd in prop::collection::vec(-2.0..2.0f64, 8),
    ) {
        let u = &cases()[which];
        let (dc, dd) = (&dc[..u.gd.len()], &dd[..u.gg.len()]);
        let g = |f: &Flow| gamsum(&u.g0, &u.gd, &u.gg, dc, dd, f);
        let (a, b, s) = (g(&f1), g(&f2), g(&add(&f1, &f2)));
        let sum = |x: &[f64], y: &[f64]| x.iter().zip(y).map(|(p, q)| p + q).collect::<Vec<_>>();
        near("GAM", &s.gam, &sum(&a.gam, &b.gam), 1e-13)?;
        for (n, ((x, y), z)) in a.gam_d.iter().zip(&b.gam_d).zip(&s.gam_d).enumerate() {
            near(&format!("GAM_D {n}"), z, &sum(x, y), 1e-13)?;
        }
        for (n, ((x, y), z)) in a.gam_g.iter().zip(&b.gam_g).zip(&s.gam_g).enumerate() {
            near(&format!("GAM_G {n}"), z, &sum(x, y), 1e-13)?;
        }
    }

    #[test]
    fn the_circulation_is_affine_in_the_deflections(
        f in flow(),
        d1 in prop::collection::vec(-30.0..30.0f64, 8),
        d2 in prop::collection::vec(-30.0..30.0f64, 8),
        e1 in prop::collection::vec(-2.0..2.0f64, 8),
        e2 in prop::collection::vec(-2.0..2.0f64, 8),
    ) {
        let u = &cases()[1];
        let (nc, ng) = (u.gd.len(), u.gg.len());
        let g = |dc: &[f64], dd: &[f64]| gamsum(&u.g0, &u.gd, &u.gg, dc, dd, &f);
        let z = g(&vec![0.0; nc], &vec![0.0; ng]);
        let a = g(&d1[..nc], &e1[..ng]);
        let b = g(&d2[..nc], &e2[..ng]);
        let both: (Vec<f64>, Vec<f64>) = (
            d1[..nc].iter().zip(&d2).map(|(x, y)| x + y).collect(),
            e1[..ng].iter().zip(&e2).map(|(x, y)| x + y).collect(),
        );
        let s = g(&both.0, &both.1);
        let doubled: (Vec<f64>, Vec<f64>) = (
            d1[..nc].iter().map(|x| 2.0 * x).collect(),
            e1[..ng].iter().map(|x| 2.0 * x).collect(),
        );
        let t = g(&doubled.0, &doubled.1);
        let change = |c: &Circulation| -> Vec<f64> { c.gam.iter().zip(&z.gam).map(|(x, y)| x - y).collect() };
        let (ca, cb) = (change(&a), change(&b));
        let sum: Vec<f64> = ca.iter().zip(&cb).map(|(x, y)| x + y).collect();
        let scale_ref: Vec<f64> = z.gam.iter().map(|x| x.abs()).chain(sum.iter().copied()).collect();
        // Round-off relative to the circulations themselves, not only to
        // their changes (a change can cancel to near zero).
        let peak = scale_ref.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        for (i, (x, y)) in change(&s).iter().zip(&sum).enumerate() {
            prop_assert!((x - y).abs() <= 1e-13 * peak, "sum {}: {x:e} vs {y:e}", i + 1);
        }
        for (i, (x, y)) in change(&t).iter().zip(&ca).enumerate() {
            prop_assert!((x - 2.0 * y).abs() <= 1e-13 * peak, "double {}: {x:e} vs {y:e}", i + 1);
        }
        // GAM_D and GAM_G do not depend on the deflections.
        for (x, y) in a.gam_d.iter().zip(&z.gam_d) {
            prop_assert_eq!(bits(x), bits(y));
        }
        for (x, y) in a.gam_g.iter().zip(&z.gam_g) {
            prop_assert_eq!(bits(x), bits(y));
        }
    }
}
