//! T622: when an `AFILE` or `BFILE` file can't be read, the case loader's
//! warning names the `.avl` line, the path tried and the folder searched.
//!
//! Scenario files in `tests/data/missing-shape-files/`: a missing AFILE
//! (AVL falls back to its zero-camber airfoil), a missing BFILE (AVL drops
//! the body), names with spaces in a folder with a space (quoted and not),
//! and the same folder with files that are there. The operating system's
//! own message differs between systems, so the test reads it from the same
//! path; the rest of the text is exact.

use std::path::{Path, PathBuf};

use volar_io::avl::Warning;
use volar_io::case::load;
use volar_testdata::workspace_root;

/// The scenario folder, with the system's own separators (as the
/// messages print paths).
fn folder() -> PathBuf {
    workspace_root()
        .join("tests/data/missing-shape-files")
        .components()
        .collect()
}

/// What VOLAR says after the OS message for `name` in the `.avl` folder.
fn why(name: &str) -> String {
    let dir = folder();
    let path: PathBuf = dir.join(name).components().collect();
    let os = std::fs::read(&path).unwrap_err().to_string();
    let parent = path.parent().unwrap().display().to_string();
    format!("{os}; tried {}, in folder {parent}", path.display())
}

fn afile(name: &str, line: usize) -> Warning {
    Warning {
        line,
        message: format!(
            "airfoil file not found: {name} (can't read it: {}); AVL 3.52 uses its default \
             zero-camber airfoil",
            why(name)
        ),
    }
}

fn bfile(body: &str, name: &str, line: usize) -> Warning {
    Warning {
        line,
        message: format!(
            "body \"{body}\" dropped, as AVL 3.52 drops it: can't read {name}: {}",
            why(name)
        ),
    }
}

fn warnings(file: &str) -> Vec<Warning> {
    let case = load(&folder().join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
    case.avl.warnings
}

#[test]
fn missing_afile() {
    assert_eq!(warnings("m01_missing_afile.avl"), [afile("nofoil.dat", 12)]);
}

#[test]
fn missing_bfile() {
    let case = load(&folder().join("m02_missing_bfile.avl")).unwrap();
    assert_eq!(case.avl.warnings, [bfile("Pod", "nobody.dat", 19)]);
    // The body is dropped, as AVL drops it; the AFILE was found.
    assert!(case.avl.bodies.is_empty());
}

#[test]
fn names_with_spaces() {
    assert_eq!(
        warnings("m03_spaces.avl"),
        [
            afile("my foils/foil x.dat", 12),
            bfile("Pod", "my foils/body x.dat", 19),
        ]
    );
    // The same folder with files that are there: no warning, and the body
    // is kept.
    let case = load(&folder().join("m04_spaces_found.avl")).unwrap();
    assert_eq!(case.avl.warnings, []);
    assert_eq!(case.avl.bodies.len(), 1);
}

#[test]
fn every_warning_is_on_the_name_line() {
    for file in [
        "m01_missing_afile.avl",
        "m02_missing_bfile.avl",
        "m03_spaces.avl",
    ] {
        let text = std::fs::read_to_string(folder().join(file))
            .unwrap()
            .replace("\r\n", "\n");
        let lines: Vec<&str> = text.lines().collect();
        for w in warnings(file) {
            let keyword = lines[w.line - 2];
            assert!(keyword == "AFILE" || keyword == "BFILE", "{file}: {w:?}");
            assert!(
                w.message.contains(lines[w.line - 1].trim_matches('"')),
                "{file}: {w:?}"
            );
        }
    }
}

#[test]
fn relative_folder_and_absolute_names() {
    // A `.avl` path without a folder: the current folder is searched.
    let e = volar_io::text::read_shape_file(Path::new(""), "no-such-volar-file.dat").unwrap_err();
    let os = std::fs::read("no-such-volar-file.dat")
        .unwrap_err()
        .to_string();
    assert_eq!(
        e,
        format!("{os}; tried no-such-volar-file.dat, in the current folder")
    );
    // An absolute name is used as it is, and its own folder is named.
    let abs = folder().join("my foils").join("none.dat");
    let e =
        volar_io::text::read_shape_file(Path::new("elsewhere"), abs.to_str().unwrap()).unwrap_err();
    let os = std::fs::read(&abs).unwrap_err().to_string();
    assert_eq!(
        e,
        format!(
            "{os}; tried {}, in folder {}",
            abs.display(),
            folder().join("my foils").display()
        )
    );
    // A file that is there reads.
    assert!(volar_io::text::read_shape_file(&folder(), "my foils/pod.dat").is_ok());
}
