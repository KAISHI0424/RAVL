//! Parser for `.avl` files.

use crate::lexer::{LexError, Line, significant_lines};

use super::Header;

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
