//! T1118: `volar loads --polars FILE --couples` adds one `couple` line per
//! strip with its section pitching moment (quarter-chord point, the
//! moment in the force columns), after every other load.
//!
//! - test.avl (`tests/data/polars/test.run`, trimmed for Cm 0 with the
//!   polars, both halves meshed; 36 of its 41 strips have polars): the couples' moments plus the forces'
//!   moments about the reference point equal `volar solve --polars
//!   --json`'s Cl, Cm, Cn times Sref and Bref or Cref (geometry axes: x
//!   and z reversed) to 1e-12 of the largest term, while the forces'
//!   moments alone miss Cm by the couples' share.
//! - testcdcl-section (direct, `tests/data/polars/section.run`, y
//!   symmetry plane: only the real half is written): twice the half's
//!   pitching moment with the couples equals Cm Sref Cref to 1e-12 of the
//!   largest term (acceptance adjusted: Cl and Cn of a half model are not
//!   the half's moments, so only Cm is compared there).
//! - Without `--couples` the CSV is the same as before byte for byte (the
//!   `--couples` CSV starts with it), `--q` scales the couples bit for bit,
//!   `--json` names the kind, and `--couples` without `--polars` is a
//!   usage error (exit code 2).

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_aero::loads::{Load, read_csv};
use volar_testdata::{runs_dir, workspace_root};

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-loads-couples-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in ["test.avl", "sd7037.dat", "testcdcl-section.avl"] {
        std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
    }
    let data = workspace_root().join("tests/data/polars");
    std::fs::copy(data.join("section.run"), d.join("testcdcl-section.run")).unwrap();
    for f in [
        "test.run",
        "test.polars",
        "section.polars",
        "root.csv",
        "tip.csv",
    ] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    d
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = volar(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        text(&out.stderr)
    );
    text(&out.stdout)
}

/// The moment of `loads` about `about`, split into the forces' part and
/// the couples' part, and the largest single term's magnitude.
fn moments(loads: &[Load], about: [f64; 3]) -> ([f64; 3], [f64; 3], f64) {
    let (mut forces, mut couples, mut peak) = ([0.0; 3], [0.0; 3], 0.0_f64);
    for l in loads {
        let (p, g) = match l {
            Load::Surface(e) => (e.point, e.force),
            Load::Viscous(v) => (v.point, v.force),
            Load::Body(b) => (b.point, b.force),
            Load::Couple(c) => {
                let m = [c.moment.x, c.moment.y, c.moment.z];
                for k in 0..3 {
                    couples[k] += m[k];
                    peak = peak.max(m[k].abs());
                }
                continue;
            }
        };
        let r = [p.x - about[0], p.y - about[1], p.z - about[2]];
        let m = [
            r[1] * g.z - r[2] * g.y,
            r[2] * g.x - r[0] * g.z,
            r[0] * g.y - r[1] * g.x,
        ];
        for k in 0..3 {
            forces[k] += m[k];
            peak = peak.max(m[k].abs());
        }
    }
    (forces, couples, peak)
}

/// `volar solve --json` with `args`: Cl, Cm, Cn, the reference point,
/// Sref, Cref and Bref.
fn solved(dir: &Path, args: &[&str]) -> ([f64; 3], [f64; 3], [f64; 3]) {
    let out = ok(dir, &[&["solve", "--json", "-q"][..], args].concat());
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let case = &v["cases"][0];
    let t = |k: &str| case["totals"][k].as_f64().unwrap();
    let r = |k: &str| case["reference"][k].as_f64().unwrap();
    let xyz: Vec<f64> = case["reference"]["xyz"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect();
    (
        [t("Cl"), t("Cm"), t("Cn")],
        [xyz[0], xyz[1], xyz[2]],
        [r("Sref"), r("Cref"), r("Bref")],
    )
}

#[test]
fn couples_close_the_moment_balance() {
    let d = scratch("trim");
    let polar = ["test.avl", "--polars", "test.polars"];
    let with = ok(&d, &[&["loads", "--couples"][..], &polar].concat());
    let plain = ok(&d, &[&["loads"][..], &polar].concat());
    assert!(with.starts_with(&plain), "the plain CSV comes first");
    let loads = read_csv(&with).unwrap();
    let couples: Vec<_> = loads
        .iter()
        .filter_map(|l| match l {
            Load::Couple(c) => Some(*c),
            _ => None,
        })
        .collect();
    // One per strip whose sections have polars (the wing and stabilizer,
    // both halves: 36 of the 41 strips; the fin has none), in strip order.
    let mesh_strips = read_csv(&plain)
        .unwrap()
        .iter()
        .filter_map(|l| match l {
            Load::Surface(e) => Some(e.strip),
            _ => None,
        })
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    assert_eq!(mesh_strips, 41);
    assert_eq!(couples.len(), 36);
    assert!(couples.windows(2).all(|w| w[0].strip < w[1].strip));
    assert!(couples.iter().all(|c| c.moment.y != 0.0));
    let (coef, about, [sref, cref, bref]) = solved(&d, &polar);
    let want = [
        -coef[0] * sref * bref,
        coef[1] * sref * cref,
        -coef[2] * sref * bref,
    ];
    let (forces, cm, peak) = moments(&loads, about);
    for k in 0..3 {
        let got = forces[k] + cm[k];
        assert!(
            (got - want[k]).abs() <= 1e-12 * peak,
            "{k}: {got:e} against {:e} (peak {peak:e})",
            want[k]
        );
    }
    // Without the couples the pitching moment misses their share.
    assert!((forces[1] - want[1]).abs() > 1e-3 * peak, "{forces:?}");
}

#[test]
fn half_model_pitching_moment() {
    let d = scratch("direct");
    let polar = ["testcdcl-section.avl", "--polars", "section.polars"];
    let with = ok(&d, &[&["loads", "--couples"][..], &polar].concat());
    let loads = read_csv(&with).unwrap();
    let n = loads
        .iter()
        .filter(|l| matches!(l, Load::Couple(_)))
        .count();
    assert_eq!(n, 10);
    let (coef, about, [sref, cref, _]) = solved(&d, &polar);
    let (forces, cm, peak) = moments(&loads, about);
    let want = coef[1] * sref * cref;
    let got = 2.0 * (forces[1] + cm[1]);
    assert!(
        (got - want).abs() <= 2e-12 * peak,
        "{got:e} against {want:e}"
    );
    assert!((2.0 * forces[1] - want).abs() > 1e-3 * peak);
}

#[test]
fn q_json_and_usage() {
    let d = scratch("q");
    let polar = ["test.avl", "--polars", "test.polars", "--couples"];
    let one = read_csv(&ok(&d, &[&["loads"][..], &polar].concat())).unwrap();
    let q = read_csv(&ok(&d, &[&["loads", "--q", "250"][..], &polar].concat())).unwrap();
    let mut seen = 0;
    for (a, b) in one.iter().zip(&q) {
        if let (Load::Couple(a), Load::Couple(b)) = (a, b) {
            seen += 1;
            assert_eq!(a.point, b.point);
            assert_eq!(b.moment.x, 250.0 * a.moment.x);
            assert_eq!(b.moment.y, 250.0 * a.moment.y);
            assert_eq!(b.moment.z, 250.0 * a.moment.z);
        }
    }
    assert_eq!(seen, 36);

    let json: serde_json::Value =
        serde_json::from_str(&ok(&d, &[&["loads", "--json"][..], &polar].concat())).unwrap();
    let loads = json["loads"].as_array().unwrap();
    let couples: Vec<_> = loads.iter().filter(|l| l["kind"] == "couple").collect();
    assert_eq!(couples.len(), 36);
    assert!(couples.iter().all(|c| c["vortex"].is_null()));
    assert_eq!(loads.last().unwrap()["kind"], "couple");

    let out = volar(&d, &["loads", "test.avl", "--couples"]);
    assert_eq!(out.status.code(), Some(2), "{}", text(&out.stderr));
    assert!(
        text(&out.stderr).contains("--polars"),
        "{}",
        text(&out.stderr)
    );
}

/// T1300: the library's loads (`PolarSession::loads_with_couples`, through
/// `Prepared::loads_with_polar_moments`, the loop the CLI calls) at the
/// state the case trims to with the polars equal the CLI's `--couples`
/// CSV read back bit for bit, couples included; the kinds keep their
/// order (surface, viscous, body), couples last.
#[test]
fn library_loads_equal_the_cli_csv() {
    use volar_aero::exec::{AxisOptions, Prepared, TRIM_ITERATIONS, TrimOptions, case_constraints};
    use volar_aero::polar::{PolarSession, trim_case_with_polars_clamps};
    use volar_geom::mesh::Mesh;
    let d = scratch("library");
    // The case's own side file (`NAME.polars`), as `PolarSession::for_case`
    // finds it.
    std::fs::copy(d.join("section.polars"), d.join("testcdcl-section.polars")).unwrap();
    for (avl, side) in [
        ("test.avl", "test.polars"),
        ("testcdcl-section.avl", "section.polars"),
    ] {
        let csv = ok(
            &d,
            &["loads", avl, "--polars", side, "--couples", "--quiet"],
        );
        let cli = read_csv(&csv).unwrap();
        let case = volar_io::case::load(&d.join(avl)).unwrap();
        let mesh = Mesh::from_avl(&case.avl, &d, false).unwrap();
        let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
        let x = run.xyz_ref;
        let prep = Prepared::new(&case.avl, &mesh, run.mach, x, x).unwrap();
        let (trimmed, _) = trim_case_with_polars_clamps(
            &prep,
            &case,
            &mesh,
            0,
            AxisOptions::default(),
            TrimOptions::default(),
            &[],
            TRIM_ITERATIONS,
        )
        .unwrap();
        let session = PolarSession::for_case(&case, &mesh, 0).unwrap().unwrap();
        let lib = session
            .loads_with_couples(&prep, &mesh, &trimmed.point, &[])
            .unwrap();
        assert_eq!(lib.len(), cli.len(), "{avl}");
        for (k, (a, b)) in lib.iter().zip(&cli).enumerate() {
            assert_eq!(a, b, "{avl}: load {k}");
        }
        let kind = |l: &Load| match l {
            Load::Surface(_) => 0,
            Load::Viscous(_) => 1,
            Load::Body(_) => 2,
            Load::Couple(_) => 3,
        };
        let kinds: Vec<u8> = lib.iter().map(kind).collect();
        assert!(kinds.windows(2).all(|w| w[0] <= w[1]), "{avl}: {kinds:?}");
        assert!(kinds.contains(&3), "{avl}: couples written");
    }
}
