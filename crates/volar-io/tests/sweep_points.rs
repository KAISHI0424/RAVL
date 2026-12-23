//! T797: `SweepFile::points` (factorial, zip, Latin hypercube) and the
//! SplitMix64 generator: counts, order, reproducible seeds, one point per
//! stratum, and the generator's published first outputs.

use proptest::prelude::*;
use volar_io::sweep::{SplitMix64, parse_sweep};

#[test]
fn splitmix_reference_values() {
    // Seed 0: the first outputs of the reference implementation
    // (Vigna's splitmix64.c).
    let mut r = SplitMix64(0);
    assert_eq!(r.next_u64(), 0xE220_A839_7B1D_CDAF);
    assert_eq!(r.next_u64(), 0x6E78_9E6A_A1B9_65F4);
    assert_eq!(r.next_u64(), 0x06C4_5D18_8009_454F);
    let mut r = SplitMix64(1234567);
    assert_eq!(r.next_u64(), 6457827717110365317);
    assert_eq!(r.next_u64(), 3203168211198807973);
    for _ in 0..1000 {
        let x = r.next_f64();
        assert!((0.0..1.0).contains(&x));
    }
}

#[test]
fn factorial_and_zip() {
    let f = parse_sweep(
        "[sweep]\nmodel='a'\n[[parameter]]\npath='a'\nvalues=[1,2]\n\
         [[parameter]]\npath='b'\nstart=0\nstop=1\ncount=3\n",
    )
    .unwrap();
    assert_eq!(
        f.points(),
        vec![
            vec![1.0, 0.0],
            vec![1.0, 0.5],
            vec![1.0, 1.0],
            vec![2.0, 0.0],
            vec![2.0, 0.5],
            vec![2.0, 1.0],
        ]
    );
    let z = parse_sweep(
        "[sweep]\nmodel='a'\nsampling='zip'\n[[parameter]]\npath='a'\nvalues=[1,2,3]\n\
         [[parameter]]\npath='b'\nstart=0\nstop=1\ncount=3\n",
    )
    .unwrap();
    assert_eq!(
        z.points(),
        vec![vec![1.0, 0.0], vec![2.0, 0.5], vec![3.0, 1.0]]
    );
}

const PINNED: [&str; 4] = [
    "1.957325732570 0.025889986836",
    "4.131104737529 0.489968519143",
    "-1.376421194293 0.979504896287",
    "6.669882510557 0.717832939969",
];

fn lhs(samples: usize, seed: u64) -> volar_io::sweep::SweepFile {
    parse_sweep(&format!(
        "[sweep]\nmodel='a'\nsampling='lhs'\nsamples={samples}\nseed={seed}\n\
         [[parameter]]\npath='a'\nstart=-2\nstop=8\n\
         [[parameter]]\npath='b'\nstart=0\nstop=1\n"
    ))
    .unwrap()
}

#[test]
fn lhs_is_reproducible_and_pinned() {
    let p = lhs(4, 7).points();
    assert_eq!(p, lhs(4, 7).points());
    assert_ne!(p, lhs(4, 8).points());
    // Pinned, so a change of the generator or the order shows.
    let text: Vec<String> = p
        .iter()
        .map(|r| format!("{:.12} {:.12}", r[0], r[1]))
        .collect();
    assert_eq!(text, PINNED);
}

proptest! {
    #[test]
    fn one_point_per_stratum(samples in 1usize..80, seed in 0u64..=i64::MAX as u64) {
        let p = lhs(samples, seed).points();
        prop_assert_eq!(p.len(), samples);
        for (k, (lo, hi)) in [(-2.0, 8.0), (0.0, 1.0)].into_iter().enumerate() {
            let mut seen = vec![false; samples];
            for row in &p {
                let u = (row[k] - lo) / (hi - lo);
                prop_assert!((0.0..1.0).contains(&u), "{u}");
                let s = ((u * samples as f64).floor() as usize).min(samples - 1);
                prop_assert!(!seen[s], "stratum {s} twice");
                seen[s] = true;
            }
        }
    }

    #[test]
    fn factorial_counts(a in 1usize..6, b in 2usize..6, c in 1usize..6) {
        let list = |n: usize| (0..n).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
        let f = parse_sweep(&format!(
            "[sweep]\nmodel='m'\n[[parameter]]\npath='a'\nvalues=[{}]\n\
             [[parameter]]\npath='b'\nstart=0\nstop=1\ncount={b}\n\
             [[parameter]]\npath='c'\nvalues=[{}]\n",
            list(a),
            list(c)
        ))
        .unwrap();
        let p = f.points();
        prop_assert_eq!(p.len(), a * b * c);
        // The last parameter varies fastest.
        prop_assert_eq!(p[1][2], if c > 1 { 1.0 } else { 0.0 });
        let mut sorted = p.clone();
        sorted.sort_by(|x, y| x.partial_cmp(y).unwrap());
        sorted.dedup();
        prop_assert_eq!(sorted.len(), a * b * c);
    }
}
