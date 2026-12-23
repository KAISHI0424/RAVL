//! T2595: the `[output]` columns `Cl_std`, `Cl_stab`, `Cn_std` and `Cn_stab`
//! are the roll and yaw moments as AVL prints them: bit for bit `volar
//! solve --json`'s and `volar trim --json`'s `Cl`, `Cl'`, `Cn` and `Cn'`,
//! where the columns `Cl` and `Cn` stay about the geometry's axes; their
//! sensitivities are those of the values.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::Value;
use volar_aero::sweep::{PRINTED_MOMENTS, SweepFileTable, read_sweep_file_csv};
use volar_testdata::{runs_dir, workspace_root};

fn volar(dir: &Path, args: &[&str]) -> Vec<u8> {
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
    out.stdout
}

/// A folder with the sweepfile sample and plane.
fn folder(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("volar-printed-{tag}-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let data = workspace_root().join("tests/data/sweepfile");
    for f in ["sub.avl", "sub.run", "sub.dat"] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    for f in ["plane.avl", "plane.run"] {
        std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
    }
    d
}

const COLUMNS: &str = "\"Cl\", \"Cn\", \"Cl_std\", \"Cl_stab\", \"Cn_std\", \"Cn_stab\"";

fn sweep(dir: &Path, model: &str, params: &str, output: &str) -> SweepFileTable {
    std::fs::write(
        dir.join("s.toml"),
        format!(
            "[sweep]\nmodel = \"{model}\"\n{params}\n[output]\ncolumns = [{COLUMNS}]\n{output}"
        ),
    )
    .unwrap();
    let csv = String::from_utf8(volar(dir, &["sweep", "s.toml", "-q"])).unwrap();
    read_sweep_file_csv(&csv).unwrap()
}

/// `Cl`, `Cl'`, `Cn`, `Cn'` of a command's first case.
fn printed(dir: &Path, args: &[&str]) -> [f64; 4] {
    let v: Value = serde_json::from_slice(&volar(dir, args)).unwrap();
    let t = &v["cases"][0]["totals"];
    ["Cl", "Cl'", "Cn", "Cn'"].map(|k| t[k].as_f64().unwrap())
}

#[test]
fn the_columns_are_the_printed_moments() {
    let d = folder("solve");
    let param = |p: &str, v: &str| format!("[[parameter]]\npath = \"{p}\"\nvalues = [{v}]\n");
    // Set directly (sub), then trimmed (plane, case 1).
    for (model, command, betas) in [
        ("sub.avl", "solve", ["-4", "0", "5"]),
        ("plane.avl", "trim", ["-3", "0", "6"]),
    ] {
        let params = param("beta", &betas.join(", ")) + &param("rudder", "2.5");
        let table = sweep(&d, model, &params, "");
        assert_eq!(table.outputs[2..6], PRINTED_MOMENTS);
        assert_eq!(table.rows.len(), 3);
        for (row, beta) in table.rows.iter().zip(betas) {
            let v = row.result.as_ref().unwrap();
            let want = printed(
                &d,
                &[
                    command,
                    model,
                    "--case",
                    "1",
                    "--json",
                    &format!("--beta={beta}"),
                    "--control=rudder=2.5",
                ],
            );
            for (k, name) in PRINTED_MOMENTS.iter().enumerate() {
                assert_eq!(
                    v[2 + k].to_bits(),
                    want[k].to_bits(),
                    "{model} beta {beta} {name}: {} {}",
                    v[2 + k],
                    want[k]
                );
            }
            // The older columns, about x aft and z up.
            assert_eq!(v[0].to_bits(), (-v[2]).to_bits());
            assert_eq!(v[1].to_bits(), (-v[4]).to_bits());
            assert!(v[3] != v[2] && v[5] != v[4], "the axes differ: {v:?}");
        }
        let largest = |k: usize| {
            let of = |r: &volar_aero::sweep::SweepFileRow| r.result.as_ref().unwrap()[k].abs();
            table.rows.iter().map(of).fold(0.0, f64::max)
        };
        // (plane trims Cl' to zero.)
        assert!(largest(4) > 1e-4, "{model}: no yaw");
        assert!(command == "trim" || largest(3) > 1e-4, "{model}: no roll");
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// The `_stab` columns reach the roll and yaw targets.
#[test]
fn the_stability_axis_columns_reach_the_targets() {
    let d = folder("target");
    let table = sweep(
        &d,
        "plane.avl",
        "[[parameter]]\npath = \"Cl\"\nvalues = [0.002, -0.001]\n\
         [[parameter]]\npath = \"Cn\"\nvalues = [0.0005, 0, -0.003]\n\
         [[parameter]]\npath = \"CL\"\nvalues = [0.9]\n",
        "",
    );
    assert_eq!(table.rows.len(), 6);
    for row in &table.rows {
        let v = row.result.as_ref().unwrap();
        assert!((v[3] - row.values[0]).abs() < 1e-9, "{v:?}");
        assert!((v[5] - row.values[1]).abs() < 1e-9, "{v:?}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// The sensitivity columns are the central differences of the columns.
#[test]
fn their_sensitivities_are_differences_of_the_values() {
    let d = folder("sens");
    let path = "Horizontal tail.section2.chord";
    let avl = volar_io::avl::parse_avl(&std::fs::read_to_string(d.join("sub.avl")).unwrap());
    let x = volar_io::avl::model_value(&avl.unwrap(), path).unwrap();
    let h = 1e-4 * x.abs().max(1.0);
    let at = "[[parameter]]\npath = \"alpha\"\nvalues = [7]\n\
              [[parameter]]\npath = \"beta\"\nvalues = [5]\n";
    let table = sweep(
        &d,
        "sub.avl",
        at,
        &format!("sensitivities = [\"{path}\"]\n"),
    );
    assert_eq!(table.outputs[8], format!("d(Cl_std)/d({path})"));
    let got = &table.rows[0].result.as_ref().unwrap()[6..12];
    let sides = sweep(
        &d,
        "sub.avl",
        &format!(
            "{at}[[parameter]]\npath = \"{path}\"\nvalues = [{}, {}]\n",
            x - h,
            x + h
        ),
        "",
    );
    let side = |k: usize| sides.rows[k].result.as_ref().unwrap();
    let peak = got.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    assert!(peak > 1e-5, "{got:?}");
    for (k, got) in got.iter().enumerate() {
        let want = (side(1)[k] - side(0)[k]) / ((x + h) - (x - h));
        assert!((got - want).abs() <= 1e-9 * peak, "{k}: {got} {want}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// T2596: `volar grid --printed-moments`: the four columns are `volar
/// solve --json`'s moments at each state bit for bit, in the CSV and the
/// JSON; without them (and without the option) the table is today's, and
/// `--states` reads a table that has them.
#[test]
fn the_grid_prints_the_moments_too() {
    let d = folder("grid");
    let args = |more: &[&'static str]| {
        let mut a = vec!["grid", "sub.avl", "--vary", "beta=-4:5:3", "-q"];
        a.extend(more);
        a
    };
    let text = |a: &[&str]| String::from_utf8(volar(&d, a)).unwrap();
    let csv = text(&args(&["--printed-moments"]));
    let rows = volar_aero::sweep::read_table_csv(&csv).unwrap();
    assert_eq!(rows.len(), 3);
    let json: Value =
        serde_json::from_slice(&volar(&d, &args(&["--printed-moments", "--json"]))).unwrap();
    for ((row, j), beta) in rows
        .iter()
        .zip(json["rows"].as_array().unwrap())
        .zip(["-4", "0.5", "5"])
    {
        let m = row.printed_moments.unwrap();
        let want = printed(
            &d,
            &["solve", "sub.avl", "--json", &format!("--beta={beta}")],
        );
        assert!(want.iter().all(|x| x.abs() > 1e-6), "{want:?}");
        for (k, name) in PRINTED_MOMENTS.iter().enumerate() {
            assert_eq!(m[k].to_bits(), want[k].to_bits(), "beta {beta} {name}");
            let x = j["printed_moments"][name].as_f64().unwrap();
            assert_eq!(x.to_bits(), want[k].to_bits(), "beta {beta} {name}");
        }
        // The older columns, about x aft and z up.
        let v = row.result.as_ref().unwrap();
        assert_eq!((v[3], v[5]), (-m[0], -m[2]));
    }
    // Dropping the four columns gives the table without the option.
    let dropped: String = csv
        .lines()
        .map(|l| {
            let mut f: Vec<&str> = l.split(',').collect();
            let n = f.len();
            f.drain(n - 5..n - 1);
            f.join(",") + "\n"
        })
        .collect();
    let plain = text(&args(&[]));
    assert_eq!(dropped, plain);
    let mut without = json.clone();
    for r in without["rows"].as_array_mut().unwrap() {
        r.as_object_mut().unwrap().remove("printed_moments");
    }
    let plain_json: Value = serde_json::from_slice(&volar(&d, &args(&["--json"]))).unwrap();
    assert_eq!(without, plain_json);
    // With the derivatives, and read back by --states.
    let both = text(&args(&["--derivatives", "--printed-moments"]));
    std::fs::write(d.join("t.csv"), &both).unwrap();
    let again = ["grid", "sub.avl", "--states", "t.csv", "-q"];
    assert_eq!(text(&again), plain);
    let mut all = again.to_vec();
    all.extend(["--derivatives", "--printed-moments"]);
    assert_eq!(text(&all), both);
    let _ = std::fs::remove_dir_all(&d);
}
