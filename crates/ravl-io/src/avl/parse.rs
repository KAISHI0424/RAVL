//! Parser for `.avl` files.

use crate::lexer::{LexError, Line, significant_lines};

use super::model::fortran_count;
use super::{AvlFile, Header, Section, SpanSpacing, Surface, VortexCore, Warning};

/// Cursor over the significant lines of a file.
#[derive(Debug)]
pub(crate) struct Lines<'a> {
    lines: Vec<Line<'a>>,
    pos: usize,
    /// Number of the last line of the file, for errors at end of file.
    last_line: usize,
}

impl<'a> Lines<'a> {
    pub(crate) fn new(src: &'a str) -> Self {
        Lines {
            lines: significant_lines(src).collect(),
            pos: 0,
            last_line: src.lines().count(),
        }
    }

    /// The next line, or an error naming `what` was expected if the file ended.
    pub(crate) fn next_or(&mut self, what: &str) -> Result<Line<'a>, LexError> {
        let l = self.lines.get(self.pos).copied().ok_or_else(|| LexError {
            line: self.last_line,
            column: 1,
            message: format!("file ended; expected {what}"),
        })?;
        self.pos += 1;
        Ok(l)
    }

    /// The next line without consuming it.
    pub(crate) fn peek(&self) -> Option<Line<'a>> {
        self.lines.get(self.pos).copied()
    }

    /// Consume the line returned by [`Lines::peek`].
    pub(crate) fn advance(&mut self) {
        self.pos += 1;
    }
}

/// Parse a whole-number field the way Fortran's list-directed `READ` does:
/// an optional sign and digits only (`1.0` is an error).
pub(crate) fn integer_field(line: &Line<'_>, index: usize) -> Result<i32, LexError> {
    let fields: Vec<&str> = line
        .text
        .split([' ', '\t', ','])
        .filter(|s| !s.is_empty())
        .collect();
    let err = |msg: String| LexError {
        line: line.number,
        column: line.column,
        message: msg,
    };
    let f = fields
        .get(index)
        .ok_or_else(|| err(format!("expected at least {} values", index + 1)))?;
    f.parse::<i32>()
        .map_err(|_| err(format!("expected a whole number, found '{f}'")))
}

/// Read the header lines (title through the optional `CDp` line).
// Ported from AVL 3.52 ainput.f: INPUT (header part)
pub(crate) fn header(lines: &mut Lines<'_>) -> Result<Header, LexError> {
    let title = lines.next_or("the configuration title")?.text.to_string();
    let mach = lines.next_or("the Mach number")?.first_numbers(1)?[0];

    let sym = lines.next_or("iYsym iZsym Zsym")?;
    let iysym = integer_field(&sym, 0)?;
    let izsym = integer_field(&sym, 1)?;
    let zsym = sym.first_numbers(3)?[2];

    let r = lines.next_or("Sref Cref Bref")?.first_numbers(3)?;
    let x = lines.next_or("Xref Yref Zref")?.first_numbers(3)?;

    // The CDp line is optional: if the next line does not start with a number,
    // it is the first keyword and is left for the keyword loop.
    let cdp = match lines.peek() {
        Some(l) => match l.first_numbers(1) {
            Ok(v) => {
                lines.advance();
                Some(v[0])
            }
            Err(_) => None,
        },
        None => None,
    };

    Ok(Header {
        title,
        mach,
        iysym,
        izsym,
        zsym,
        sref: r[0],
        cref: r[1],
        bref: r[2],
        xyz_ref: [x[0], x[1], x[2]],
        cdp,
        core: None,
    })
}

/// The entity that keywords currently apply to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Active {
    None,
    Surface(usize),
}

/// Parse a whole `.avl` file.
///
/// Follows AVL's `INPUT` routine: keywords are matched on four letters, a keyword
/// that is unknown or has no surface or body to apply to is skipped with a
/// [`Warning`], and reading stops at the end of the file or at an `EOF` line.
// Ported from AVL 3.52 ainput.f: INPUT (keyword loop)
pub fn parse_avl(src: &str) -> Result<AvlFile, LexError> {
    let mut lines = Lines::new(src);
    let mut header = header(&mut lines)?;
    let mut surfaces: Vec<Surface> = Vec::new();
    let mut warnings = Vec::new();
    let mut active = Active::None;

    while let Some(line) = lines.peek() {
        lines.advance();
        let misplaced = |warnings: &mut Vec<Warning>, what: &str| {
            warnings.push(Warning {
                line: line.number,
                message: format!("misplaced line '{}': {what}", line.text),
            });
        };
        match line.keyword().as_str() {
            "EOF " => break,
            "CORE" => {
                let v = lines.next_or("VRCOREC VRCOREW SRCORE")?;
                let r = v.getflt(3)?;
                if r.len() < 3 {
                    return Err(missing(&v, 3, r.len()));
                }
                header.core = Some(VortexCore {
                    chord_factor: r[0],
                    width_factor: r[1],
                    source_factor: r[2],
                });
            }
            "SURF" => {
                let name = lines.next_or("the surface name")?.text.to_string();
                let p = lines.next_or("Nchordwise Cspace [Nspanwise Sspace]")?;
                let r = p.getflt(4)?;
                if r.len() < 2 {
                    return Err(missing(&p, 2, r.len()));
                }
                let span = (r.len() >= 4).then(|| SpanSpacing {
                    n_span: fortran_count(r[2]),
                    s_space: r[3],
                });
                surfaces.push(Surface::new(name, fortran_count(r[0]), r[1], span));
                active = Active::Surface(surfaces.len() - 1);
            }
            "YDUP" => {
                let Active::Surface(i) = active else {
                    misplaced(&mut warnings, "no active surface or body to duplicate");
                    continue;
                };
                let v = lines.next_or("the YDUPLICATE y-location")?;
                let y = v.first_numbers(1)?[0];
                if header.iysym != 0 && y == 0.0 {
                    return Err(LexError {
                        line: v.number,
                        column: v.column,
                        message: "YDUPLICATE 0.0 repeats the y-symmetry already set by iYsym; \
                                  use one or the other"
                            .into(),
                    });
                }
                surfaces[i].y_duplicate = Some(y);
            }
            "INDE" | "COMP" => {
                let Active::Surface(i) = active else {
                    misplaced(&mut warnings, "no active surface for component index");
                    continue;
                };
                let v = lines.next_or("the component index")?;
                surfaces[i].component = Some(integer_field(&v, 0)?);
            }
            "SCAL" | "TRAN" => {
                let Active::Surface(i) = active else {
                    misplaced(&mut warnings, "no active surface or body");
                    continue;
                };
                let v = lines.next_or("x y z values")?.first_numbers(3)?;
                let xyz = [v[0], v[1], v[2]];
                if line.keyword() == "SCAL" {
                    surfaces[i].scale = xyz;
                } else {
                    surfaces[i].translate = xyz;
                }
            }
            "ANGL" | "AINC" => {
                let Active::Surface(i) = active else {
                    misplaced(
                        &mut warnings,
                        "no active surface or body for added incidence",
                    );
                    continue;
                };
                surfaces[i].angle_deg = lines.next_or("the incidence angle")?.first_numbers(1)?[0];
            }
            k @ ("NOWA" | "NOAL" | "NOLO") => {
                let Active::Surface(i) = active else {
                    misplaced(&mut warnings, "no active surface for this flag");
                    continue;
                };
                let s = &mut surfaces[i];
                match k {
                    "NOWA" => s.wake = false,
                    "NOAL" => s.albe = false,
                    _ => s.load = false,
                }
            }
            "SECT" => {
                let Active::Surface(i) = active else {
                    misplaced(&mut warnings, "no active surface for this section");
                    continue;
                };
                let v = lines.next_or("Xle Yle Zle Chord Ainc [Nspan Sspace]")?;
                let r = v.getflt(7)?;
                if r.len() < 5 {
                    return Err(missing(&v, 5, r.len()));
                }
                surfaces[i].sections.push(Section {
                    xle: [r[0], r[1], r[2]],
                    chord: r[3],
                    ainc_deg: r[4],
                    span: (r.len() >= 7).then(|| SpanSpacing {
                        n_span: fortran_count(r[5]),
                        s_space: r[6],
                    }),
                });
            }
            _ => warnings.push(Warning {
                line: line.number,
                message: format!("line ignored: {}", line.text),
            }),
        }
    }

    Ok(AvlFile {
        header,
        surfaces,
        warnings,
    })
}

fn missing(line: &Line<'_>, need: usize, got: usize) -> LexError {
    LexError {
        line: line.number,
        column: line.column,
        message: format!("expected at least {need} numbers, found {got}"),
    }
}

/// Parse only the header of an `.avl` file.
pub fn parse_header(src: &str) -> Result<Header, LexError> {
    header(&mut Lines::new(src))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VANILLA_HEAD: &str = "Plane Vanilla\n#Mach\n 0.0\n#IYsym IZsym Zsym\n 0 0 0.0\n\
        #Sref Cref Bref\n 9.0 0.9 10.0\n#Xref Yref Zref\n0.50 0.0 0.0\n#\nSURFACE\nWing\n";

    #[test]
    fn parses_header_without_cdp() {
        let h = parse_header(VANILLA_HEAD).unwrap();
        assert_eq!(h.title, "Plane Vanilla");
        assert_eq!(h.mach, 0.0);
        assert_eq!((h.iysym, h.izsym, h.zsym), (0, 0, 0.0));
        assert_eq!((h.sref, h.cref, h.bref), (9.0, 0.9, 10.0));
        assert_eq!(h.xyz_ref, [0.5, 0.0, 0.0]);
        assert_eq!(h.cdp, None);
    }

    #[test]
    fn leaves_first_keyword_unread() {
        let mut lines = Lines::new(VANILLA_HEAD);
        header(&mut lines).unwrap();
        assert_eq!(lines.peek().unwrap().text, "SURFACE");
    }

    #[test]
    fn parses_optional_cdp_and_comments() {
        let src =
            "Test ! name\n0.3 ! Mach\n1 -1 -0.5 | iYsym\n12, 1, 15\n0.1 0 0.2\n0.020 | CDp\nSURF\n";
        let h = parse_header(src).unwrap();
        assert_eq!(h.title, "Test");
        assert_eq!(h.mach, 0.3);
        assert_eq!((h.iysym, h.izsym, h.zsym), (1, -1, -0.5));
        assert_eq!(h.cdp, Some(0.02));
    }

    #[test]
    fn rejects_fractional_symmetry_flag() {
        let src = "T\n0\n1.0 0 0\n1 1 1\n0 0 0\n";
        let e = parse_header(src).unwrap_err();
        assert_eq!(e.line, 3);
        assert!(e.message.contains("whole number"), "{e}");
    }

    #[test]
    fn reports_missing_reference_values() {
        let src = "T\n0\n0 0 0\n1 1\n0 0 0\n";
        let e = parse_header(src).unwrap_err();
        assert_eq!(e.line, 4);
    }

    #[test]
    fn reports_end_of_file() {
        let e = parse_header("T\n0\n").unwrap_err();
        assert!(e.message.contains("iYsym"), "{e}");
    }

    fn sample(name: &str) -> String {
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../reference/avl-3.52/runs")
                .join(name),
        )
        .unwrap()
    }

    const SURF: &str = "T\n0\n0 0 0\n1 1 1\n0 0 0\n\
        SURFACE\nWing\n8 1.0 12 -1.1\nCOMPONENT\n2\nYDUPLICATE\n0.0\n\
        SCALE\n1 1 2\nTRANSLATE\n0.5 0 0.1\nANGLE\n2.0\nNOWAKE\nNOALBE\nNOLOAD\n\
        SURFACE\nTail\n4, 1.0\nAINC\n-1\nINDEX\n7\n";

    #[test]
    fn parses_surface_keywords() {
        let f = parse_avl(SURF).unwrap();
        assert_eq!(f.surfaces.len(), 2);
        let w = &f.surfaces[0];
        assert_eq!(w.name, "Wing");
        assert_eq!((w.n_chord, w.c_space), (8, 1.0));
        assert_eq!(
            w.span,
            Some(SpanSpacing {
                n_span: 12,
                s_space: -1.1
            })
        );
        assert_eq!(w.component, Some(2));
        assert_eq!(w.y_duplicate, Some(0.0));
        assert_eq!(w.scale, [1.0, 1.0, 2.0]);
        assert_eq!(w.translate, [0.5, 0.0, 0.1]);
        assert_eq!(w.angle_deg, 2.0);
        assert!(!w.wake && !w.albe && !w.load);
        let t = &f.surfaces[1];
        assert_eq!(t.span, None);
        assert_eq!(t.angle_deg, -1.0);
        assert_eq!(t.component, Some(7));
        assert!(t.wake && t.albe && t.load);
        assert!(f.warnings.is_empty(), "{:?}", f.warnings);
    }

    #[test]
    fn keywords_match_on_four_letters_any_case() {
        let src = "T\n0\n0 0 0\n1 1 1\n0 0 0\nsurf\nW\n4 1\nNowakeplease\nScal\n2 2 2\n";
        let f = parse_avl(src).unwrap();
        assert!(!f.surfaces[0].wake);
        assert_eq!(f.surfaces[0].scale, [2.0; 3]);
    }

    #[test]
    fn misplaced_and_unknown_lines_are_warnings() {
        let src = "T\n0\n0 0 0\n1 1 1\n0 0 0\nNOWAKE\nBLAH\nSURFACE\nW\n4 1\n";
        let f = parse_avl(src).unwrap();
        assert_eq!(f.warnings.len(), 2);
        assert_eq!(f.warnings[0].line, 6);
        assert!(f.warnings[0].message.contains("misplaced"));
        assert!(f.warnings[1].message.contains("ignored"));
    }

    #[test]
    fn eof_keyword_stops_reading() {
        let src = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nA\n4 1\nEOF\nSURFACE\nB\n4 1\n";
        assert_eq!(parse_avl(src).unwrap().surfaces.len(), 1);
    }

    #[test]
    fn surface_needs_two_numbers() {
        let src = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nA\n4\n";
        let e = parse_avl(src).unwrap_err();
        assert_eq!(e.line, 8);
    }

    #[test]
    fn yduplicate_zero_conflicts_with_iysym() {
        let src = "T\n0\n1 0 0\n1 1 1\n0 0 0\nSURFACE\nA\n4 1\nYDUP\n0.0\n";
        let e = parse_avl(src).unwrap_err();
        assert_eq!(e.line, 10);
        assert!(parse_avl(&src.replace("YDUP\n0.0", "YDUP\n1.0")).is_ok());
    }

    #[test]
    fn reads_core_keyword() {
        let src = "T\n0\n0 0 0\n1 1 1\n0 0 0\nCORE\n0.1 2.5 1.5\n";
        let core = parse_avl(src).unwrap().header.core.unwrap();
        assert_eq!(core.width_factor, 2.5);
    }

    #[test]
    fn parses_vanilla_surfaces() {
        let f = parse_avl(&sample("vanilla.avl")).unwrap();
        let names: Vec<_> = f.surfaces.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Wing", "H-stab", "V-stab"]);
        assert_eq!(f.surfaces[0].y_duplicate, Some(0.0));
    }

    #[test]
    fn parses_sections() {
        let src = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n4 1\n\
            SECTION\n0 0 0 1.0 2.0\nSECTION\n0.1, 5, 0.2, 0.8, -1, 10, 1.0\n\
            SECTION\n0 6 0 0.5 0 7\n";
        let f = parse_avl(src).unwrap();
        let s = &f.surfaces[0].sections;
        assert_eq!(s.len(), 3);
        assert_eq!(s[0].xle, [0.0; 3]);
        assert_eq!((s[0].chord, s[0].ainc_deg), (1.0, 2.0));
        assert_eq!(s[0].span, None);
        assert_eq!(
            s[1].span,
            Some(SpanSpacing {
                n_span: 10,
                s_space: 1.0
            })
        );
        // Six numbers: AVL only reads Nspan/Sspace when both are there.
        assert_eq!(s[2].span, None);
        assert!(f.warnings.is_empty(), "{:?}", f.warnings);
    }

    #[test]
    fn section_needs_five_numbers() {
        let src = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n4 1\nSECTION\n0 0 0 1\n";
        assert_eq!(parse_avl(src).unwrap_err().line, 10);
    }

    #[test]
    fn section_without_surface_is_misplaced() {
        let src = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSECTION\n0 0 0 1 0\n";
        let f = parse_avl(src).unwrap();
        assert!(f.warnings[0].message.contains("misplaced"));
    }

    #[test]
    fn parses_vanilla_sections() {
        let f = parse_avl(&sample("vanilla.avl")).unwrap();
        let counts: Vec<_> = f.surfaces.iter().map(|s| s.sections.len()).collect();
        assert_eq!(counts, [2, 2, 2]);
        let tip = &f.surfaces[0].sections[1];
        assert_eq!(tip.xle[1], 5.0);
    }

    #[test]
    fn parses_vanilla_sample_header() {
        let h = parse_header(&sample("vanilla.avl")).unwrap();
        assert_eq!(h.title, "Plane Vanilla");
        assert_eq!((h.sref, h.cref, h.bref), (9.0, 0.9, 10.0));
    }

    #[test]
    fn parses_b737_sample_header() {
        let h = parse_header(&sample("b737.avl")).unwrap();
        assert_eq!(h.title, "Boeing 737-800");
        assert_eq!(h.mach, 0.78);
        assert_eq!((h.sref, h.cref, h.bref), (1260.0, 11.0, 113.0));
        assert_eq!(h.xyz_ref, [60.0, 0.0, 0.0]);
        assert_eq!(h.cdp, None);
    }
}
