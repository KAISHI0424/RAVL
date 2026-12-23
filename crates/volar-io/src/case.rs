//! Loading a whole case as AVL does at start-up (`avl.f`, task T060): the
//! `.avl` file, then the `.mass` and `.run` files beside it.
//!
//! AVL reads the configuration first and stops there if it can't use it.
//! It then names the mass and run-case files after the `.avl` file
//! ([`companion_path`]): everything up to the first `.`, then `mass` or
//! `run` (`b737.avl` gives `b737.mass` and `b737.run`; a name without a
//! `.` gets `.mass` and `.run` added).
//!
//! - A `.mass` file that can't be opened leaves AVL's internal mass
//!   defaults (`MASINI`): [`Case::mass`] is `None`.
//! - A `.run` file that can't be opened, or that has a read error, leaves
//!   AVL's default run cases (`RUNINI`): [`RunFile::Missing`] and
//!   [`RunFile::ReadError`]. A blank value or run-case index makes AVL stop
//!   with a Fortran runtime error: [`LoadError::RunCrash`].
//!
//! AFILE and BFILE names are read relative to the `.avl` file's folder
//! ([`crate::avl::parse_avl_bytes_in_checking`]).

use std::path::{Path, PathBuf};

use crate::avl::{AvlFile, parse_avl_bytes_in_checking};
use crate::lexer::LexError;
use crate::mass::{MassFile, read_mass_file};
use crate::run::names::RunNames;
use crate::run::read::{RunGetError, RunGetReport, RunTables, read_run_bytes};

/// What became of the `.run` file.
#[derive(Debug, Clone, PartialEq)]
pub enum RunFile {
    /// It could not be opened (AVL: "Run case file ... open error"); AVL
    /// sets up its default run cases.
    Missing,
    /// It was read to the end. `tables` holds what `RUNGET` left in AVL's
    /// arrays (starting from zero arrays, as at AVL's start-up); `report`
    /// holds its messages.
    Read {
        tables: RunTables,
        report: RunGetReport,
    },
    /// A value that is not a number ended it (AVL: "Run case file ... read
    /// error on line ..."): `NRUN` is 0 and AVL sets up its default run
    /// cases. `report.error` says where.
    ReadError {
        tables: RunTables,
        report: RunGetReport,
    },
}

/// A loaded case: the configuration and the files AVL reads beside it.
#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    /// The `.avl` file, as given.
    pub avl_path: PathBuf,
    /// The configuration.
    pub avl: AvlFile,
    /// The mass file AVL tries ([`companion_path`] with `mass`).
    pub mass_path: PathBuf,
    /// The mass file, or `None` when it can't be opened (AVL's internal
    /// mass defaults).
    pub mass: Option<MassFile>,
    /// The run-case file AVL tries ([`companion_path`] with `run`).
    pub run_path: PathBuf,
    /// The run-case file.
    pub run: RunFile,
}

/// Why a case could not be loaded: AVL stops (or has no configuration)
/// here too.
#[derive(Debug, Clone, PartialEq)]
pub enum LoadError {
    /// The `.avl` file could not be read.
    Open { path: PathBuf, message: String },
    /// The `.avl` file has an error AVL stops on.
    Avl { path: PathBuf, error: LexError },
    /// A blank value or run-case index in the `.run` file: AVL stops with
    /// "Fortran runtime error: End of file". `line` is 1-based.
    RunCrash { path: PathBuf, line: usize },
}

impl RunFile {
    /// `RUNGET`'s report, when the file was read (to its end or to an
    /// error).
    pub fn report(&self) -> Option<&RunGetReport> {
        match self {
            RunFile::Missing => None,
            RunFile::Read { report, .. } | RunFile::ReadError { report, .. } => Some(report),
        }
    }
}

impl Case {
    /// The `.run` file's warnings (T621) as `volar check` prints a file's
    /// warnings (T649): `<run file>:<line>: warning: <message>`, in line
    /// order; none without a `.run` file.
    pub fn run_warnings(&self) -> Vec<String> {
        self.run
            .report()
            .map(|r| {
                r.warnings
                    .iter()
                    .map(|w| {
                        format!(
                            "{}:{}: warning: {}",
                            self.run_path.display(),
                            w.line,
                            w.message()
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Open { path, message } => {
                write!(f, "{}: {message}", path.display())
            }
            LoadError::Avl { path, error } => write!(f, "{}: {error}", path.display()),
            LoadError::RunCrash { path, line } => write!(
                f,
                "{}: line {line}: a blank value or run-case index; AVL 3.52 stops with \
                 \"Fortran runtime error: End of file\"",
                path.display()
            ),
        }
    }
}

impl std::error::Error for LoadError {}

/// The name AVL gives the mass (`ext` = `mass`) or run-case (`run`) file
/// of the configuration file `avl`: up to and including the first `.` of
/// the file name, then `ext`; `.ext` added to a name without a `.`.
///
/// AVL looks for the first `.` in the whole name as typed
/// (`INDEX(FILDEF,'.')`), so a `.` in a folder name, or a leading `./`,
/// would cut the name there (`./b737.avl` gives `.mass`). VOLAR looks only
/// in the file name, which gives AVL's name whenever the folders have no
/// `.` in them, and the file beside the `.avl` file otherwise.
// Ported from AVL 3.52 avl.f: AVL (KDOT = INDEX(FILDEF,'.'); FMSDEF, FRNDEF)
pub fn companion_path(avl: &Path, ext: &str) -> PathBuf {
    let name = avl
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let new = match name.find('.') {
        Some(k) => format!("{}{ext}", &name[..=k]),
        None => format!("{}.{ext}", name.trim_end_matches(' ')),
    };
    avl.with_file_name(new)
}

/// Load a case as AVL does at start-up: the `.avl` file at `path` (with
/// its airfoil and body files), then its `.mass` and `.run` files
/// ([`companion_path`]).
// Ported from AVL 3.52 avl.f: AVL (start-up: INPUT, MASGET, RUNGET)
pub fn load(path: &Path) -> Result<Case, LoadError> {
    load_with(
        path,
        &companion_path(path, "mass"),
        &companion_path(path, "run"),
    )
}

/// [`load`] with the mass and run files at `mass_path` and `run_path`
/// instead of the [`companion_path`]s (AVL's `MSET`/`LOAD` of other
/// files after start-up read the same way). Files that can't be opened
/// are treated as at start-up: no mass file, [`RunFile::Missing`].
///
/// # Errors
/// As [`load`].
pub fn load_with(path: &Path, mass_path: &Path, run_path: &Path) -> Result<Case, LoadError> {
    let bytes = std::fs::read(path).map_err(|e| LoadError::Open {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    let dir = path.parent().unwrap_or(Path::new(""));
    let avl =
        parse_avl_bytes_in_checking(&bytes, dir, |_| Ok(())).map_err(|error| LoadError::Avl {
            path: path.to_path_buf(),
            error,
        })?;

    let mass = read_mass_file(mass_path).ok();

    let run = match std::fs::read(run_path) {
        Err(_) => RunFile::Missing,
        Ok(bytes) => {
            // AVL matches the .run file's bytes against the .avl file's
            // (T233).
            let names = avl.control_name_bytes();
            let mut tables = RunTables::zeroed(names.len());
            let report = read_run_bytes(&bytes, &RunNames::new(&names), &mut tables);
            match report.error {
                None => RunFile::Read { tables, report },
                Some(RunGetError::ReadError { .. }) => RunFile::ReadError { tables, report },
                Some(RunGetError::AvlCrash { line }) => {
                    return Err(LoadError::RunCrash {
                        path: run_path.to_path_buf(),
                        line,
                    });
                }
            }
        }
    };
    Ok(Case {
        avl_path: path.to_path_buf(),
        avl,
        mass_path: mass_path.to_path_buf(),
        mass,
        run_path: run_path.to_path_buf(),
        run,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A fresh empty folder under the system's temporary folder.
    fn temp_dir(tag: &str) -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!(
            "volar-case-{tag}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const AVL: &str = "Test plane\n0.1\n0 0 0.0\n2.0 0.5 4.0\n0.1 0 0\n\
        SURFACE\nWing\n4 1.0 4 1.0\n\
        SECTION\n0 0 0 0.5 0\nAFILE\nfoil.dat\nCONTROL\nflap 1.0 0.7 0 0 0 1\n\
        SECTION\n0 2 0 0.5 0\n\
        BODY\nFuse\n10 1.0\nBFILE\nfuse.dat\n";
    const FOIL: &str = "foil\n1 0\n0.5 0.05\n0 0\n0.5 -0.05\n1 0\n";
    const FUSE: &str = "fuse\n1 0\n0.5 0.1\n0 0\n0.5 -0.1\n1 0\n";
    const MASS: &str = "Lunit = 0.5 m\nMunit = 2 kg\n1.0 0.1 0 0\n";
    const RUN: &str = " ---------------------------------------------\n \
        Run case  1:  cruise\n\n alpha        ->  CL          =  0.5\n \
        flap         ->  flap        =  2.0\n Mach  =  0.3\n";

    fn write(dir: &Path, files: &[(&str, &str)]) {
        for (name, text) in files {
            std::fs::write(dir.join(name), text).unwrap();
        }
    }

    #[test]
    fn companion_names_follow_avl() {
        let p = |s: &str, e: &str| companion_path(Path::new(s), e);
        assert_eq!(p("b737.avl", "mass"), PathBuf::from("b737.mass"));
        assert_eq!(p("b737.avl", "run"), PathBuf::from("b737.run"));
        assert_eq!(p("runs/b737.avl", "run"), PathBuf::from("runs/b737.run"));
        // The first `.` of the file name, as AVL's INDEX.
        assert_eq!(p("my.plane.avl", "mass"), PathBuf::from("my.mass"));
        assert_eq!(p("plane.", "run"), PathBuf::from("plane.run"));
        // No `.`: the extension is added after one.
        assert_eq!(p("plane", "mass"), PathBuf::from("plane.mass"));
        assert_eq!(p("dir/plane", "run"), PathBuf::from("dir/plane.run"));
        // A `.` in a folder name does not count (AVL's would).
        assert_eq!(
            p("v1.2/plane.avl", "mass"),
            PathBuf::from("v1.2/plane.mass")
        );
        assert_eq!(p("./b737.avl", "run"), PathBuf::from("./b737.run"));
        // A hidden-file style name: the first `.` is the first byte.
        assert_eq!(p(".avl", "run"), PathBuf::from(".run"));
    }

    #[test]
    fn loads_all_three_files_and_shape_files_beside_the_avl_file() {
        let d = temp_dir("all");
        write(
            &d,
            &[
                ("plane.avl", AVL),
                ("foil.dat", FOIL),
                ("fuse.dat", FUSE),
                ("plane.mass", MASS),
                ("plane.run", RUN),
            ],
        );
        let case = load(&d.join("plane.avl")).unwrap();
        assert_eq!(case.avl.header.title, "Test plane");
        assert_eq!(case.avl.header.mach, 0.1);
        // The AFILE and BFILE were found and read from the .avl folder.
        assert!(case.avl.warnings.is_empty(), "{:?}", case.avl.warnings);
        assert_eq!(case.avl.bodies.len(), 1);
        assert_eq!(case.mass_path, d.join("plane.mass"));
        let mass = case.mass.as_ref().unwrap();
        assert_eq!(mass.length_unit.value, 0.5);
        assert_eq!(mass.items.len(), 1);
        assert_eq!(case.run_path, d.join("plane.run"));
        let RunFile::Read { tables, report } = &case.run else {
            panic!("{:?}", case.run);
        };
        assert!(report.messages.is_empty(), "{:?}", report.messages);
        assert_eq!(tables.nrun, 1);
        assert_eq!(tables.titles[0].as_deref(), Some("cruise"));
        // alpha -> CL = 0.5, the control's own constraint, and Mach.
        use crate::run::tables::{Constraint, ICTOT, IVTOT, Parameter, Variable};
        let iv = Variable::Alpha.index();
        assert_eq!(tables.icon[0][iv - 1], Constraint::Cl.index());
        assert_eq!(tables.conval[0][Constraint::Cl.index() - 1], 0.5);
        assert_eq!(tables.icon[0][IVTOT], ICTOT + 1);
        assert_eq!(tables.conval[0][ICTOT], 2.0);
        assert_eq!(tables.parval[0][Parameter::Mach.index() - 1], 0.3);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn missing_mass_and_run_files_leave_avls_defaults() {
        let d = temp_dir("missing");
        write(
            &d,
            &[("plane.avl", AVL), ("foil.dat", FOIL), ("fuse.dat", FUSE)],
        );
        let case = load(&d.join("plane.avl")).unwrap();
        assert_eq!(case.mass, None);
        assert_eq!(case.run, RunFile::Missing);
        // A folder where the file should be can't be opened either.
        std::fs::create_dir(d.join("plane.run")).unwrap();
        assert_eq!(load(&d.join("plane.avl")).unwrap().run, RunFile::Missing);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_missing_shape_file_is_a_warning_as_in_avl() {
        let d = temp_dir("noshape");
        write(&d, &[("plane.avl", AVL), ("fuse.dat", FUSE)]);
        let case = load(&d.join("plane.avl")).unwrap();
        // AVL falls back to zero camber for the section.
        assert_eq!(case.avl.surfaces[0].sections[0].airfoil, None);
        assert_eq!(case.avl.warnings.len(), 1, "{:?}", case.avl.warnings);
        assert_eq!(case.avl.warnings[0].line, 12);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn run_read_error_and_crash() {
        let d = temp_dir("runerr");
        write(
            &d,
            &[
                ("plane.avl", AVL),
                ("foil.dat", FOIL),
                ("fuse.dat", FUSE),
                ("plane.run", " Run case  1:  a\n alpha -> alpha = x\n"),
            ],
        );
        let case = load(&d.join("plane.avl")).unwrap();
        let RunFile::ReadError { tables, report } = &case.run else {
            panic!("{:?}", case.run);
        };
        assert_eq!(tables.nrun, 0);
        assert_eq!(
            report.error,
            Some(RunGetError::ReadError {
                line: 2,
                text: "alpha -> alpha = x".into()
            })
        );
        write(
            &d,
            &[("plane.run", " Run case  1:  a\n alpha -> alpha = \n")],
        );
        let e = load(&d.join("plane.avl")).unwrap_err();
        assert_eq!(
            e,
            LoadError::RunCrash {
                path: d.join("plane.run"),
                line: 2
            }
        );
        assert_eq!(
            e.to_string(),
            format!(
                "{}: line 2: a blank value or run-case index; AVL 3.52 stops with \
                 \"Fortran runtime error: End of file\"",
                d.join("plane.run").display()
            )
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn unknown_run_names_are_reported_not_fatal() {
        let d = temp_dir("names");
        write(
            &d,
            &[
                ("plane.avl", AVL),
                ("foil.dat", FOIL),
                ("fuse.dat", FUSE),
                (
                    "plane.run",
                    " Run case  1:  a\n elevator -> elevator = 1\n Mach = 0.2\n",
                ),
            ],
        );
        let case = load(&d.join("plane.avl")).unwrap();
        let RunFile::Read { report, tables } = &case.run else {
            panic!("{:?}", case.run);
        };
        assert_eq!(
            report.messages,
            [" Ignoring unrecognized variable: elevator"]
        );
        assert_eq!(tables.nrun, 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_bad_or_missing_avl_file_stops() {
        let d = temp_dir("bad");
        let e = load(&d.join("none.avl")).unwrap_err();
        assert!(matches!(e, LoadError::Open { .. }), "{e:?}");
        write(&d, &[("bad.avl", "t\nx\n")]);
        let e = load(&d.join("bad.avl")).unwrap_err();
        let LoadError::Avl { path, error } = &e else {
            panic!("{e:?}");
        };
        assert_eq!(path, &d.join("bad.avl"));
        assert_eq!(error.line, 2);
        assert!(e.to_string().starts_with(&format!("{}: ", path.display())));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
