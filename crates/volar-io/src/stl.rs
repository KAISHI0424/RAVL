//! STL triangle files for CFD meshers (task T126).
//!
//! AVL has no STL output; this module is VOLAR's own. It writes the closed
//! surfaces that later phases build (lofted wings, bodies of revolution) for
//! OpenFOAM's `snappyHexMesh` and similar tools, and reads them back for tests.
//!
//! Two formats:
//!
//! - **ASCII**, with any number of named solids in one file. Each solid
//!   becomes its own patch in OpenFOAM (`solid wing` ... `endsolid wing`).
//!   Numbers are written in Rust's shortest exponent form (`1e0`, `-2.5e-3`),
//!   which reads back to the same `f64` bit for bit.
//! - **Binary**, one solid per file (the format has no solid names). The name
//!   goes into the 80-byte header after `VOLAR binary STL: `. Coordinates are
//!   stored as little-endian `f32`, so a file is exactly `84 + 50 n` bytes for
//!   `n` triangles.
//!
//! Facet normals are not stored in [`Triangle`]: the writers compute the unit
//! normal from the vertex order (right-hand rule, counter-clockwise seen from
//! outside) and write `0 0 0` for a triangle with zero area.

use std::fmt;
use std::fmt::Write as _;

/// One triangle: three vertices `[x, y, z]`, counter-clockwise when seen from
/// outside the solid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Triangle {
    /// The three corners, in order.
    pub vertices: [[f64; 3]; 3],
}

impl Triangle {
    /// A triangle from three corners.
    pub fn new(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Self {
        Self {
            vertices: [a, b, c],
        }
    }

    /// Unit normal by the right-hand rule, `(b - a) x (c - a)` scaled to
    /// length 1; `[0, 0, 0]` when the triangle has zero area.
    pub fn normal(&self) -> [f64; 3] {
        let [a, b, c] = self.vertices;
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len > 0.0 && len.is_finite() {
            [n[0] / len, n[1] / len, n[2] / len]
        } else {
            [0.0, 0.0, 0.0]
        }
    }
}

/// A named group of triangles: one patch of the CFD mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    /// Patch name: printable ASCII without blanks, not empty.
    pub name: String,
    /// The triangles of the patch.
    pub triangles: Vec<Triangle>,
}

impl Solid {
    /// A solid named `name` holding `triangles`.
    pub fn new(name: impl Into<String>, triangles: Vec<Triangle>) -> Self {
        Self {
            name: name.into(),
            triangles,
        }
    }
}

/// What can go wrong writing or reading an STL file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StlError {
    /// A solid name that is empty, has a blank or control character, or is
    /// not ASCII. The `String` is the name.
    BadName(String),
    /// A vertex coordinate that is NaN or infinite (in binary files: does not
    /// fit an `f32`). Solid name, 0-based triangle, vertex and axis.
    NotFinite {
        solid: String,
        triangle: usize,
        vertex: usize,
        axis: usize,
    },
    /// A binary file whose length is not `84 + 50 n` for the `n` in its
    /// header. Actual length and the triangle count read.
    BadLength { len: usize, count: u32 },
    /// An ASCII file that does not follow the STL grammar: 1-based line and
    /// what was expected there.
    Syntax { line: usize, expected: String },
}

impl fmt::Display for StlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadName(name) => write!(
                f,
                "bad STL solid name {name:?}: use printable ASCII without blanks"
            ),
            Self::NotFinite {
                solid,
                triangle,
                vertex,
                axis,
            } => write!(
                f,
                "solid {solid}: triangle {triangle} vertex {vertex} {} is not a finite number",
                ["x", "y", "z"][*axis]
            ),
            Self::BadLength { len, count } => write!(
                f,
                "binary STL is {len} bytes, but {count} triangles need {} bytes",
                84 + 50 * u64::from(*count)
            ),
            Self::Syntax { line, expected } => {
                write!(f, "STL line {line}: expected {expected}")
            }
        }
    }
}

impl std::error::Error for StlError {}

/// Header text in front of the solid name in a binary file. It does not start
/// with `solid`, so readers do not mistake the file for ASCII.
pub const BINARY_HEADER_PREFIX: &str = "VOLAR binary STL: ";

fn check_name(name: &str) -> Result<(), StlError> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(StlError::BadName(name.to_string()));
    }
    Ok(())
}

fn check_finite(solid: &Solid, f32_range: bool) -> Result<(), StlError> {
    for (t, tri) in solid.triangles.iter().enumerate() {
        for (v, p) in tri.vertices.iter().enumerate() {
            for (axis, &x) in p.iter().enumerate() {
                let ok = if f32_range {
                    (x as f32).is_finite()
                } else {
                    x.is_finite()
                };
                if !ok {
                    return Err(StlError::NotFinite {
                        solid: solid.name.clone(),
                        triangle: t,
                        vertex: v,
                        axis,
                    });
                }
            }
        }
    }
    Ok(())
}

/// ASCII STL text of `solids`, one `solid ... endsolid` block each, lines
/// ended by `\n`:
///
/// ```text
/// solid NAME
///   facet normal nx ny nz
///     outer loop
///       vertex x y z
///       vertex x y z
///       vertex x y z
///     endloop
///   endfacet
/// endsolid NAME
/// ```
pub fn write_ascii(solids: &[Solid]) -> Result<String, StlError> {
    let mut out = String::new();
    for solid in solids {
        check_name(&solid.name)?;
        check_finite(solid, false)?;
        let _ = writeln!(out, "solid {}", solid.name);
        for tri in &solid.triangles {
            let [nx, ny, nz] = tri.normal();
            let _ = writeln!(out, "  facet normal {nx:e} {ny:e} {nz:e}");
            out.push_str("    outer loop\n");
            for [x, y, z] in tri.vertices {
                let _ = writeln!(out, "      vertex {x:e} {y:e} {z:e}");
            }
            out.push_str("    endloop\n  endfacet\n");
        }
        let _ = writeln!(out, "endsolid {}", solid.name);
    }
    Ok(out)
}

/// Binary STL bytes of one solid: an 80-byte header
/// ([`BINARY_HEADER_PREFIX`] and the name, padded with zero bytes and cut at
/// 80), the triangle count as `u32`, then per triangle the normal and three
/// vertices as 12 `f32` and a zero `u16` attribute, all little-endian.
pub fn write_binary(solid: &Solid) -> Result<Vec<u8>, StlError> {
    check_name(&solid.name)?;
    check_finite(solid, true)?;
    let count = u32::try_from(solid.triangles.len()).expect("more than u32::MAX triangles");
    let mut out = Vec::with_capacity(84 + 50 * solid.triangles.len());
    let mut header = [0u8; 80];
    let text = format!("{BINARY_HEADER_PREFIX}{}", solid.name);
    let n = text.len().min(80);
    header[..n].copy_from_slice(&text.as_bytes()[..n]);
    out.extend_from_slice(&header);
    out.extend_from_slice(&count.to_le_bytes());
    for tri in &solid.triangles {
        let normal = tri.normal();
        for p in std::iter::once(&normal).chain(tri.vertices.iter()) {
            for &x in p {
                out.extend_from_slice(&(x as f32).to_le_bytes());
            }
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    Ok(out)
}

/// A triangle read from a file, with the normal the file stores.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Facet {
    /// The stored facet normal.
    pub normal: [f64; 3],
    /// The triangle's corners.
    pub triangle: Triangle,
}

/// A solid read from an ASCII file.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadSolid {
    /// Name after `solid` (empty when the file gives none).
    pub name: String,
    /// The facets, in file order.
    pub facets: Vec<Facet>,
}

/// A binary file read back.
#[derive(Debug, Clone, PartialEq)]
pub struct BinaryStl {
    /// The 80 header bytes.
    pub header: [u8; 80],
    /// The facets, in file order.
    pub facets: Vec<Facet>,
    /// The 2-byte attribute of each facet.
    pub attributes: Vec<u16>,
}

impl BinaryStl {
    /// The solid name VOLAR put into the header: the text after
    /// [`BINARY_HEADER_PREFIX`] up to the first zero byte, or `None` when the
    /// header does not start with the prefix.
    pub fn volar_name(&self) -> Option<&str> {
        let end = self.header.iter().position(|&b| b == 0).unwrap_or(80);
        let text = std::str::from_utf8(&self.header[..end]).ok()?;
        text.strip_prefix(BINARY_HEADER_PREFIX)
    }
}

/// Read a binary STL file. The length must be exactly `84 + 50 n`.
pub fn read_binary(bytes: &[u8]) -> Result<BinaryStl, StlError> {
    if bytes.len() < 84 {
        return Err(StlError::BadLength {
            len: bytes.len(),
            count: 0,
        });
    }
    let count = u32::from_le_bytes(bytes[80..84].try_into().expect("4 bytes"));
    if bytes.len() as u64 != 84 + 50 * u64::from(count) {
        return Err(StlError::BadLength {
            len: bytes.len(),
            count,
        });
    }
    let mut header = [0u8; 80];
    header.copy_from_slice(&bytes[..80]);
    let f = |at: usize| f64::from(f32::from_le_bytes(bytes[at..at + 4].try_into().expect("4")));
    let point = |at: usize| [f(at), f(at + 4), f(at + 8)];
    let mut facets = Vec::with_capacity(count as usize);
    let mut attributes = Vec::with_capacity(count as usize);
    for k in 0..count as usize {
        let at = 84 + 50 * k;
        facets.push(Facet {
            normal: point(at),
            triangle: Triangle::new(point(at + 12), point(at + 24), point(at + 36)),
        });
        attributes.push(u16::from_le_bytes([bytes[at + 48], bytes[at + 49]]));
    }
    Ok(BinaryStl {
        header,
        facets,
        attributes,
    })
}

/// Token reader over ASCII STL text that keeps line numbers.
struct Tokens<'a> {
    items: Vec<(usize, &'a str)>,
    pos: usize,
    last_line: usize,
}

impl<'a> Tokens<'a> {
    fn new(text: &'a str) -> Self {
        let mut items = Vec::new();
        let mut last_line = 1;
        for (i, line) in text.lines().enumerate() {
            last_line = i + 1;
            for tok in line.split_ascii_whitespace() {
                items.push((i + 1, tok));
            }
        }
        Self {
            items,
            pos: 0,
            last_line,
        }
    }

    fn peek(&self) -> Option<(usize, &'a str)> {
        self.items.get(self.pos).copied()
    }

    fn line(&self) -> usize {
        self.peek().map_or(self.last_line, |(l, _)| l)
    }

    fn err(&self, expected: &str) -> StlError {
        StlError::Syntax {
            line: self.line(),
            expected: expected.to_string(),
        }
    }

    fn expect(&mut self, word: &str) -> Result<(), StlError> {
        match self.peek() {
            Some((_, t)) if t == word => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(self.err(&format!("`{word}`"))),
        }
    }

    fn number(&mut self) -> Result<f64, StlError> {
        match self.peek().map(|(_, t)| t.parse::<f64>()) {
            Some(Ok(x)) => {
                self.pos += 1;
                Ok(x)
            }
            _ => Err(self.err("a number")),
        }
    }

    fn point(&mut self) -> Result<[f64; 3], StlError> {
        Ok([self.number()?, self.number()?, self.number()?])
    }
}

/// Read an ASCII STL file: one or more `solid` blocks. The name after
/// `solid` may be missing; the name after `endsolid`, when given, must match.
pub fn read_ascii(text: &str) -> Result<Vec<ReadSolid>, StlError> {
    let mut toks = Tokens::new(text);
    let mut solids = Vec::new();
    loop {
        toks.expect("solid")?;
        let solid_line = toks.items[toks.pos - 1].0;
        let name = match toks.peek() {
            Some((l, t)) if l == solid_line && t != "facet" && t != "endsolid" => {
                toks.pos += 1;
                t.to_string()
            }
            _ => String::new(),
        };
        let mut facets = Vec::new();
        while toks.peek().map(|(_, t)| t) == Some("facet") {
            toks.pos += 1;
            toks.expect("normal")?;
            let normal = toks.point()?;
            toks.expect("outer")?;
            toks.expect("loop")?;
            let mut v = [[0.0; 3]; 3];
            for p in &mut v {
                toks.expect("vertex")?;
                *p = toks.point()?;
            }
            toks.expect("endloop")?;
            toks.expect("endfacet")?;
            facets.push(Facet {
                normal,
                triangle: Triangle { vertices: v },
            });
        }
        if toks.peek().map(|(_, t)| t) != Some("endsolid") {
            return Err(toks.err("`facet` or `endsolid`"));
        }
        let end_line = toks.line();
        toks.pos += 1;
        if let Some((l, t)) = toks.peek()
            && l == end_line
        {
            if t != name {
                return Err(StlError::Syntax {
                    line: l,
                    expected: format!("`endsolid {name}`"),
                });
            }
            toks.pos += 1;
        }
        solids.push(ReadSolid { name, facets });
        if toks.peek().is_none() {
            return Ok(solids);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_follows_right_hand_rule() {
        let t = Triangle::new([0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 3.0, 0.0]);
        assert_eq!(t.normal(), [0.0, 0.0, 1.0]);
        let t = Triangle::new([0.0, 0.0, 0.0], [0.0, 3.0, 0.0], [2.0, 0.0, 0.0]);
        assert_eq!(t.normal(), [0.0, 0.0, -1.0]);
    }

    #[test]
    fn degenerate_triangle_has_zero_normal() {
        let t = Triangle::new([1.0, 1.0, 1.0], [2.0, 2.0, 2.0], [3.0, 3.0, 3.0]);
        assert_eq!(t.normal(), [0.0, 0.0, 0.0]);
        let t = Triangle::new([1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 1.0]);
        assert_eq!(t.normal(), [0.0, 0.0, 0.0]);
    }
}
