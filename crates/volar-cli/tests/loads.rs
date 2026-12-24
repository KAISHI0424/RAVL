//! T994: `volar loads FILE [--case N] [--q PA] [-o FILE]` writes every
//! load of a run case's solved (or trimmed) state as
//! `volar_aero::loads::write_csv` does.
//!
//! - vanilla cases 1 and 3, plane and bd (trimmed by EXEC from a fresh
//!   session; bd with body loads) and test (direct): the file equals `write_csv` of
//!   `Prepared::loads` of the same state built in this process, byte for
//!   byte, so its numbers are the library's bit for bit; vanilla's header
//!   and line count are pinned.
//! - `--q` multiplies each force (`q * f`, bit for bit) and keeps the
//!   points; `--q 0` gives zero forces.
//! - `-o FILE` writes the same text into a file, refuses an existing one
//!   without `--force`, and replaces it with `--force`.
//! - A negative, NaN or infinite `--q` is clap's error with
//!   `ScaleError`'s message (exit code 2); a case past the last is an
//!   error (exit code 1).

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use volar_aero::loads::{CSV_HEADER, Load, read_csv, write_csv};
use volar_aero::{
    AxisOptions, OperatingPoint, Prepared, Session, TRIM_ITERATIONS, case_constraints, exec,
    operating_point,
};
use volar_geom::mesh::Mesh;
use volar_testdata::runs_dir;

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

/// `volar` with `args`: exit code 0, nothing on stderr, stdout.
fn stdout(dir: &Path, args: &[&str]) -> String {
    let out = volar(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        text(&out.stderr)
    );
    assert_eq!(text(&out.stderr), "", "{args:?}");
    text(&out.stdout)
}

/// Every load of run case `case` of `name`, solved directly or trimmed by
/// EXEC from a fresh session, from `Prepared::loads` in this process.
fn in_process(dir: &Path, name: &str, case: usize) -> Vec<Load> {
    let path = dir.join(format!("{name}.avl"));
    let c = volar_io::case::load(&path).unwrap();
    let file = &c.avl;
    let bytes = std::fs::read(&path).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let mesh = Mesh::from_avl(file, dir, latin1).unwrap();
    let deldes = vec![0.0; mesh.n_designs];
    let axes = AxisOptions::default();
    let n = file.control_names().len();
    let point: OperatingPoint = match operating_point(&c.run, &file.header, n, case - 1, axes) {
        Ok(point) => point,
        Err(volar_aero::DirectError::Trimmed { .. }) => {
            let rc = case_constraints(&c.run, &file.header, n, case - 1).unwrap();
            let start = Session::new().start(&rc, n);
            exec(
                file,
                &mesh,
                &rc.icon,
                &rc.conval,
                &start,
                &deldes,
                TRIM_ITERATIONS,
                axes,
                rc.xyz_ref,
            )
            .unwrap()
            .point
        }
        Err(e) => panic!("{name}: {e}"),
    };
    Prepared::new(file, &mesh, point.mach, point.xyz_ref, point.xyz_ref)
        .unwrap()
        .loads(&mesh, &point, &deldes)
        .unwrap()
}

/// Each force of `loads` times `q`.
fn times(loads: &[Load], q: f64) -> Vec<Load> {
    let k = |v: volar_geom::Vec3| volar_geom::Vec3::new(q * v.x, q * v.y, q * v.z);
    loads
        .iter()
        .map(|l| match *l {
            Load::Surface(mut e) => {
                e.force = k(e.force);
                Load::Surface(e)
            }
            Load::Viscous(mut v) => {
                v.force = k(v.force);
                Load::Viscous(v)
            }
            Load::Body(mut b) => {
                b.force = k(b.force);
                Load::Body(b)
            }
            Load::Couple(mut c) => {
                c.moment = k(c.moment);
                Load::Couple(c)
            }
        })
        .collect()
}

fn kinds(loads: &[Load]) -> [usize; 3] {
    let mut n = [0; 3];
    for l in loads {
        n[match l {
            Load::Surface(_) => 0,
            Load::Viscous(_) => 1,
            Load::Body(_) => 2,
            Load::Couple(_) => panic!("no couples without --couples"),
        }] += 1;
    }
    n
}

#[test]
fn the_file_is_the_librarys_loads_bit_for_bit() {
    let dir = runs_dir();
    for (name, case) in [
        ("vanilla", 1),
        ("vanilla", 3),
        ("plane", 1),
        ("bd", 1),
        ("test", 1),
    ] {
        let lib = in_process(&dir, name, case);
        let c = case.to_string();
        let out = stdout(&dir, &["loads", &format!("{name}.avl"), "--case", &c]);
        assert_eq!(out, write_csv(&lib), "{name} case {case}");
        assert_eq!(read_csv(&out).unwrap(), lib, "{name} case {case}");
        if case == 1 && name == "vanilla" {
            // --case 1 is the default.
            assert_eq!(stdout(&dir, &["loads", &format!("{name}.avl")]), out);
        }
        let forces_nonzero = lib.iter().any(|l| match l {
            Load::Surface(e) => e.force.z != 0.0,
            _ => false,
        });
        assert!(forces_nonzero, "{name} case {case}");
        if name == "bd" {
            assert!(kinds(&lib)[2] > 0, "bd has body loads");
            assert!(out.contains("\nbody,"));
        }
    }
}

#[test]
fn vanillas_header_and_line_count() {
    let dir = runs_dir();
    let out = stdout(&dir, &["loads", "vanilla.avl"]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], CSV_HEADER);
    assert_eq!(
        lines[0],
        "kind,surface_or_body,strip_or_segment,vortex,x,y,z,fx,fy,fz"
    );
    let path = dir.join("vanilla.avl");
    let c = volar_io::case::load(&path).unwrap();
    let mesh = Mesh::from_avl(&c.avl, &dir, false).unwrap();
    // One line per vortex, no viscous strips, no bodies, plus the header.
    assert_eq!(lines.len(), mesh.vortices.len() + 1);
    assert_eq!(lines.len(), LINES_VANILLA);
    assert!(lines[1..].iter().all(|l| l.starts_with("surface,")));
    assert!(out.ends_with('\n'));
}

const LINES_VANILLA: usize = 295;

#[test]
fn q_multiplies_every_force() {
    let dir = runs_dir();
    let lib = in_process(&dir, "plane", 1);
    for (arg, q) in [("1000", 1000.0), ("0.5", 0.5), ("0", 0.0), ("1", 1.0)] {
        let out = stdout(&dir, &["loads", "plane.avl", "--q", arg]);
        assert_eq!(out, write_csv(&times(&lib, q)), "--q {arg}");
    }
    let zero = read_csv(&stdout(&dir, &["loads", "plane.avl", "--q", "0"])).unwrap();
    for (a, b) in zero.iter().zip(&lib) {
        let (fa, pa, pb) = match (a, b) {
            (Load::Surface(a), Load::Surface(b)) => (a.force, a.point, b.point),
            (Load::Viscous(a), Load::Viscous(b)) => (a.force, a.point, b.point),
            (Load::Body(a), Load::Body(b)) => (a.force, a.point, b.point),
            _ => panic!("kinds differ"),
        };
        assert_eq!(pa, pb);
        assert_eq!([fa.x.abs(), fa.y.abs(), fa.z.abs()], [0.0; 3]);
    }
}

#[test]
fn output_file_and_force() {
    let dir = runs_dir();
    let out = std::env::temp_dir().join(format!("volar-loads-{}.csv", volar_testdata::test_id()));
    let _ = std::fs::remove_file(&out);
    let o = out.to_str().unwrap();
    let expected = stdout(&dir, &["loads", "test.avl"]);
    assert_eq!(stdout(&dir, &["loads", "test.avl", "-o", o]), "");
    assert_eq!(std::fs::read_to_string(&out).unwrap(), expected);
    let again = volar(&dir, &["loads", "test.avl", "--output", o]);
    assert_eq!(again.status.code(), Some(1));
    assert_eq!(
        text(&again.stderr),
        format!("volar loads: {o} exists; add --force to replace it\n")
    );
    std::fs::write(&out, "old").unwrap();
    assert_eq!(stdout(&dir, &["loads", "test.avl", "-o", o, "--force"]), "");
    assert_eq!(std::fs::read_to_string(&out).unwrap(), expected);
    std::fs::remove_file(&out).unwrap();
}

#[test]
fn a_bad_q_or_case_is_refused() {
    let dir = runs_dir();
    for (arg, shown) in [
        ("-1", "-1"),
        ("-0.5", "-0.5"),
        ("NaN", "NaN"),
        ("inf", "inf"),
    ] {
        let out = volar(&dir, &["loads", "test.avl", "--q", arg]);
        assert_eq!(out.status.code(), Some(2), "--q {arg}");
        assert_eq!(text(&out.stdout), "");
        let err = text(&out.stderr);
        assert!(
            err.starts_with(&format!(
                "error: invalid value '{arg}' for '--q <PA>': dynamic pressure {shown} is not a \
                 finite number of zero or more\n"
            )),
            "{err}"
        );
    }
    let out = volar(&dir, &["loads", "test.avl", "--q", "lots"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        text(&out.stderr)
            .starts_with("error: invalid value 'lots' for '--q <PA>': \"lots\" is not a number\n")
    );
    let out = volar(&dir, &["loads", "test.avl", "--case", "0"]);
    assert_eq!(out.status.code(), Some(2));
    let out = volar(&dir, &["loads", "test.avl", "--case", "9"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert!(
        text(&out.stderr).starts_with("volar loads: "),
        "{}",
        text(&out.stderr)
    );
}
