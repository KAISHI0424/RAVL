//! Helpers shared by the tests that solve a run case at the state AVL
//! printed in the header of its FT or ST output.
#![allow(dead_code)]

use volar_aero::{
    AxisOptions, OperatingPoint, Solution, SolveError, TotalForceValues, references,
    session_body_reference, solve_with_body_setup,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::case::{Case, RunFile, load};
use volar_io::run::tables::Parameter;
use volar_testdata::{MrfFile, runs_dir, workspace_root};

pub const DTR: f64 = std::f64::consts::PI / 180.0;

/// A sample's files and its lattice.
pub fn load_case(name: &str) -> (Case, Mesh) {
    let dir = runs_dir();
    let path = dir.join(format!("{name}.avl"));
    let case = load(&path).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let latin1 = volar_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(&case.avl, &dir, latin1).unwrap_or_else(|e| panic!("{name}: {e}"));
    (case, mesh)
}

/// The state an FT or ST output of run case `ir` (from 0) was written
/// at, from its header lines: the angles, the rates (printed with the
/// standard axes' signs), the Mach number, the reference point and the
/// deflections. `CDo` is not printed, so it comes from the run case.
pub fn printed_point(case: &Case, out: &MrfFile, ir: usize, what: &str) -> OperatingPoint {
    let s = |k: &str| out.scalar(k).unwrap_or_else(|| panic!("{what}: no {k}"));
    let refs = references(&case.avl.header);
    let dir = AxisOptions::default().dir();
    assert!(
        out.text.iter().any(|l| l.contains("Standard axis")),
        "{what}: AVL's default axes"
    );
    OperatingPoint {
        alpha: s("Alpha") * DTR,
        beta: s("Beta") * DTR,
        wrot: Vec3::new(
            dir * s("pb/2V") * 2.0 / refs.bref,
            s("qc/2V") * 2.0 / refs.cref,
            dir * s("rb/2V") * 2.0 / refs.bref,
        ),
        delcon: out.controls.iter().map(|c| c.1).collect(),
        mach: s("Mach"),
        xyz_ref: [s("Xref"), s("Yref"), s("Zref")],
        cdref: match &case.run {
            RunFile::Read { tables, .. } => tables.parval[ir][Parameter::Cd0 as usize],
            _ => case.avl.header.cdp_used(),
        },
    }
}

/// The solve of run case `ir` (from 0) at `p`: as the reference session
/// made it (`session` true: the bodies keep the setup of the session's
/// first case, see `volar_aero::body_setup_reference`), or as a fresh run
/// of that case alone.
pub fn solved(
    case: &Case,
    mesh: &Mesh,
    p: &OperatingPoint,
    ir: usize,
    session: bool,
) -> Result<Solution, SolveError> {
    let body_ref = if session {
        session_body_reference(&case.run, &case.avl.header, ir).expect("the run case exists")
    } else {
        p.xyz_ref
    };
    solve_with_body_setup(&case.avl, mesh, p, &vec![0.0; mesh.n_designs], body_ref)
}

/// The numbers of an FT output (and of the head of an ST output) by the
/// name they have in the file: the
/// first [`N_STATE`] describe the state, the rest are results.
pub const FT_NAMES: [&str; 30] = [
    "Sref", "Cref", "Bref", "Xref", "Yref", "Zref", "Alpha", "pb/2V", "p'b/2V", "Beta", "qc/2V",
    "Mach", "rb/2V", "r'b/2V", "CXtot", "Cltot", "Cl'tot", "CYtot", "Cmtot", "CZtot", "Cntot",
    "Cn'tot", "CLtot", "CDtot", "CDvis", "CDind", "CLff", "CDff", "CYff", "e",
];
pub const N_STATE: usize = 14;

/// What the `FT` output prints for a solution, in [`FT_NAMES`] order.
pub fn ft_values(case: &Case, p: &OperatingPoint, s: &Solution) -> [f64; 30] {
    let refs = references(&case.avl.header);
    let dir = AxisOptions::default().dir();
    let (ca, sa) = (p.alpha.cos(), p.alpha.sin());
    let w = p.wrot;
    let (cf, cm) = (s.totals.loads.cf, s.totals.loads.cm);
    let ff = s.far_field.value;
    [
        refs.sref,
        refs.cref,
        refs.bref,
        p.xyz_ref[0],
        p.xyz_ref[1],
        p.xyz_ref[2],
        p.alpha / DTR,
        dir * w.x * refs.bref / 2.0,
        dir * (w.x * ca + w.z * sa) * refs.bref / 2.0,
        p.beta / DTR,
        w.y * refs.cref / 2.0,
        p.mach,
        dir * w.z * refs.bref / 2.0,
        dir * (w.z * ca - w.x * sa) * refs.bref / 2.0,
        dir * cf.x,
        dir * cm.x,
        dir * (cm.x * ca + cm.z * sa),
        cf.y,
        cm.y,
        dir * cf.z,
        dir * cm.z,
        dir * (cm.z * ca - cm.x * sa),
        s.totals.loads.cl,
        s.totals.loads.cd,
        s.totals.cdv,
        s.totals.loads.cd - s.totals.cdv,
        ff.cl,
        ff.cd,
        ff.cy,
        ff.spanef,
    ]
}

pub fn printed(ft: &MrfFile, what: &str) -> [f64; 30] {
    FT_NAMES.map(|k| ft.scalar(k).unwrap_or_else(|| panic!("{what}: no {k}")))
}

/// The untrimmed reference cases of `tests/data/untrimmed-cases.txt`
/// (T089): (sample, run case from 1).
pub fn untrimmed_cases() -> Vec<(String, usize)> {
    let list =
        std::fs::read_to_string(workspace_root().join("tests/data/untrimmed-cases.txt")).unwrap();
    list.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (head, _) = l.split_once(':').unwrap();
            let (name, ir) = head.split_once(' ').unwrap();
            (name.to_string(), ir.parse().unwrap())
        })
        .collect()
}

/// The total-forces numbers of an FT or ST MRF file, as OUTTOT prints them.
pub fn mrf_values(ft: &MrfFile, what: &str) -> TotalForceValues {
    let s = |k: &str| ft.scalar(k).unwrap_or_else(|| panic!("{what}: no {k}"));
    TotalForceValues {
        alpha: s("Alpha"),
        pb2v: s("pb/2V"),
        pb2v_s: s("p'b/2V"),
        beta: s("Beta"),
        qc2v: s("qc/2V"),
        mach: s("Mach"),
        rb2v: s("rb/2V"),
        rb2v_s: s("r'b/2V"),
        cx: s("CXtot"),
        cl_roll: s("Cltot"),
        cl_roll_s: s("Cl'tot"),
        cy: s("CYtot"),
        cm: s("Cmtot"),
        cz: s("CZtot"),
        cn: s("Cntot"),
        cn_s: s("Cn'tot"),
        cl: s("CLtot"),
        cd: s("CDtot"),
        cdv: s("CDvis"),
        cdi: s("CDind"),
        clff: s("CLff"),
        cdff: s("CDff"),
        cyff: s("CYff"),
        e: s("e"),
    }
}

/// (name, value) pairs as borrowed slices.
pub fn as_refs(list: &[(String, f64)]) -> Vec<(&str, f64)> {
    list.iter().map(|(n, v)| (n.as_str(), *v)).collect()
}

/// A line with each printed negative zero (`-0.00000` and the like)
/// turned into a positive one.
pub fn unsigned_zeros(line: &str) -> String {
    ["-0.0000000", "-0.000000", "-0.00000", "-0.0000", "-0.000"]
        .iter()
        .fold(line.to_string(), |l, z| {
            let plus = format!(" {}", &z[1..]);
            l.split(z)
                .enumerate()
                .map(|(i, part)| {
                    // Only a whole field: the zero must not go on with a digit.
                    if i > 0 && part.starts_with(|c: char| c.is_ascii_digit()) {
                        format!("{z}{part}")
                    } else if i > 0 {
                        format!("{plus}{part}")
                    } else {
                        part.to_string()
                    }
                })
                .collect()
        })
}

/// The configuration and run-case titles of a main-session MRF file
/// (`reference/outputs/<name>/<file>`) as written, leading blanks and
/// padding kept (the MRF parser trims its text lines).
pub fn mrf_titles(name: &str, file: &str) -> (String, String) {
    let raw =
        std::fs::read_to_string(workspace_root().join(format!("reference/outputs/{name}/{file}")))
            .unwrap()
            .replace("\r\n", "\n");
    let raw: Vec<&str> = raw.lines().collect();
    let axis = raw
        .iter()
        .position(|l| l.starts_with("Standard axis"))
        .unwrap_or_else(|| panic!("{name}/{file}: no axis line"));
    (raw[3].to_string(), raw[axis + 1].to_string())
}

/// Compares VOLAR's MRF file with AVL's line for line: everything but the
/// `ES23.15` numbers byte for byte, each number to `tol` of the largest on
/// its line (at least 1). Returns the worst error.
pub fn compare_mrf(what: &str, mine: &str, avl: &str, tol: f64) -> f64 {
    let got: Vec<&str> = mine.lines().collect();
    let want: Vec<&str> = avl.lines().collect();
    assert_eq!(got.len(), want.len(), "{what}");
    let mut worst = 0.0f64;
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        let at = format!("{what}: line {}", i + 1);
        // Numbers are ES23.15 fields at fixed places; everything else must
        // match byte for byte.
        let numbers = |l: &str| -> Vec<(usize, f64)> {
            l.match_indices('E')
                .filter_map(|(k, _)| {
                    let start = k.checked_sub(19)?;
                    l.get(start..k + 4)?.trim().parse().ok().map(|v| (start, v))
                })
                .collect()
        };
        let (gn, wn) = (numbers(g), numbers(w));
        assert_eq!(
            gn.iter().map(|x| x.0).collect::<Vec<_>>(),
            wn.iter().map(|x| x.0).collect::<Vec<_>>(),
            "{at}: {g:?} vs {w:?}"
        );
        let mask = |l: &str, n: &[(usize, f64)]| {
            let mut b = l.as_bytes().to_vec();
            for (start, _) in n {
                b[*start..start + 23].fill(b'#');
            }
            String::from_utf8(b).unwrap()
        };
        assert_eq!(mask(g, &gn), mask(w, &wn), "{at}");
        let peak = wn.iter().fold(1.0f64, |m, x| m.max(x.1.abs()));
        for ((_, a), (_, b)) in gn.iter().zip(&wn) {
            let err = (a - b).abs() / peak;
            assert!(err <= tol, "{at}: {a:e} vs {b:e} ({err:e})");
            worst = worst.max(err);
        }
    }
    worst
}

/// Asserts a listing check's `(lines, lines equal byte for byte)` count.
///
/// The number of lines is pinned on every system. How many of them VOLAR's
/// own text prints byte for byte like AVL's (the same rounded last digit,
/// the same sign of a printed zero) depends on the math library, and AVL's
/// reference outputs were made with glibc, so that count is pinned only
/// there (`volar_testdata::GLIBC_MATH`, Kaishi's exact-match rule of
/// 2026-12-07); elsewhere it is printed. Every line that differs is still
/// checked by the caller on every system.
pub fn assert_lines_covered(what: &str, got: (usize, usize), want: (usize, usize)) {
    assert_eq!(got.0, want.0, "{what}: lines");
    assert_glibc_count(what, got.1, want.1);
}

/// Asserts a count that depends on how the math library rounds (lines or
/// fields equal to AVL's byte for byte) with glibc only; prints it elsewhere.
pub fn assert_glibc_count(what: &str, got: usize, want: usize) {
    if volar_testdata::GLIBC_MATH {
        assert_eq!(got, want, "{what}");
    } else {
        eprintln!("{what}: {got} (glibc: {want})");
    }
}

/// Where a listing test reads AVL's outputs: run case 1 of a sample
/// (`<cmd>-1.txt`), the sideslipped state of T390 (`<cmd>-s.txt`), or run
/// case 2 (T727, `<cmd>-2.txt`).
#[derive(Clone, Copy, Debug)]
pub struct Source<'a> {
    pub name: &'a str,
    pub sideslip: bool,
    pub second: bool,
}

impl<'a> Source<'a> {
    pub fn first(name: &'a str) -> Self {
        Source {
            name,
            sideslip: false,
            second: false,
        }
    }

    pub fn sideslipped(name: &'a str) -> Self {
        Source {
            name,
            sideslip: true,
            second: false,
        }
    }

    /// Run case 2 of `name` (T727).
    pub fn second_case(name: &'a str) -> Self {
        Source {
            name,
            sideslip: false,
            second: true,
        }
    }

    /// The run case's index (from 0) in the sample's run file.
    pub fn run_index(&self) -> usize {
        usize::from(self.second)
    }

    /// AVL's output of `command`, line ends as written on Linux.
    pub fn output(&self, format: volar_testdata::CommandFormat, command: &str) -> String {
        let out = if self.sideslip {
            volar_testdata::sideslip_output(self.name, format, command)
        } else if self.second {
            volar_testdata::case2_output(self.name, format, command)
        } else {
            volar_testdata::command_output(self.name, format, command)
        };
        out.unwrap_or_else(|e| panic!("{self:?} {command}: {e:?}"))
            .replace("\r\n", "\n")
    }

    /// The ST output whose header gives the state.
    pub fn st(&self) -> MrfFile {
        if self.sideslip || self.second {
            volar_testdata::parse_mrf(&self.output(volar_testdata::CommandFormat::Mrf, "st"))
                .unwrap()
        } else {
            volar_testdata::reference_case(self.name).unwrap().stability[0].clone()
        }
    }

    /// The file-name tag: `1`, `s` or `2`.
    pub fn tag(&self) -> &'static str {
        if self.sideslip {
            "s"
        } else if self.second {
            "2"
        } else {
            "1"
        }
    }

    /// `name` for run case 1, `name -s` for the sideslipped state, `name
    /// -2` for run case 2.
    pub fn label(&self) -> String {
        if self.sideslip || self.second {
            format!("{} -{}", self.name, self.tag())
        } else {
            self.name.to_string()
        }
    }
}

/// Whether `message` is one `EXEC` can print (or VOLAR's singular system).
pub fn known_trim_message(message: &str, n_variables: usize) -> bool {
    const LIMITS: [&str; 5] = [
        " Cannot trim.  Alpha too large.  a =",
        " Cannot trim.  Beta too large.  b =",
        " Cannot trim.  Roll rate too large.  pb/2V =",
        " Cannot trim.  Pitch rate too large.  qc/2V =",
        " Cannot trim.  Yaw rate too large.  rb/2V =",
    ];
    if let Some(head) = LIMITS.iter().find(|h| message.starts_with(*h)) {
        // AVL's list-directed value follows.
        return message[head.len()..].trim().parse::<f64>().is_ok();
    }
    if message == " Trim convergence failed" {
        return true;
    }
    message
        .strip_prefix(" matrix is singular: zero pivot in column ")
        .and_then(|c| c.parse::<usize>().ok())
        .is_some_and(|c| (1..=n_variables).contains(&c))
}

/// The lines of a listing from its "Vortex Lattice Output" line on, up to
/// the next OPER menu (or the end), trailing blank lines dropped.
pub fn st_block<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = lines
        .skip_while(|l| *l != " Vortex Lattice Output -- Total Forces")
        .take_while(|l| !l.starts_with(" Operation of run case"))
        .map(str::to_string)
        .collect();
    while out.last().is_some_and(|l| l.trim().is_empty()) {
        out.pop();
    }
    out
}

/// Each listing an AVL session log printed to the screen (after its
/// file-name prompt), as [`st_block`] cuts it.
pub fn logged_st(log: &str) -> Vec<Vec<String>> {
    let lines: Vec<&str> = log.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.starts_with("Enter filename, or <return> for screen output"))
        .map(|(i, _)| st_block(lines[i + 1..].iter().copied()))
        .collect()
}

/// One unit in the last printed digit of `x` (`0.1234` or `0.123E-04`).
pub fn last_digit(x: &str) -> f64 {
    let (mantissa, exp) = match x.split_once(['E', 'e']) {
        Some((m, e)) => (m, e.parse::<i32>().unwrap()),
        None => (x, 0),
    };
    let decimals = mantissa.split_once('.').map_or(0, |(_, d)| d.len());
    10f64.powi(exp - i32::try_from(decimals).unwrap())
}

/// Relative difference allowed between full-precision numbers (15
/// digits after the point) in [`compare_replay`] and [`compare_file`].
pub const FULL_PRECISION_REL: f64 = 1e-12;

/// Relative difference allowed between full-precision numbers in the
/// files of a whole reference session replayed through OPER
/// ([`compare_file_rel`] in `oper_reference.rs`): its derivative MRF
/// blocks of bd, sub and suprad differ by 1.1e-12 to 1.8e-12 (Kaishi
/// approved 1e-10 for this replay on 2026-12-11, task T973).
pub const SESSION_REPLAY_REL: f64 = 1e-10;

/// An OPER replay's text against AVL's log from its first `AVL   c>`
/// prompt: the same lines, apart from numbers that are round-off on both
/// sides (below 1e-9), or off glibc one unit in the last printed digit,
/// or full-precision numbers within [`FULL_PRECISION_REL`],
/// and the text ends where AVL's next `AVL   c>` prompt begins. Returns
/// how many numbers differ.
pub fn compare_replay(log: &[u8], text: &[u8]) -> usize {
    let mark = b" AVL   c>  ";
    let start = log.windows(mark.len()).position(|w| w == mark).unwrap() + mark.len();
    let avl = String::from_utf8_lossy(&log[start..]).to_string();
    let ours = String::from_utf8(text.to_vec()).unwrap();
    let avl_lines: Vec<&str> = avl.lines().collect();
    let our_lines: Vec<&str> = ours.lines().collect();
    let noise = compare_line_pairs(&avl_lines, &our_lines, FULL_PRECISION_REL);
    // VOLAR's text ends at the blank line that leaves OPER.
    assert_eq!(
        our_lines.len() + 1,
        avl_lines
            .iter()
            .position(|l| l.starts_with(" AVL   c>"))
            .map_or(0, |p| p + 1),
        "line count"
    );
    noise
}

/// A file VOLAR wrote against AVL's: the same lines, apart from numbers as
/// [`compare_replay`] allows. Returns how many numbers differ.
pub fn compare_file(avl: &[u8], ours: &[u8]) -> usize {
    compare_file_rel(avl, ours, FULL_PRECISION_REL)
}

/// [`compare_file`] with `rel` in place of [`FULL_PRECISION_REL`] for
/// full-precision numbers.
pub fn compare_file_rel(avl: &[u8], ours: &[u8], rel: f64) -> usize {
    let avl = String::from_utf8_lossy(avl).to_string();
    let ours = String::from_utf8(ours.to_vec()).unwrap();
    let avl_lines: Vec<&str> = avl.lines().collect();
    let our_lines: Vec<&str> = ours.lines().collect();
    assert_eq!(our_lines.len(), avl_lines.len(), "line count");
    assert_eq!(ours.ends_with('\n'), avl.ends_with('\n'), "last newline");
    compare_line_pairs(&avl_lines, &our_lines, rel)
}

fn compare_line_pairs(avl_lines: &[&str], our_lines: &[&str], rel: f64) -> usize {
    let mut noise = 0;
    for (k, (a, o)) in avl_lines.iter().zip(our_lines).enumerate() {
        if a == o {
            continue;
        }
        // Equal but for numbers that are round-off on both sides.
        // Numbers may follow `=` with no blank (`=-0.11337E-35`).
        let (sa, so) = (a.replace('=', "= "), o.replace('=', "= "));
        let (mut wa, mut wo): (Vec<&str>, Vec<&str>) = (
            sa.split_whitespace().collect(),
            so.split_whitespace().collect(),
        );
        if wa.len() != wo.len() {
            // Fixed-width fields can touch (`-0.558E-01-0.335E-14`):
            // split where a sign follows a digit or a point.
            (wa, wo) = (
                volar_testdata::split_touching(&wa),
                volar_testdata::split_touching(&wo),
            );
        }
        assert_eq!(wa.len(), wo.len(), "line {k}:\nAVL:  {a}\nVOLAR: {o}");
        assert_eq!(a.len(), o.len(), "line {k}:\nAVL:  {a}\nVOLAR: {o}");
        for (x, y) in wa.iter().zip(&wo) {
            if x == y {
                continue;
            }
            let (p, q): (f64, f64) = (
                x.parse().unwrap_or_else(|_| panic!("line {k}: {a} vs {o}")),
                y.parse().unwrap_or_else(|_| panic!("line {k}: {a} vs {o}")),
            );
            let off_glibc = !volar_testdata::GLIBC_MATH && (p - q).abs() <= 1.01 * last_digit(x);
            // Full-precision (MRF, ES23.15) numbers: the trim's round-off,
            // `rel` relative (1e-12, CLAUDE.md's tolerance for ported
            // numerics, unless the caller says otherwise).
            let full = last_digit(x) <= 1e-13 * p.abs().max(f64::MIN_POSITIVE)
                && (p - q).abs() <= rel * p.abs().max(q.abs());
            assert!(
                (p.abs() < 1e-9 && q.abs() < 1e-9) || off_glibc || full,
                "line {k}:\nAVL:  {a}\nVOLAR: {o}"
            );
            noise += 1;
        }
    }
    noise
}

/// AVL's run cases for a case without a `.run` file: one `RUNINI` case
/// from the `.avl` file's header (no mass file).
pub fn runini_tables(
    file: &volar_io::avl::AvlFile,
    n_controls: usize,
) -> volar_io::run::read::RunTables {
    use volar_io::run::tables::{CaseDefaults, ICTOT, RunCase, Slot};
    let h = &file.header;
    let d = CaseDefaults {
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cd_ref: h.cdp_used(),
        ..CaseDefaults::default()
    };
    let rc = RunCase::initial(n_controls, &d);
    let mut t = volar_io::run::read::RunTables::zeroed(n_controls);
    t.nrun = 1;
    t.icon[0] = rc
        .constraints
        .iter()
        .map(|c| match c {
            Slot::Fixed(c) => c.index(),
            Slot::Control(n) => ICTOT + n,
        })
        .collect();
    t.conval[0] = rc.constraint_values;
    t.parval[0] = rc.parameters;
    t.titles[0] = Some(rc.title);
    t
}
