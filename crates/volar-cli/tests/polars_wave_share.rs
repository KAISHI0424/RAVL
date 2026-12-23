//! T1428: `volar polars --json --wave-drag` gives each alpha's `cdw`, the
//! wave drag's share of CD at that state through the sweep's own polar
//! session (`PolarSession::wave_drag_share`). test.avl with test.polars
//! beside it, its run case untrimmed (elevator 5 degrees) at Mach 0.7,
//! with the Karman-Tsien rule and kappa 0.87:
//!
//! - unswept, each alpha's cdw is `volar solve --json`'s case cdw at that
//!   alpha bit for bit;
//! - with the side file's `swept` line, alpha 4's cdw is the library's
//!   swept session share bit for bit, and differs from the unswept one;
//! - no `cdw` key on the alphas without `--wave-drag`.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use volar_aero::polar::{PolarSession, WaveDrag};
use volar_testdata::{runs_dir, workspace_root};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-polars-share-{name}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["test.avl", "sd7037.dat"] {
        std::fs::copy(runs_dir().join(f), dir.join(f)).unwrap();
    }
    for f in ["test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(
            workspace_root().join("tests/data/polars").join(f),
            dir.join(f),
        )
        .unwrap();
    }
    let run = std::fs::read_to_string(workspace_root().join("tests/data/polars/test.run"))
        .unwrap()
        .replace("\r\n", "\n");
    let (trim, mach) = (
        " elevator     ->  Cm pitchmom =   0.00000",
        " Mach      =   0.00000",
    );
    assert!(run.contains(trim) && run.contains(mach));
    let run = run
        .replace(trim, " elevator     ->  elevator    =   5.00000")
        .replace(mach, " Mach      =   0.70000");
    std::fs::write(dir.join("test.run"), run).unwrap();
    dir
}

fn json(dir: &Path, args: &[&str]) -> serde_json::Value {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

const RULES: [&str; 4] = ["--karman-tsien", "--wave-drag", "0.87", "--json"];

fn polars_cdw(dir: &Path) -> Vec<f64> {
    let v = json(
        dir,
        &[&["polars", "test.avl", "--alpha", "2,4"][..], &RULES].concat(),
    );
    v["alphas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["cdw"].as_f64().unwrap())
        .collect()
}

#[test]
fn alphas_hold_the_share() {
    let dir = folder("plain");
    let got = polars_cdw(&dir);
    for (a, cdw) in ["2", "4"].iter().zip(&got) {
        let v = json(
            &dir,
            &[
                &["solve", "test.avl", "--polars", "test.polars", "--alpha", a][..],
                &RULES,
            ]
            .concat(),
        );
        let want = v["cases"][0]["cdw"].as_f64().unwrap();
        assert!(want > 0.0);
        assert_eq!(cdw.to_bits(), want.to_bits(), "alpha {a}");
    }
    let plain = json(
        &dir,
        &[
            "polars",
            "test.avl",
            "--alpha",
            "2,4",
            "--karman-tsien",
            "--json",
        ],
    );
    for a in plain["alphas"].as_array().unwrap() {
        assert!(a.get("cdw").is_none());
    }

    // The swept side file.
    let side = std::fs::read_to_string(dir.join("test.polars")).unwrap();
    std::fs::write(dir.join("test.polars"), format!("swept\n{side}")).unwrap();
    let swept = polars_cdw(&dir);
    assert_ne!(swept[1].to_bits(), got[1].to_bits());
    let case = volar_io::case::load(&dir.join("test.avl")).unwrap();
    let mesh = volar_geom::mesh::Mesh::from_avl(&case.avl, &dir, false).unwrap();
    let mut session = PolarSession::for_case(&case, &mesh, 0).unwrap().unwrap();
    assert!(session.sweep_cos.is_some());
    session.polars.karman_tsien = true;
    session.polars.wave_drag = Some(WaveDrag::new(&case.avl, &mesh, &dir, 0.87).unwrap());
    let point = volar_aero::operating_point(
        &case.run,
        &case.avl.header,
        mesh.n_controls,
        0,
        volar_aero::AxisOptions::default(),
    )
    .unwrap();
    assert_eq!(point.alpha.to_degrees().round(), 4.0);
    let prep =
        volar_aero::Prepared::new(&case.avl, &mesh, point.mach, point.xyz_ref, point.xyz_ref)
            .unwrap();
    let deldes = vec![0.0; case.avl.design_names().len()];
    let mut p = point.clone();
    p.alpha = 4f64.to_radians();
    let want = session
        .wave_drag_share(&prep, &case.avl, &mesh, &p, &deldes)
        .unwrap();
    assert_eq!(swept[1].to_bits(), want.to_bits());
    std::fs::remove_dir_all(dir).unwrap();
}
