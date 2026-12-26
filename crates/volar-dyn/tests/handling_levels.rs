//! T876: MIL-F-8785C levels: every limit gives the level on each side of
//! it (the limit itself and the next number past it), and the ratings of
//! the sample run cases are pinned in `tests/data/handling/levels.txt`
//! (`VOLAR_UPDATE_SNAPSHOTS=1` writes it again).

mod common;

use common::inputs_of;
use volar_dyn::eigen::eigenmodes;
use volar_dyn::hq::{
    AircraftClass as K, Category as C, Level as L, dutch_roll_level, dutch_roll_ratio_level,
    mode_level, phugoid_level, roll_level, roll_spiral_level, short_period_level, spiral_level,
};
use volar_dyn::names::mode_infos;
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::{GLIBC_MATH, SYS_CASES, sys_dump, workspace_root};

fn up(x: f64) -> f64 {
    x.next_up()
}
fn down(x: f64) -> f64 {
    x.next_down()
}

#[test]
fn short_period_limits() {
    for (cat, l1, l2) in [
        (C::A, (0.35, 1.30), (0.25, 2.0)),
        (C::C, (0.35, 1.30), (0.25, 2.0)),
        (C::B, (0.30, 2.0), (0.20, 2.0)),
    ] {
        assert_eq!(short_period_level(l1.0, cat), L::One);
        assert_eq!(short_period_level(down(l1.0), cat), L::Two);
        assert_eq!(short_period_level(l1.1, cat), L::One);
        assert_eq!(
            short_period_level(up(l1.1), cat),
            if l1.1 < l2.1 { L::Two } else { L::Three }
        );
        assert_eq!(short_period_level(l2.0, cat), L::Two);
        assert_eq!(short_period_level(down(l2.0), cat), L::Three);
        assert_eq!(short_period_level(up(2.0), cat), L::Three);
        assert_eq!(short_period_level(0.15, cat), L::Three);
        assert_eq!(short_period_level(down(0.15), cat), L::Worse);
    }
}

#[test]
fn phugoid_limits() {
    assert_eq!(phugoid_level(0.04, None), L::One);
    assert_eq!(phugoid_level(down(0.04), None), L::Two);
    assert_eq!(phugoid_level(0.0, None), L::Two);
    assert_eq!(phugoid_level(-0.01, Some(55.0)), L::Three);
    assert_eq!(phugoid_level(-0.01, Some(down(55.0))), L::Worse);
    assert_eq!(phugoid_level(-0.01, None), L::Worse);
}

#[test]
fn dutch_roll_limits() {
    // (category, class, zeta, zeta omega, omega) of Level 1.
    let rows = [
        (C::A, K::I, 0.19, 0.35, 1.0),
        (C::A, K::IV, 0.19, 0.35, 1.0),
        (C::A, K::IIL, 0.19, 0.35, 0.4),
        (C::A, K::III, 0.19, 0.35, 0.4),
        (C::B, K::I, 0.08, 0.15, 0.4),
        (C::B, K::IV, 0.08, 0.15, 0.4),
        (C::C, K::I, 0.08, 0.15, 1.0),
        (C::C, K::IIC, 0.08, 0.15, 1.0),
        (C::C, K::IV, 0.08, 0.15, 1.0),
        (C::C, K::IIL, 0.08, 0.10, 0.4),
        (C::C, K::III, 0.08, 0.10, 0.4),
    ];
    for (cat, class, z, zw, w) in rows {
        // Damping-limited: omega large enough that zeta omega passes.
        let big = 10.0;
        assert_eq!(
            dutch_roll_level(z, big, cat, class),
            L::One,
            "{cat:?} {class:?}"
        );
        assert_eq!(
            dutch_roll_level(down(z), big, cat, class),
            L::Two,
            "{cat:?} {class:?}"
        );
        // zeta-omega-limited.
        let zeta = 0.9;
        assert_eq!(
            dutch_roll_level(zeta, up(zw / zeta).max(w), cat, class),
            L::One
        );
        let wn = down(zw / zeta);
        if wn >= w {
            assert_eq!(
                dutch_roll_level(zeta, wn, cat, class),
                L::Two,
                "{cat:?} {class:?}"
            );
        }
        // Frequency-limited.
        assert_eq!(dutch_roll_level(0.5, w.max(zw / 0.5), cat, class), L::One);
        if w > 0.4 {
            assert_eq!(
                dutch_roll_level(0.5, down(w), cat, class),
                L::Two,
                "{cat:?} {class:?}"
            );
        }
        // Level 2 and 3 are the same for every row.
        assert_eq!(dutch_roll_level(0.02, 2.5, cat, class), L::Two);
        assert_eq!(dutch_roll_level(down(0.02), 10.0, cat, class), L::Three);
        assert_eq!(dutch_roll_level(0.0, 0.4, cat, class), L::Three);
        assert_eq!(dutch_roll_level(0.0, down(0.4), cat, class), L::Worse);
        assert_eq!(dutch_roll_level(-0.01, 2.0, cat, class), L::Worse);
    }
}

/// Table VI's footnote: a damping ratio of 0.7 is the most required of
/// Class III, whatever the damping-frequency product; the frequency
/// limits still hold.
#[test]
fn class_three_dutch_roll_damping_is_capped_at_0_7() {
    for cat in [C::A, C::B, C::C] {
        // Product 0.7 * 0.41 = 0.287, under Category A's 0.35.
        assert_eq!(dutch_roll_level(0.7, 0.41, cat, K::III), L::One, "{cat:?}");
        assert_eq!(dutch_roll_level(0.7, down(0.4), cat, K::III), L::Worse);
    }
    assert_eq!(dutch_roll_level(0.7, 0.41, C::A, K::IIL), L::Two);
    assert_eq!(dutch_roll_level(down(0.7), 0.41, C::A, K::III), L::Two);
    assert_eq!(dutch_roll_level(0.7, 0.49, C::A, K::III), L::One);
    // Under every level's 0.4 rad/s, even at 0.7.
    assert_eq!(dutch_roll_level(0.7, 0.1, C::A, K::III), L::Worse);
}

#[test]
fn roll_limits() {
    let rows = [
        (C::A, K::I, 1.0, 1.4),
        (C::A, K::IV, 1.0, 1.4),
        (C::A, K::IIL, 1.4, 3.0),
        (C::A, K::III, 1.4, 3.0),
        (C::B, K::I, 1.4, 3.0),
        (C::B, K::IV, 1.4, 3.0),
        (C::C, K::I, 1.0, 1.4),
        (C::C, K::IIC, 1.0, 1.4),
        (C::C, K::IV, 1.0, 1.4),
        (C::C, K::IIL, 1.4, 3.0),
        (C::C, K::III, 1.4, 3.0),
    ];
    for (cat, class, l1, l2) in rows {
        assert_eq!(roll_level(Some(l1), cat, class), L::One);
        assert_eq!(roll_level(Some(up(l1)), cat, class), L::Two);
        assert_eq!(roll_level(Some(l2), cat, class), L::Two);
        assert_eq!(roll_level(Some(up(l2)), cat, class), L::Three);
        assert_eq!(roll_level(Some(10.0), cat, class), L::Three);
        assert_eq!(roll_level(Some(up(10.0)), cat, class), L::Worse);
        assert_eq!(roll_level(None, cat, class), L::Worse);
    }
}

#[test]
fn spiral_limits() {
    for (cat, l1) in [(C::A, 12.0), (C::B, 20.0), (C::C, 12.0)] {
        assert_eq!(spiral_level(None, cat), L::One);
        assert_eq!(spiral_level(Some(l1), cat), L::One);
        assert_eq!(spiral_level(Some(down(l1)), cat), L::Two);
        assert_eq!(spiral_level(Some(8.0), cat), L::Two);
        assert_eq!(spiral_level(Some(down(8.0)), cat), L::Three);
        assert_eq!(spiral_level(Some(4.0), cat), L::Three);
        assert_eq!(spiral_level(Some(down(4.0)), cat), L::Worse);
    }
}

/// T3048, 3.3.1.4: the product of damping ratio and frequency shall exceed
/// 0.5, 0.3 and 0.15 rad/s; Category A phases shall not have the mode.
#[test]
fn roll_spiral_limits() {
    for cat in [C::B, C::C] {
        for (limit, over, at) in [
            (0.5, L::One, L::Two),
            (0.3, L::Two, L::Three),
            (0.15, L::Three, L::Worse),
        ] {
            assert_eq!(roll_spiral_level(up(limit), 1.0, cat), over);
            assert_eq!(roll_spiral_level(limit, 1.0, cat), at);
            // The product counts, not either alone.
            assert_eq!(roll_spiral_level(0.5, up(2.0 * limit), cat), over);
            assert_eq!(roll_spiral_level(0.5, 2.0 * limit, cat), at);
        }
        assert_eq!(roll_spiral_level(-0.5, 2.0, cat), L::Worse);
        assert_eq!(roll_spiral_level(f64::NAN, 1.0, cat), L::Worse);
    }
    for zeta in [-1.0, 0.0, 0.5, 1e9] {
        assert_eq!(roll_spiral_level(zeta, 1.0, C::A), L::Worse);
    }
}

#[test]
fn sample_ratings_snapshot() {
    let mut text = String::from("# sample run mode: level for (B, II-L) and (A, IV)\n");
    let mut rated = 0;
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let vee = inp.parval[ip::VEE];
            let modes = eigenmodes(&sysmat(&inp).unwrap().a, vee, inp.bref, inp.unitl).unwrap();
            for (m, i) in modes.iter().zip(mode_infos(&modes, vee)) {
                if m.value.im < 0.0 {
                    continue; // one line per pair
                }
                let (b, a) = (mode_level(&i, C::B, K::IIL), mode_level(&i, C::A, K::IV));
                text.push_str(&format!(
                    "{name} {} {}: {b:?} {a:?}\n",
                    s.run,
                    i.name.label()
                ));
                rated += 1;
            }
        }
    }
    assert!(rated > 200, "{rated}");
    let path = workspace_root().join("tests/data/handling/levels.txt");
    if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    if GLIBC_MATH {
        assert_eq!(text, want);
    } else {
        assert_eq!(text.lines().count(), want.lines().count());
    }
}

/// T1917: the requirement each mode's level is judged by, as the VS Code
/// Modes table's hover quotes it (editors/vscode reads these strings).
#[test]
fn requirement_names() {
    use volar_dyn::ModeName as M;
    use volar_dyn::hq::requirement;
    assert_eq!(
        requirement(M::ShortPeriod),
        "MIL-F-8785C 3.2.2.1.2, Table IV: short-period damping ratio"
    );
    assert_eq!(
        requirement(M::Phugoid),
        "MIL-F-8785C 3.2.1.2: phugoid damping ratio (unstable: time to double)"
    );
    assert_eq!(
        requirement(M::DutchRoll),
        "MIL-F-8785C 3.3.1.1, Table VI: Dutch roll damping ratio, damping times frequency and frequency"
    );
    assert_eq!(
        requirement(M::Roll),
        "MIL-F-8785C 3.3.1.2, Table VII: roll mode time constant"
    );
    assert_eq!(
        requirement(M::Spiral),
        "MIL-F-8785C 3.3.1.3, Table VIII: spiral time to double amplitude"
    );
    assert_eq!(
        requirement(M::RollSpiral),
        "MIL-F-8785C 3.3.1.4: coupled roll-spiral damping times frequency (none in Category A)"
    );
    // T1991: docs/dynamics.md's levels table quotes the same words.
    let doc = volar_testdata::doc_text("docs/dynamics.md");
    for (label, m) in [
        ("Short period", M::ShortPeriod),
        ("Phugoid", M::Phugoid),
        ("Dutch roll", M::DutchRoll),
        ("Roll", M::Roll),
        ("Spiral", M::Spiral),
        ("Roll-spiral", M::RollSpiral),
    ] {
        let row = format!("| {label} | {} |", requirement(m));
        assert!(doc.contains(&row), "{row}");
    }
    // Each names the section its level function's docs cite.
    // Windows checks sources out with CRLF.
    let src = std::fs::read_to_string(workspace_root().join("crates/volar-dyn/src/hq.rs"))
        .unwrap()
        .replace("\r\n", "\n");
    for (sect, func) in [
        ("3.2.2.1.2, Table IV", "short_period_level"),
        ("3.2.1.2", "phugoid_level"),
        ("3.3.1.1, Table VI", "dutch_roll_level"),
        ("3.3.1.2, Table VII", "roll_level"),
        ("3.3.1.3, Table VIII", "spiral_level"),
        ("3.3.1.4", "roll_spiral_level"),
    ] {
        let at = src.find(&format!("pub fn {func}(")).unwrap();
        let doc = &src[src[..at].rfind("\n\n").unwrap()..at];
        let cited = sect.split(", ").all(|p| doc.contains(p));
        assert!(cited, "{func} docs cite {sect}");
    }
}

/// T2358: the VS Code extension's MODE_REQUIREMENTS (results-tables.ts),
/// read from its source, is `requirement` for each named mode.
#[test]
fn extension_mode_requirements_match() {
    use volar_dyn::ModeName;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ts = std::fs::read_to_string(root.join("editors/vscode/src/panels/results-tables.ts"))
        .unwrap()
        .replace("\r\n", "\n");
    let start = ts
        .find("export const MODE_REQUIREMENTS")
        .expect("MODE_REQUIREMENTS");
    let body = &ts[start..start + ts[start..].find("\n};").unwrap()];
    let entries: Vec<(String, String)> = body
        .lines()
        .filter_map(|l| {
            let (k, v) = l.trim().split_once(": \"")?;
            Some((k.to_string(), v.strip_suffix("\",")?.to_string()))
        })
        .collect();
    let want: Vec<(String, String)> = [
        ("short_period", ModeName::ShortPeriod),
        ("phugoid", ModeName::Phugoid),
        ("dutch_roll", ModeName::DutchRoll),
        ("roll", ModeName::Roll),
        ("spiral", ModeName::Spiral),
        ("roll_spiral", ModeName::RollSpiral),
    ]
    .into_iter()
    .map(|(k, m)| (k.to_string(), volar_dyn::hq::requirement(m).to_string()))
    .collect();
    assert_eq!(entries, want);
}

/// T1612, Table VI's last footnote: with `omega^2 |phi/beta|` over 20 the
/// least damping times frequency rises by 0.014, 0.009 and 0.004 of what it
/// is over. Checked on both sides of every level's limit at 40, and at 20
/// and below nothing changes.
#[test]
fn a_large_roll_to_sideslip_ratio_raises_the_dutch_roll_product() {
    // zeta omega limits at omega^2 |phi/beta| = 40 for B and I.
    let (wn, ratio) = (2.0, 10.0);
    let level =
        |product: f64, ratio: f64| dutch_roll_ratio_level(product / wn, wn, ratio, C::B, K::I);
    let limits = [
        (0.15 + 0.014 * 20.0, L::One, L::Two),
        (0.05 + 0.009 * 20.0, L::Two, L::Three),
        (0.004 * 20.0, L::Three, L::Worse),
    ];
    for (limit, at, below) in limits {
        assert_eq!(level(limit + 1e-12, ratio), at, "{limit}");
        assert_eq!(level(limit - 1e-12, ratio), below, "{limit}");
        // The table's own limits judge the same modes one level or more
        // better, or as well, without the ratio.
        assert!(level(limit - 1e-12, 0.0) < below, "{limit}");
    }
    // At 20 and under, and through dutch_roll_level, nothing changes.
    for k in 0..200 {
        let product = 0.005 * f64::from(k);
        let table = dutch_roll_level(product / wn, wn, C::B, K::I);
        assert_eq!(level(product, 0.0), table, "{product}");
        assert_eq!(level(product, 5.0), table, "{product}");
        assert!(level(product, 5.0 + 1e-9) >= table, "{product}");
        // The limit grows without a jump from 20 on.
        assert_eq!(
            level(product + 1e-9, 5.0 + 1e-9),
            dutch_roll_level((product + 1e-9) / wn, wn, C::B, K::I),
            "{product}"
        );
    }
    // Category A's and C's Level 1 rise by the same amount.
    for (cat, class, zw) in [
        (C::A, K::IV, 0.35),
        (C::C, K::IIL, 0.10),
        (C::C, K::IIC, 0.15),
    ] {
        let limit = zw + 0.014 * 20.0;
        let level = |p: f64| dutch_roll_ratio_level(p / wn, wn, ratio, cat, class);
        assert_eq!(level(limit + 1e-12), L::One, "{cat:?} {class:?}");
        assert_eq!(level(limit - 1e-12), L::Two, "{cat:?} {class:?}");
    }
    // Class III's 0.7 of damping is enough whatever the product.
    let (wn, ratio) = (0.5, 1000.0);
    assert_eq!(dutch_roll_ratio_level(0.7, wn, ratio, C::B, K::III), L::One);
    assert_eq!(
        dutch_roll_ratio_level(0.7, wn, ratio, C::B, K::IIL),
        L::Worse
    );
}

/// T1612: the samples' Dutch rolls whose `omega^2 |phi/beta|` passes 20, and
/// the levels the raised limit gives them (Category B, Class II-L, and A,
/// IV) beside the table's.
#[test]
fn samples_over_twenty() {
    let mut text = String::new();
    let mut rolls = 0;
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let vee = inp.parval[ip::VEE];
            let modes = eigenmodes(&sysmat(&inp).unwrap().a, vee, inp.bref, inp.unitl).unwrap();
            for (m, i) in modes.iter().zip(mode_infos(&modes, vee)) {
                let dutch = i.name == volar_dyn::ModeName::DutchRoll;
                let ratio = volar_dyn::roll_sideslip_ratio(m, vee);
                assert_eq!(i.roll_sideslip, dutch.then_some(ratio), "{name} {}", s.run);
                if !dutch || m.value.im < 0.0 {
                    continue;
                }
                rolls += 1;
                let (z, w) = (i.damping_ratio, i.natural_frequency);
                for (cat, class) in [(C::B, K::IIL), (C::A, K::IV)] {
                    let got = mode_level(&i, cat, class);
                    assert_eq!(got, dutch_roll_ratio_level(z, w, ratio, cat, class));
                    if w * w * ratio <= 20.0 {
                        assert_eq!(got, dutch_roll_level(z, w, cat, class));
                    }
                }
                if w * w * ratio > 20.0 {
                    let both = |cat, class| {
                        (
                            dutch_roll_level(z, w, cat, class),
                            mode_level(&i, cat, class),
                        )
                    };
                    let (b, a) = (both(C::B, K::IIL), both(C::A, K::IV));
                    text += &format!(
                        "{name} {}: {:.1} {:.3} {b:?} {a:?}\n",
                        s.run,
                        w * w * ratio,
                        z * w
                    );
                }
            }
        }
    }
    assert_eq!(rolls, 39);
    // The product is well over the raised 0.15 + 0.014 * 8.6 = 0.27.
    assert_eq!(text, "suprad 5: 28.6 3.749 (One, One) (One, One)\n");
}
