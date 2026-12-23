//! What each line of an `.avl` file is (T507, T508): the title, a header
//! line, a keyword, a name, a file name, or a data line of a known kind with
//! named columns. Hover help and column hints are built on it.
//!
//! The roles follow AVL's reading order (AVL user guide, "Header data" and
//! "Surface-definition keywords and data formats"): the first five
//! significant lines are the header, an optional sixth number line is CDp,
//! and each keyword takes a fixed number of following lines.

use volar_io::lexer::{Line, significant_lines};
use volar_io::userio::{Item, getflt_fields, read_items};

/// A data line's kind, which names its columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Data {
    Mach,
    Symmetry,
    RefDims,
    RefPoint,
    Cdp,
    Core,
    SurfaceSpacing,
    BodySpacing,
    Component,
    YDuplicate,
    Scale,
    Translate,
    Angle,
    Cdcl,
    Section,
    Naca,
    AirfoilPoint,
    Claf,
    Control,
    Design,
    BodySection,
    /// The optional `X1 X2` after `NACA`, `AIRFOIL`, `AFILE` or `BFILE` on
    /// the keyword line itself.
    XRange,
}

/// One column of a data line: its name, what it means, and its unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Column {
    pub name: &'static str,
    pub meaning: &'static str,
    pub unit: &'static str,
}

const fn col(name: &'static str, meaning: &'static str, unit: &'static str) -> Column {
    Column {
        name,
        meaning,
        unit,
    }
}

impl Data {
    /// The columns in order, as AVL's user guide names them. Optional
    /// trailing columns are included; a line may have fewer.
    pub fn columns(self) -> &'static [Column] {
        const L: &str = "Lunit";
        const DEG: &str = "degrees";
        const NONE: &str = "";
        match self {
            Data::Mach => {
                const {
                    &[col(
                        "Mach",
                        "default freestream Mach number for the Prandtl-Glauert correction",
                        NONE,
                    )]
                }
            }
            Data::Symmetry => {
                const {
                    &[
                        col(
                            "iYsym",
                            "1: symmetric about Y=0 (X-Z plane is a solid wall); -1: antisymmetric (X-Z plane at constant Cp); 0: no Y-symmetry",
                            NONE,
                        ),
                        col(
                            "iZsym",
                            "1: symmetric about Z=Zsym (X-Y plane is a solid wall); -1: antisymmetric (X-Y plane at constant Cp); 0: no Z-symmetry (Zsym ignored)",
                            NONE,
                        ),
                        col(
                            "Zsym",
                            "Z of the symmetry plane (the ground, for ground effect)",
                            L,
                        ),
                    ]
                }
            }
            Data::RefDims => {
                const {
                    &[
                        col(
                            "Sref",
                            "reference area used to define all coefficients (CL, CD, Cm, etc)",
                            "Lunit^2",
                        ),
                        col(
                            "Cref",
                            "reference chord used to define pitching moment (Cm)",
                            L,
                        ),
                        col(
                            "Bref",
                            "reference span used to define roll and yaw moments (Cl, Cn)",
                            L,
                        ),
                    ]
                }
            }
            Data::RefPoint => {
                const {
                    &[
                        col(
                            "Xref",
                            "x of the default point about which moments and rotation rates are defined (must be the CG for trim)",
                            L,
                        ),
                        col("Yref", "y of the default moment reference point", L),
                        col("Zref", "z of the default moment reference point", L),
                    ]
                }
            }
            Data::Cdp => {
                const {
                    &[col(
                        "CDp",
                        "default profile drag coefficient added to the geometry, applied at XYZref (optional line)",
                        NONE,
                    )]
                }
            }
            Data::Core => {
                const {
                    &[
                        col(
                            "VRCOREC",
                            "vortex core scaling factor based on strip chord (default 0.0)",
                            NONE,
                        ),
                        col(
                            "VRCOREW",
                            "vortex core scaling factor based on strip width (default 2.0)",
                            NONE,
                        ),
                        col(
                            "SRCORE",
                            "source/doublet core scaling factor: > 0 based on body radius, < 0 based on segment length (default 1.0)",
                            NONE,
                        ),
                    ]
                }
            }
            Data::SurfaceSpacing => {
                const {
                    &[
                        col(
                            "Nchord",
                            "number of chordwise horseshoe vortices placed on the surface",
                            NONE,
                        ),
                        col("Cspace", "chordwise vortex spacing parameter", NONE),
                        col(
                            "Nspan",
                            "number of spanwise horseshoe vortices placed on the surface [optional]",
                            NONE,
                        ),
                        col(
                            "Sspace",
                            "spanwise vortex spacing parameter [optional]",
                            NONE,
                        ),
                    ]
                }
            }
            Data::BodySpacing => {
                const {
                    &[
                        col("Nbody", "number of source-line nodes", NONE),
                        col("Bspace", "lengthwise node spacing parameter", NONE),
                    ]
                }
            }
            Data::Component => {
                const {
                    &[col(
                        "Lcomp",
                        "component number: surfaces with the same Lcomp form one component",
                        NONE,
                    )]
                }
            }
            Data::YDuplicate => {
                const {
                    &[col(
                        "Ydupl",
                        "Y of the X-Z plane about which the surface or body is mirrored to make the duplicate",
                        L,
                    )]
                }
            }
            Data::Scale => {
                const {
                    &[
                        col(
                            "Xscale",
                            "scaling factor applied to all x coordinates (chords too)",
                            NONE,
                        ),
                        col(
                            "Yscale",
                            "scaling factor applied to all y coordinates",
                            NONE,
                        ),
                        col(
                            "Zscale",
                            "scaling factor applied to all z coordinates",
                            NONE,
                        ),
                    ]
                }
            }
            Data::Translate => {
                const {
                    &[
                        col("dX", "offset added to all X values", L),
                        col("dY", "offset added to all Y values", L),
                        col("dZ", "offset added to all Z values", L),
                    ]
                }
            }
            Data::Angle => {
                const {
                    &[col(
                        "dAinc",
                        "offset added to the Ainc values of all sections of this surface",
                        DEG,
                    )]
                }
            }
            Data::Cdcl => {
                const {
                    &[
                        col(
                            "CL1",
                            "CL at the negative-stall end of the parabolic CD(CL) polar",
                            NONE,
                        ),
                        col("CD1", "CD at CL1", NONE),
                        col("CL2", "CL at minimum drag", NONE),
                        col("CD2", "minimum CD", NONE),
                        col("CL3", "CL at the positive-stall end of the polar", NONE),
                        col("CD3", "CD at CL3", NONE),
                    ]
                }
            }
            Data::Section => {
                const {
                    &[
                        col("Xle", "x of the airfoil's leading edge", L),
                        col("Yle", "y of the airfoil's leading edge", L),
                        col("Zle", "z of the airfoil's leading edge", L),
                        col(
                            "Chord",
                            "the airfoil's chord (trailing edge at Xle+Chord, Yle, Zle)",
                            L,
                        ),
                        col(
                            "Ainc",
                            "incidence angle, a rotation (+ by right-hand rule) about the surface's spanwise axis projected onto the Y-Z plane",
                            DEG,
                        ),
                        col(
                            "Nspan",
                            "number of spanwise vortices until the next section [optional]",
                            NONE,
                        ),
                        col(
                            "Sspace",
                            "spanwise spacing of the vortices until the next section [optional]",
                            NONE,
                        ),
                    ]
                }
            }
            Data::Naca => {
                const {
                    &[col(
                        "NACA",
                        "NACA 4-digit section whose camber line is used",
                        NONE,
                    )]
                }
            }
            Data::AirfoilPoint => {
                const {
                    &[
                        col("x/c", "airfoil coordinate along the chord", NONE),
                        col("y/c", "airfoil coordinate normal to the chord", NONE),
                    ]
                }
            }
            Data::Claf => {
                const {
                    &[col(
                        "CLaf",
                        "dcl/da scaling factor: dcl/da = 2 pi CLaf (about 1 + 0.77 t/c)",
                        NONE,
                    )]
                }
            }
            Data::Control => {
                const {
                    &[
                        col("name", "name of the control variable", NONE),
                        col(
                            "gain",
                            "control deflection gain",
                            "degrees per control unit",
                        ),
                        col(
                            "Xhinge",
                            "x/c of the hinge: > 0 the surface is Xhinge..1 (trailing edge), < 0 it is 0..-Xhinge (leading edge)",
                            NONE,
                        ),
                        col(
                            "Xhvec",
                            "x of the hinge axis vector (0 0 0 puts the axis along the hinge)",
                            NONE,
                        ),
                        col("Yhvec", "y of the hinge axis vector", NONE),
                        col("Zhvec", "z of the hinge axis vector", NONE),
                        col(
                            "SgnDup",
                            "sign of the deflection on the duplicated surface (elevator +1, aileron -1)",
                            NONE,
                        ),
                    ]
                }
            }
            Data::Design => {
                const {
                    &[
                        col("DName", "name of the design parameter", NONE),
                        col(
                            "Wdes",
                            "local weight: Ainc changes by Wdes times the parameter's value",
                            NONE,
                        ),
                    ]
                }
            }
            Data::BodySection => {
                const {
                    &[
                        col(
                            "Xc",
                            "x of the section centre (AVL 3.52 reads BSEC but does not use it)",
                            L,
                        ),
                        col("Yc", "y of the section centre", L),
                        col("Zc", "z of the section centre", L),
                        col("Rady", "section radius in y", L),
                        col("Radz", "section radius in z [optional, default Rady]", L),
                    ]
                }
            }
            Data::XRange => {
                const {
                    &[
                        col(
                            "X1",
                            "start of the x/c range taken from the shape [optional, default 0.0]",
                            NONE,
                        ),
                        col(
                            "X2",
                            "end of the x/c range taken from the shape [optional, default 1.0]",
                            NONE,
                        ),
                    ]
                }
            }
        }
    }
}

/// What a line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The configuration's title (first significant line).
    Title,
    /// A keyword line; its 4-letter key (`"SURF"`, `"EOF "`, ...).
    Keyword(&'static str),
    /// The name line after `SURFACE` or `BODY`.
    Name,
    /// The file name after `AFILE` or `BFILE`.
    FileName,
    /// A data line.
    Data(Data),
    /// A line AVL does not expect here (it skips it with a warning).
    Other,
}

/// A significant line and its role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineRole<'a> {
    pub line: Line<'a>,
    pub role: Role,
}

/// Every keyword AVL reads, by its 4-letter key.
pub const KEYWORDS: &[&str] = &[
    "SURF", "BODY", "SECT", "YDUP", "SCAL", "TRAN", "ANGL", "AINC", "NOWA", "NOAL", "NOLO", "COMP",
    "INDE", "NACA", "AIRF", "AFIL", "BFIL", "CLAF", "CDCL", "CONT", "DESI", "CORE", "BSEC", "EOF ",
];

fn keyword_of(line: &Line<'_>) -> Option<&'static str> {
    let k = line.keyword();
    KEYWORDS.iter().copied().find(|&w| w == k)
}

/// The lines keyword `k` (a 4-letter key) takes after its own, in order.
/// `AIRFOIL`'s point list is open-ended and not listed.
pub fn takes(k: &str) -> Vec<Role> {
    match k {
        "SURF" => vec![Role::Name, Role::Data(Data::SurfaceSpacing)],
        "BODY" => vec![Role::Name, Role::Data(Data::BodySpacing)],
        "SECT" => vec![Role::Data(Data::Section)],
        "YDUP" => vec![Role::Data(Data::YDuplicate)],
        "SCAL" => vec![Role::Data(Data::Scale)],
        "TRAN" => vec![Role::Data(Data::Translate)],
        "ANGL" | "AINC" => vec![Role::Data(Data::Angle)],
        "COMP" | "INDE" => vec![Role::Data(Data::Component)],
        "NACA" => vec![Role::Data(Data::Naca)],
        "AFIL" | "BFIL" => vec![Role::FileName],
        "CLAF" => vec![Role::Data(Data::Claf)],
        "CDCL" => vec![Role::Data(Data::Cdcl)],
        "CONT" => vec![Role::Data(Data::Control)],
        "DESI" => vec![Role::Data(Data::Design)],
        "CORE" => vec![Role::Data(Data::Core)],
        "BSEC" => vec![Role::Data(Data::BodySection)],
        _ => vec![],
    }
}

/// The roles of every significant line of `text`, in order. Lines after
/// `EOF` are not listed (AVL stops reading there).
pub fn roles(text: &str) -> Vec<LineRole<'_>> {
    let mut out = Vec::new();
    let mut lines = significant_lines(text).peekable();
    let header = [
        Role::Title,
        Role::Data(Data::Mach),
        Role::Data(Data::Symmetry),
        Role::Data(Data::RefDims),
        Role::Data(Data::RefPoint),
    ];
    for role in header {
        let Some(line) = lines.next() else {
            return out;
        };
        out.push(LineRole { line, role });
    }
    if let Some(l) = lines.peek()
        && read_items(l.text, &[Item::Real]).is_ok()
    {
        out.push(LineRole {
            line: *l,
            role: Role::Data(Data::Cdp),
        });
        lines.next();
    }
    let mut expect: Vec<Role> = Vec::new();
    let mut in_airfoil = false;
    for line in lines {
        if let Some(role) = expect.pop() {
            out.push(LineRole { line, role });
            continue;
        }
        if in_airfoil {
            match getflt_fields(line.text, 2) {
                Ok(f) if f.len() == 2 => {
                    out.push(LineRole {
                        line,
                        role: Role::Data(Data::AirfoilPoint),
                    });
                    continue;
                }
                _ => in_airfoil = false,
            }
        }
        let Some(k) = keyword_of(&line) else {
            out.push(LineRole {
                line,
                role: Role::Other,
            });
            continue;
        };
        out.push(LineRole {
            line,
            role: Role::Keyword(k),
        });
        // The lines this keyword takes, last first (popped from the end).
        expect = takes(k);
        expect.reverse();
        in_airfoil = k == "AIRF";
        if k == "EOF " {
            break;
        }
    }
    out
}

/// A field of a data line: its 0-based character range in the file's line
/// and its text. Fields are separated by blanks, tabs or commas, as AVL's
/// list-directed reads separate them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field<'a> {
    pub start: usize,
    pub end: usize,
    pub text: &'a str,
}

/// The fields of a line's text (comments already cut by the lexer).
pub fn fields<'a>(line: &Line<'a>) -> Vec<Field<'a>> {
    let mut out = Vec::new();
    let base = line.column - 1;
    let mut start: Option<(usize, usize)> = None; // (char index, byte index)
    for (ci, (bi, ch)) in line.text.char_indices().enumerate() {
        let sep = ch == ' ' || ch == '\t' || ch == ',';
        match (sep, start) {
            (false, None) => start = Some((ci, bi)),
            (true, Some((sc, sb))) => {
                out.push(Field {
                    start: base + sc,
                    end: base + ci,
                    text: &line.text[sb..bi],
                });
                start = None;
            }
            _ => {}
        }
    }
    if let Some((sc, sb)) = start {
        let n = line.text.chars().count();
        out.push(Field {
            start: base + sc,
            end: base + n,
            text: &line.text[sb..],
        });
    }
    out
}

/// The fields after the keyword on a keyword line (`NACA 0.8 1.0`).
pub fn keyword_args<'a>(line: &Line<'a>) -> Vec<Field<'a>> {
    fields(line).into_iter().skip(1).collect()
}

/// Whether a field reads as a Fortran number (`1.5`, `-2`, `1.0D-3`).
fn is_number(text: &str) -> bool {
    text.replace(['d', 'D'], "e").parse::<f64>().is_ok() && !text.contains(['n', 'N', 'i', 'I'])
}

/// The fields of a `data` line that are its columns: leading fields up to
/// the first one that is not a number (AVL's list-directed reads stop
/// there, so later words are notes), at most one per column. The name of a
/// CONTROL or DESIGN line is a word.
pub fn data_fields<'a>(data: Data, fs: Vec<Field<'a>>) -> Vec<Field<'a>> {
    let named = matches!(data, Data::Control | Data::Design);
    fs.into_iter()
        .enumerate()
        .take_while(|(i, f)| (named && *i == 0) || is_number(f.text))
        .map(|(_, f)| f)
        .take(data.columns().len())
        .collect()
}

/// The lines of `text` as LSP splits them (`\n`, `\r\n` or `\r`).
pub fn lsp_lines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    loop {
        match rest.find(['\n', '\r']) {
            Some(i) => {
                out.push(&rest[..i]);
                let skip = if rest[i..].starts_with("\r\n") { 2 } else { 1 };
                rest = &rest[i + skip..];
            }
            None => {
                out.push(rest);
                return out;
            }
        }
    }
}
