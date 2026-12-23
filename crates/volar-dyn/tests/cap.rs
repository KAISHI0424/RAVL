//! T869: control anticipation parameter (CAP) and load factor per angle of
//! attack from the short-period mode, on every straight-and-level sample
//! run case of the system dumps (the ones whose five modes are the
//! classical ones, T108). `n/alpha` is `CL_alpha / CL` from the state's
//! own totals and sensitivities ([`lift_and_slope`]); it is checked
//! against AVL's ST of run case 1 (`CLtot`, `CLa` in reference/outputs,
//! full precision) and CAP against `omega_sp^2 / (n/alpha)`. The values
//! are pinned in tests/data/handling/cap.txt (`VOLAR_UPDATE_SNAPSHOTS=1`).

mod common;

use common::inputs_of;
use volar_dyn::eigen::eigenmodes;
use volar_dyn::hq::{control_anticipation, lift_and_slope, load_factor_per_alpha};
use volar_dyn::names::{ModeName, mode_infos};
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::{GLIBC_MATH, SYS_CASES, outputs_dir, sys_dump, workspace_root};

/// The first number on the MRF line ending in `| <label>`.
fn mrf(text: &str, label: &str) -> f64 {
    let line = text
        .lines()
        .find(|l| l.split('|').nth(1).map(str::trim) == Some(label))
        .unwrap_or_else(|| panic!("{label}"));
    line.split_whitespace().next().unwrap().parse().unwrap()
}

#[test]
fn cap_and_n_alpha_of_the_level_cases() {
    let mut text = String::from("# sample run: CL CLa n/alpha omega_sp CAP\n");
    let (mut cases, mut st_checked) = (0, 0);
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            // Straight and level, as mode_names.rs counts it (T108).
            let level = s.state.beta.abs() < 1e-9
                && s.state.wrot.iter().all(|w| w.abs() < 1e-9)
                && s.state.parval[ip::PHI].abs() < 1e-9;
            if !level {
                continue;
            }
            let inp = inputs_of(&s.state);
            let vee = inp.parval[ip::VEE];
            let modes = eigenmodes(&sysmat(&inp).unwrap().a, vee, inp.bref, inp.unitl).unwrap();
            // The short period's undamped frequency: |lambda| of its
            // complex pair, or sqrt(lambda1 lambda2) of two real roots.
            let sp: Vec<_> = modes
                .iter()
                .zip(mode_infos(&modes, vee))
                .filter(|(_, i)| i.name == ModeName::ShortPeriod)
                .map(|(m, _)| m.value)
                .collect();
            assert_eq!(sp.len(), 2, "{name} {}", s.run);
            let w = if sp[0].im != 0.0 {
                sp[0].re.hypot(sp[0].im)
            } else {
                (sp[0].re * sp[1].re).sqrt()
            };
            let (cl, cl_a) = lift_and_slope(&inp);
            let n_alpha = load_factor_per_alpha(cl, cl_a);
            let cap = control_anticipation(w, n_alpha);
            assert!(
                (n_alpha - cl_a / cl).abs() <= 1e-12 * n_alpha.abs(),
                "{name}"
            );
            assert!((cap - w * w / n_alpha).abs() <= 1e-12 * cap.abs(), "{name}");
            assert!(cl > 0.0 && cl_a > 0.0 && cap > 0.0, "{name} {}", s.run);
            if s.run == 1 {
                let st = std::fs::read_to_string(outputs_dir().join(name).join("st-1.txt"))
                    .unwrap()
                    .replace("\r\n", "\n");
                let (avl_cl, avl_cla) = (mrf(&st, "CLtot"), mrf(&st, "z' force CL  : CLa, CLb"));
                assert!(
                    (cl - avl_cl).abs() <= 1e-10 * avl_cl,
                    "{name}: CL {cl} vs {avl_cl}"
                );
                assert!(
                    (cl_a - avl_cla).abs() <= 1e-6 * avl_cla,
                    "{name}: CLa {cl_a} vs {avl_cla}"
                );
                st_checked += 1;
            }
            text.push_str(&format!(
                "{name} {}: {cl:.10e} {cl_a:.10e} {n_alpha:.10e} {w:.10e} {cap:.10e}\n",
                s.run
            ));
            cases += 1;
        }
    }
    assert_eq!(cases, 33);
    assert!(st_checked >= 5, "{st_checked}");
    let path = workspace_root().join("tests/data/handling/cap.txt");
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
