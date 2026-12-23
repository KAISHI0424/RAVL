//! T876: MIL-F-8785C levels: every limit gives the level on each side of
//! it (the limit itself and the next number past it), and the ratings of
//! the sample run cases are pinned in `tests/data/handling/levels.txt`
//! (`VOLAR_UPDATE_SNAPSHOTS=1` writes it again).

mod common;

use common::inputs_of;
use volar_dyn::eigen::eigenmodes;
use volar_dyn::hq::{
    AircraftClass as K, Category as C, Level as L, dutch_roll_level, mode_level, phugoid_level,
    roll_level, short_period_level, spiral_level,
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
    // T1991: docs/dynamics.md's levels table quotes the same words.
    let doc = std::fs::read_to_string(workspace_root().join("docs/dynamics.md"))
        .unwrap()
        .replace("\r\n", "\n");
    for (label, m) in [
        ("Short period", M::ShortPeriod),
        ("Phugoid", M::Phugoid),
        ("Dutch roll", M::DutchRoll),
        ("Roll", M::Roll),
        ("Spiral", M::Spiral),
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
    ]
    .into_iter()
    .map(|(k, m)| (k.to_string(), volar_dyn::hq::requirement(m).to_string()))
    .collect();
    assert_eq!(entries, want);
}
