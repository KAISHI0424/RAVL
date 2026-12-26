//! `volar mass <file.mass>`: print a mass file's summary as AVL's `MASS`
//! command prints it (`MASGET`, then `MASSHO`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The `.avl` file whose reference point (`Xref Yref Zref`) the summary
/// prints: `avl` if given, otherwise `<name>.avl` beside the mass file, as
/// AVL's `LOAD` pairs `<name>.avl` with `<name>.mass`.
pub fn avl_for(mass: &Path, avl: Option<&Path>) -> Option<PathBuf> {
    if let Some(a) = avl {
        return Some(a.to_path_buf());
    }
    // Standard input (`-`) has no name to pair.
    if crate::input::is_stdin(mass) {
        return None;
    }
    let beside = mass.with_extension("avl");
    beside.is_file().then_some(beside)
}

/// A number for JSON: `null` when it is not finite (JSON has no NaN).
fn number(v: f64) -> serde_json::Value {
    serde_json::Number::from_f64(v).map_or(serde_json::Value::Null, serde_json::Value::Number)
}

/// A unit quantity as `volar mass --json` lists it: the value, the name as
/// text and the name's bytes in the file (Latin-1 bytes for a file read as
/// Latin-1).
fn json_quantity(q: &volar_io::mass::Quantity, latin1: bool) -> serde_json::Value {
    let bytes = match volar_io::text::latin1_bytes(&q.unit).filter(|_| latin1) {
        Some(b) => b,
        None => q.unit.as_bytes().to_vec(),
    };
    serde_json::json!({"name": q.unit, "name_bytes": bytes, "value": number(q.value)})
}

/// What `volar mass --json` prints for a file that loads: one JSON object on
/// one line, keys in alphabetical order (schema in `docs/cli-json.md`).
/// `avl` is the `.avl` file that gave the reference point, if any.
pub fn json_report(
    name: &str,
    file: &volar_io::mass::MassFile,
    avl: Option<&str>,
    xyz_ref: [f64; 3],
) -> String {
    use serde_json::json;
    let q = |q: &volar_io::mass::Quantity| json_quantity(q, file.latin1);
    let (mass, cg, inertia) = match file.properties() {
        Some(p) => (p.mass, p.cg.map(number).to_vec(), p.inertia.map(number)),
        // Masses adding up to zero: AVL's CG and inertia are 0/0.
        None => (
            file.items.iter().fold(0.0, |s, i| s + i.mass) * file.mass_unit.value,
            vec![serde_json::Value::Null; 3],
            std::array::from_fn(|_| serde_json::Value::Null),
        ),
    };
    let [ixx, iyy, izz, ixy, ixz, iyz] = inertia;
    let d = file.derived_units();
    let v = json!({
        "avl": avl,
        "cg": cg,
        "derived_units": {
            "acceleration": q(&d.acceleration),
            "area": q(&d.area),
            "density": q(&d.density),
            "force": q(&d.force),
            "inertia": q(&d.inertia),
            "velocity": q(&d.velocity),
        },
        "file": name,
        "inertia": {"ixx": ixx, "iyy": iyy, "izz": izz, "ixy": ixy, "ixz": ixz, "iyz": iyz},
        "latin1": file.latin1,
        "mass": number(mass),
        "reference_point": xyz_ref.map(number).to_vec(),
        "status": "loaded",
        "units": {
            "density": q(&file.density),
            "gravity": q(&file.gravity),
            "length": q(&file.length_unit),
            "mass": q(&file.mass_unit),
            "time": q(&file.time_unit),
        },
        "warnings": file
            .warnings
            .iter()
            .map(|w| json!({"line": w.line, "message": w.message}))
            .collect::<Vec<_>>(),
    });
    format!("{v}\n")
}

/// What `volar mass --json` prints when the mass file or the `.avl` file
/// can't be used (exit code 1).
pub fn json_error(name: &str, message: &str) -> String {
    let v = serde_json::json!({"error": {"message": message}, "file": name, "status": "error"});
    format!("{v}\n")
}

/// The reference point of the `.avl` file at `path`, loaded as AVL loads it.
fn reference_point(path: &Path) -> Result<[f64; 3], String> {
    let name = path.display();
    let bytes = std::fs::read(path).map_err(|e| format!("can't read {name}: {e}"))?;
    let dir = path.parent().unwrap_or(Path::new(""));
    volar_geom::input::load_avl_bytes(&bytes, dir)
        .map(|f| f.header.xyz_ref)
        .map_err(|e| format!("{name}:{}:{}: error: {}", e.line, e.column, e.message))
}

/// The line AVL's start-up prints between the mass summary and the
/// apparent mass (avl.f, `LOAD`).
pub const APPARENT_RULE: &str =
    " - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -\n";

/// The rule and the "Apparent mass, inertia" block of the configuration
/// at `avl` with the mass file `mass` (its `Lunit` and air density), as
/// AVL prints them after loading both (T842).
fn apparent_block(avl: &Path, mass: &volar_io::mass::MassFile) -> Result<String, String> {
    let name = avl.display();
    let bytes = std::fs::read(avl).map_err(|e| format!("can't read {name}: {e}"))?;
    let dir = avl.parent().unwrap_or(Path::new(""));
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = volar_geom::input::load_avl_bytes(&bytes, dir)
        .map_err(|e| format!("{name}:{}:{}: error: {}", e.line, e.column, e.message))?;
    let mesh = volar_geom::mesh::Mesh::from_avl(&file, dir, latin1)
        .map_err(|e| format!("can't build the vortex lattice of {name}: {e}"))?;
    let a = volar_geom::apparent::apparent_mass(&mesh, mass.length_unit.value);
    Ok(format!(
        "{APPARENT_RULE}{}",
        mass.apparent_report(&a.mass, &a.inertia)
    ))
}

/// AVL's top-level `MSHO` (T1544): MASSHO about the `.avl` file's
/// reference point (`XYZREF0`), the dashed line, then APPSHO with the
/// apparent mass of `mesh` (APPGET's sums at LOAD), as the bytes AVL
/// prints (Latin-1 for a file read as Latin-1). The same text as
/// `volar mass --avl --apparent`.
pub fn msho_bytes(
    file: &volar_io::mass::MassFile,
    xyz_ref: [f64; 3],
    mesh: &volar_geom::mesh::Mesh,
) -> Vec<u8> {
    let a = volar_geom::apparent::apparent_mass(mesh, file.length_unit.value);
    msho_bytes_with(file, xyz_ref, &a)
}

/// [`msho_bytes`] with the apparent mass `a` (T2786: the one `APPGET` last
/// computed, which AVL's `LOAD` leaves).
pub fn msho_bytes_with(
    file: &volar_io::mass::MassFile,
    xyz_ref: [f64; 3],
    a: &volar_geom::apparent::ApparentMass,
) -> Vec<u8> {
    let text = format!(
        "{}{APPARENT_RULE}{}",
        file.report(xyz_ref),
        file.apparent_report(&a.mass, &a.inertia)
    );
    match volar_io::text::latin1_bytes(&text).filter(|_| file.latin1) {
        Some(b) => b,
        None => text.into_bytes(),
    }
}

/// [`msho_bytes`] without a mass file (T1545): AVL's internal defaults
/// (mass 1 at the origin, unit inertias with `+0` products, units `Munit`
/// and `Lunit`, so no converted lines) and no apparent mass (APPGET runs
/// only after a mass file is read).
pub fn msho_default_bytes(xyz_ref: [f64; 3]) -> Vec<u8> {
    let g = |v: f64| volar_io::fortran_fmt::fortran_g(v, 12, 4);
    let (one, zero) = (g(1.0), g(0.0));
    let xyz: String = xyz_ref.map(g).concat();
    let origin = [0.0; 3].map(g).concat();
    let unit_names = volar_io::mass::MassFile::default();
    let zeros = [[0.0; 3]; 3];
    format!(
        "\n Mass        = {one}  Munit\n\n Ref. x,y,z  = {xyz}  Lunit\n C.G. x,y,z  = {origin}  Lunit\n\n \
         Ixx -Ixy -Ixz   | {one}{zero}{zero}  |\n      Iyy -Iyz = | {:12}{one}{zero}  |  Munit-Lunit^2\n           \
         Izz   | {:24}{one}  |\n{APPARENT_RULE}{}",
        "",
        "",
        unit_names.apparent_report(&zeros, &zeros)
    )
    .into_bytes()
}

/// Run `volar mass`: the summary on stdout, the reader's warnings on stderr
/// (`<file>:<line>: warning: <message>`, as `volar check` prints them).
/// AVL prints unit names byte for byte, so the summary of a file read as
/// Latin-1 is written as Latin-1 bytes, with the Latin-1 note on stderr.
/// Without an `.avl` file the reference point is the origin, with a note on
/// stderr. With `apparent` (T842) the apparent mass and inertia of that
/// configuration follow the summary, as AVL's start-up prints them. A mass or `.avl` file that can't be read, or an `.avl` file AVL
/// would refuse, is an error (exit code 1).
///
/// With `json`, everything goes to standard output as one JSON object
/// ([`json_report`], [`json_error`]), and nothing to standard error.
pub fn run(path: &Path, avl: Option<&Path>, json: bool, apparent: bool) -> ExitCode {
    let name = path.display().to_string();
    let fail = |msg: String| {
        if json {
            print!("{}", json_error(&name, &msg));
        } else {
            eprintln!("volar mass: {msg}");
        }
        ExitCode::FAILURE
    };
    let file = match crate::input::read(path) {
        Ok(b) => volar_io::mass::parse_mass_bytes(&b),
        Err(e) => return fail(format!("can't read {name}: {e}")),
    };
    let avl_path = avl_for(path, avl);
    if apparent && avl_path.is_none() {
        return fail(if name == "-" {
            "--apparent needs the configuration: give --avl FILE (the mass file comes from \
             standard input)"
                .to_string()
        } else {
            format!(
                "--apparent needs the configuration: no {} beside {name}; give --avl FILE",
                path.with_extension("avl").display()
            )
        });
    }
    let xyz_ref = match &avl_path {
        Some(a) => match reference_point(a) {
            Ok(r) => r,
            Err(msg) => return fail(msg),
        },
        None => {
            if !json {
                eprintln!("{name}: note: no .avl file, so the reference point is 0 0 0");
            }
            [0.0; 3]
        }
    };
    if json {
        let avl_name = avl_path.map(|a| a.display().to_string());
        print!(
            "{}",
            json_report(&name, &file, avl_name.as_deref(), xyz_ref)
        );
        return ExitCode::SUCCESS;
    }
    for w in &file.warnings {
        eprintln!("{name}:{}: warning: {}", w.line, w.message);
    }
    if file.latin1 {
        eprintln!("{name}: note: {}", crate::check::LATIN1_NOTE);
    }
    let mut report = file.report(xyz_ref);
    // T842: with --apparent, AVL's start-up block after the summary
    // (avl.f LOAD: the dashed line, then APPSHO with APPGET's sums).
    if apparent {
        let Some(a) = &avl_path else {
            unreachable!("checked above");
        };
        match apparent_block(a, &file) {
            Ok(block) => report.push_str(&block),
            Err(msg) => return fail(msg),
        }
    }
    // A Latin-1 file's text has no character past U+00FF.
    let bytes = match volar_io::text::latin1_bytes(&report).filter(|_| file.latin1) {
        Some(b) => b,
        None => report.into_bytes(),
    };
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    if out.write_all(&bytes).and_then(|()| out.flush()).is_err() {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
