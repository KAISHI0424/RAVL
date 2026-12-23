//! T1859: docs/theory/vortex-spacing.md's spacing laws hold for VOLAR's
//! port of SPACER: with θ = π·i/(n − 1), `pspace` 1 gives the cosine law
//! x = (1 − cos θ)/2, 2 the sine law x = 1 − cos(θ/2), −2 the minus-sine
//! law x = sin(θ/2), for n from 2 to 60, to 1e-10 (AVL's truncated π
//! moves points by up to 4.5e-11, see `spacer`'s docs).

use volar_geom::spacing::spacer;
use volar_testdata::doc_blocks;

/// A spacing law: x of the angle θ.
type Law = fn(f64) -> f64;

#[test]
fn spacer_follows_the_page_laws() {
    let blocks = doc_blocks("docs/theory/vortex-spacing.md", "text");
    assert!(blocks.iter().any(|b| b.starts_with("x = (1 − cos θ) / 2,")));
    let sine = blocks
        .iter()
        .find(|b| b.starts_with("sine:"))
        .expect("the sine block");
    assert!(sine.contains("x = 1 − cos(θ/2)"), "{sine}");
    assert!(sine.contains("x = sin(θ/2)"), "{sine}");
    let laws: [(f64, Law); 3] = [
        (1.0, |t| (1.0 - t.cos()) / 2.0),
        (2.0, |t| 1.0 - (t / 2.0).cos()),
        (-2.0, |t| (t / 2.0).sin()),
    ];
    let mut worst = 0.0f64;
    for (pspace, law) in laws {
        for n in 2..=60 {
            let x = spacer(n, pspace);
            assert_eq!(x.len(), n);
            for (i, &xi) in x.iter().enumerate() {
                let theta = std::f64::consts::PI * i as f64 / (n - 1) as f64;
                let err = (xi - law(theta)).abs();
                assert!(
                    err <= 1e-10,
                    "pspace {pspace}, n {n}, i {i}: {xi} vs {}",
                    law(theta)
                );
                worst = worst.max(err);
            }
        }
    }
    // The laws differ: a wrong law would be far off.
    assert!((spacer(5, 1.0)[1] - spacer(5, 2.0)[1]).abs() > 0.01);
    eprintln!("largest difference {worst:e}");
}
