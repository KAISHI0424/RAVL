//! T073: `srdvelc` against AVL's own SRDVELC (probe `srdvelc`, data in
//! `tests/data/probes/srdvelc.txt` from T139): every value, including the
//! NaN and infinite ones AVL gives on the segment's line or for a
//! zero-length segment.

use volar_aero::srdvelc;
use volar_geom::Vec3;
use volar_testdata::workspace_root;

fn rows() -> Vec<Vec<f64>> {
    let text = std::fs::read_to_string(workspace_root().join("tests/data/probes/srdvelc.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            l.split_whitespace()
                .map(|x| match x {
                    "NaN" => f64::NAN,
                    "Infinity" => f64::INFINITY,
                    "-Infinity" => f64::NEG_INFINITY,
                    _ => x.parse().unwrap(),
                })
                .collect()
        })
        .collect()
}

/// Same value: bit for bit, or both NaN.
fn same(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
}

#[test]
fn matches_every_probe_row_bit_for_bit() {
    let rows = rows();
    assert_eq!(rows.len(), 134);
    let (mut finite, mut special) = (0, 0);
    for (n, v) in rows.iter().enumerate() {
        assert_eq!(v.len(), 23);
        let t = |i: usize| Vec3::new(v[i], v[i + 1], v[i + 2]);
        let r = srdvelc(t(0), t(3), t(6), v[9], v[10]);
        let ours = [
            r.source.x,
            r.source.y,
            r.source.z,
            r.doublet[0][0],
            r.doublet[0][1],
            r.doublet[0][2],
            r.doublet[1][0],
            r.doublet[1][1],
            r.doublet[1][2],
            r.doublet[2][0],
            r.doublet[2][1],
            r.doublet[2][2],
        ];
        for (k, (&o, &f)) in ours.iter().zip(&v[11..]).enumerate() {
            assert!(
                same(o, f),
                "row {}, value {k}: VOLAR {o:e}, AVL {f:e}",
                n + 1
            );
            if f.is_finite() {
                finite += 1;
            } else {
                special += 1;
            }
        }
    }
    assert_eq!(finite + special, 134 * 12);
    assert_eq!((finite, special), (1536, 72));
}

mod props {
    use super::*;
    use proptest::prelude::*;

    fn pt() -> impl Strategy<Value = Vec3> {
        (-3.0..3.0f64, -3.0..3.0f64, -3.0..3.0f64).prop_map(|(x, y, z)| Vec3::new(x, y, z))
    }

    fn all(r: &volar_aero::SourceDoubletVelocity) -> [f64; 12] {
        let d = r.doublet;
        [
            r.source.x, r.source.y, r.source.z, d[0][0], d[0][1], d[0][2], d[1][0], d[1][1],
            d[1][2], d[2][0], d[2][1], d[2][2],
        ]
    }

    fn close(a: &[f64; 12], b: &[f64; 12]) -> bool {
        let scale = a.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        a.iter()
            .zip(b)
            .all(|(x, y)| (x - y).abs() <= 1e-12 * scale.max(1e-300))
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(3000))]

        /// A y-mirror image of the whole setup gives the mirrored velocities,
        /// bit for bit.
        #[test]
        fn y_mirror_is_exact(p in pt(), a in pt(), b in pt(), beta in 0.3..1.0f64, rc in 0.0..0.2f64) {
            let m = |v: Vec3| Vec3::new(v.x, -v.y, v.z);
            let r = srdvelc(p, a, b, beta, rc);
            let s = srdvelc(m(p), m(a), m(b), beta, rc);
            let sign = [1.0, -1.0, 1.0];
            prop_assert_eq!(s.source, m(r.source));
            for k in 0..3 {
                for j in 0..3 {
                    prop_assert_eq!(s.doublet[k][j], sign[k] * sign[j] * r.doublet[k][j]);
                }
            }
        }

        /// The segment's direction doesn't matter.
        #[test]
        fn reversing_the_segment(p in pt(), a in pt(), b in pt(), beta in 0.3..1.0f64, rc in 0.01..0.2f64) {
            let r = all(&srdvelc(p, a, b, beta, rc));
            let s = all(&srdvelc(p, b, a, beta, rc));
            prop_assert!(close(&r, &s), "{:?} vs {:?}", r, s);
        }

        /// Only relative positions count.
        #[test]
        fn shifting_everything(p in pt(), a in pt(), b in pt(), d in pt(), rc in 0.01..0.2f64) {
            let r = all(&srdvelc(p, a, b, 1.0, rc));
            let s = all(&srdvelc(p + d, a + d, b + d, 1.0, rc));
            // Shifting rounds the inputs, so allow a little more.
            let scale = r.iter().fold(0.0f64, |m, x| m.max(x.abs()));
            for (x, y) in r.iter().zip(&s) {
                prop_assert!((x - y).abs() <= 1e-9 * scale, "{} vs {}", x, y);
            }
        }
    }
}
