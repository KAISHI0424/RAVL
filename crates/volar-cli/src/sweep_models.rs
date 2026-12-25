//! `volar sweep FILE --models DIR` (T1552): every geometry of a sweep's
//! points as an `.avl` file AVL opens, with the airfoil and body files, the
//! mass file and the run file it needs, and an index of the points. A VOLAR
//! addition.

use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use volar_io::avl::{Airfoil, AvlFile};

use crate::fmt::formatted;

/// The index of the points: `model` (the file) and the parameters.
const INDEX: &str = "models.csv";

/// Writes the models of the sweep file at `path` into the folder `dir`:
/// `model-1.avl`, ... with `model-1.mass` and `model-1.run` (copies of the
/// sweep's, when they exist), the `AFILE` and `BFILE` files under their own
/// names, and [`INDEX`]. An existing file that would change is refused
/// unless `force`, before anything is written. A line on stderr counts the
/// models and points.
pub fn run(path: &Path, dir: &Path, force: bool) -> ExitCode {
    match write(path, dir, force) {
        Ok(line) => {
            eprintln!("volar sweep: {line}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("volar sweep: {message}");
            ExitCode::FAILURE
        }
    }
}

fn write(path: &Path, dir: &Path, force: bool) -> Result<String, String> {
    let mut models = volar_aero::sweep::sweep_models(path).map_err(|e| e.to_string())?;
    if !dir.is_dir() {
        return Err(format!("{} is not a folder", dir.display()));
    }
    let from = models.model.parent().unwrap_or(Path::new("")).to_path_buf();
    let mut out = shape_files(&mut models.files, &from);
    let companions: Vec<(&str, Vec<u8>)> = [("mass", &models.mass), ("run", &models.run)]
        .into_iter()
        .filter_map(|(ext, p)| std::fs::read(p).ok().map(|b| (ext, b)))
        .collect();
    for (k, file) in models.files.iter().enumerate() {
        out.push((name(k).into(), formatted(file, models.latin1)?));
        for (ext, bytes) in &companions {
            out.push((Path::new(&name(k)).with_extension(ext), bytes.clone()));
        }
    }
    let mut index = format!("model,{}\n", models.columns.join(","));
    for (row, &k) in models.rows.iter().zip(&models.model_of) {
        index.push_str(&name(k));
        for x in row {
            index.push_str(&format!(",{x}"));
        }
        index.push('\n');
    }
    out.push((INDEX.into(), index.into_bytes()));

    let changed: Vec<(PathBuf, Vec<u8>)> = out
        .into_iter()
        .map(|(p, bytes)| (dir.join(p), bytes))
        .filter(|(p, bytes)| std::fs::read(p).ok().as_ref() != Some(bytes))
        .collect();
    for (p, _) in &changed {
        if !force && std::fs::symlink_metadata(p).is_ok() {
            return Err(format!("{} exists; add --force to replace it", p.display()));
        }
    }
    for (p, bytes) in &changed {
        let parent = p.parent().unwrap_or(dir);
        std::fs::create_dir_all(parent)
            .and_then(|()| std::fs::write(p, bytes))
            .map_err(|e| format!("can't write {}: {e}", p.display()))?;
    }
    let count = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    Ok(format!(
        "{} for {} in {}",
        count(models.files.len(), "model"),
        count(models.rows.len(), "point"),
        dir.display()
    ))
}

/// `model-1.avl` for the first model.
fn name(k: usize) -> String {
    format!("model-{}.avl", k + 1)
}

/// The names of `file`'s airfoil and body files.
fn shape_names(file: &mut AvlFile) -> impl Iterator<Item = &mut String> {
    let sections = file
        .surfaces
        .iter_mut()
        .flat_map(|s| &mut s.sections)
        .filter_map(|s| match &mut s.airfoil.as_mut()?.shape {
            Airfoil::File(name) => Some(name),
            _ => None,
        });
    let bodies = file.bodies.iter_mut().flat_map(|b| &mut b.files);
    sections.chain(bodies.map(|f| &mut f.path))
}

/// Where a name points: into the `.avl` file's folder, out of it
/// (`../foil.dat`) or, absolute, anywhere.
#[derive(PartialEq)]
enum Place {
    Inside,
    Outside,
    Absolute,
}

fn place(name: &str) -> Place {
    let mut place = Place::Inside;
    for c in Path::new(name).components() {
        match c {
            Component::Prefix(_) | Component::RootDir => return Place::Absolute,
            Component::ParentDir => place = Place::Outside,
            Component::CurDir | Component::Normal(_) => {}
        }
    }
    place
}

/// The airfoil and body files `files` name, read from the folder `from`,
/// under the same names. A name that leaves the folder is changed, in
/// `files` too, to its last part, numbered when another file has it. An
/// absolute name stays and isn't copied. A file that can't be read isn't
/// named: the loader gave its section AVL's flat airfoil.
fn shape_files(files: &mut [AvlFile], from: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut names: Vec<String> = Vec::new();
    // Every geometry names the same files: a sweep changes numbers only.
    for name in files.iter_mut().take(1).flat_map(shape_names) {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
    let (inside, rest): (Vec<_>, Vec<_>) =
        names.into_iter().partition(|n| place(n) == Place::Inside);
    let mut used = inside.clone();
    let mut out = Vec::new();
    for name in inside {
        if let Ok(bytes) = std::fs::read(from.join(&name)) {
            out.push((name.into(), bytes));
        }
    }
    for name in rest.into_iter().filter(|n| place(n) == Place::Outside) {
        let Ok(bytes) = std::fs::read(from.join(&name)) else {
            continue;
        };
        let last = Path::new(&name).file_name().unwrap_or_default();
        let last = last.to_string_lossy().into_owned();
        let mut target = last.clone();
        let mut n = 2;
        while used.contains(&target) {
            target = format!("{n}-{last}");
            n += 1;
        }
        for old in files.iter_mut().flat_map(shape_names) {
            if *old == name {
                old.clone_from(&target);
            }
        }
        used.push(target.clone());
        out.push((target.into(), bytes));
    }
    out
}
