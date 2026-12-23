//! T1860: docs/theory/vortex-spacing.md's CSPACER rule, rebuilt from the
//! page's own words, equals `cspacer` for 1 to 30 panels, CLAF 0.5, 1 and
//! 1.2, on the pure laws (Cspace 0 equal, 1 cosine, 2 sine, −2 minus
//! sine), to 1e-12. Before T1860 the page put the cosine control point
//! "1 + 2·CLAF steps after the vortex"; it is 2·CLAF steps after it (1 +
//! 2·CLAF after the edge), which this test pins.

use volar_geom::spacing::cspacer;
use volar_testdata::doc_blocks;

/// Edge, vortex and control point of panel `k` (from 1) of `nvc` by the
/// page's rule.
fn by_page(law: f64, nvc: usize, k: usize, claf: f64) -> [f64; 3] {
    let pi = std::f64::consts::PI;
    let n4 = (4 * nvc) as f64;
    let k = k as f64;
    if law == 0.0 {
        let d = 1.0 / n4;
        let edge = 4.0 * (k - 1.0) * d;
        return [edge, edge + d, edge + d + 2.0 * d * claf];
    }
    let (dt, first, x): (f64, f64, fn(f64) -> f64) = if law == 1.0 {
        (pi / (n4 + 2.0), 4.0 * k - 3.0, |a| (1.0 - a.cos()) / 2.0)
    } else if law == 2.0 {
        (pi / 2.0 / (n4 + 1.0), 4.0 * k - 3.0, |a| 1.0 - a.cos())
    } else {
        (pi / 2.0 / (n4 + 1.0), 4.0 * k - 4.0, f64::sin)
    };
    let edge = first * dt;
    let vortex = edge + dt;
    let control = vortex + 2.0 * claf * dt;
    [x(edge), x(vortex), x(control)]
}

#[test]
fn cspacer_follows_the_page_rule() {
    let block = doc_blocks("docs/theory/vortex-spacing.md", "text")
        .into_iter()
        .find(|b| b.contains("cosine:  angle steps"))
        .expect("the CSPACER block");
    for words in [
        "dθ = π/(4 NVC + 2); edge at (4k−3) dθ, vortex one step later,",
        "control point 2·CLAF steps after the vortex;  x = (1 − cos angle)/2",
        "the same steps on a quarter circle, dθ = (π/2)/(4 NVC + 1);  x = 1 − cos angle",
        "as sine, but the edge at (4k−4) dθ;  x = sin angle",
        "control edge + d + 2d·CLAF,   d = 1/(4 NVC)",
    ] {
        assert!(block.contains(words), "{words}\n{block}");
    }
    let page = std::fs::read_to_string(
        volar_testdata::workspace_root().join("docs/theory/vortex-spacing.md"),
    )
    .unwrap()
    .replace("\r\n", "\n");
    assert!(
        page.contains("the first edge is set to 0 and edge `NVC + 1` (the trailing edge) to 1")
    );
    let mut checked = 0;
    for law in [0.0, 1.0, 2.0, -2.0] {
        for claf in [0.5, 1.0, 1.2] {
            for nvc in 1..=30 {
                let c = cspacer(nvc, law, claf);
                for k in 1..=nvc {
                    let mut want = by_page(law, nvc, k, claf);
                    if k == 1 {
                        want[0] = 0.0;
                    }
                    let got = [c.edges[k - 1], c.vortex[k - 1], c.control[k - 1]];
                    for (g, w) in got.iter().zip(want) {
                        assert!(
                            (g - w).abs() <= 1e-12,
                            "Cspace {law}, CLAF {claf}, NVC {nvc}, panel {k}: {got:?} vs {want:?}"
                        );
                    }
                    checked += 1;
                }
            }
        }
    }
    assert_eq!(checked, 4 * 3 * (30 * 31 / 2));
    for nvc in 1..=30 {
        assert_eq!(cspacer(nvc, 1.0, 1.0).edges[nvc], 1.0);
    }
}
