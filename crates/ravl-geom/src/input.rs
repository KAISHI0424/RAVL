//! Geometry from a loaded `.avl` file (`ravl_io::avl::AvlFile`), as AVL's
//! `INPUT` builds it when it reads the file.

use ravl_io::avl::{AvlFile, BodyShape};

use crate::Vec3;
use crate::airfoil::{Camber, body_thread_line};
use crate::body::{BodyLayout, BodySpec, build_bodies};
use crate::span::{SpanSpacingStop, section_arc_lengths, span_nodes_uniform};
use crate::spline::SplineError;

/// Why the bodies of a file couldn't be built.
#[derive(Debug, Clone, PartialEq)]
pub enum BodyLayoutError {
    /// `shapes` doesn't have one entry per body of the file.
    ShapeCount {
        /// Bodies in the file.
        bodies: usize,
        /// Shapes given.
        shapes: usize,
    },
    /// The thread line of body `body` (index into the file's bodies, named
    /// `name`) couldn't be made from its `BFILE` points.
    Thread {
        /// Index into the file's bodies.
        body: usize,
        /// The body's name.
        name: String,
        /// What the spline said.
        error: SplineError,
    },
}

impl std::fmt::Display for BodyLayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BodyLayoutError::ShapeCount { bodies, shapes } => {
                write!(f, "{shapes} body shapes for {bodies} bodies")
            }
            BodyLayoutError::Thread { name, error, .. } => {
                write!(
                    f,
                    "body '{name}': no thread line from its BFILE ({error:?})"
                )
            }
        }
    }
}

impl std::error::Error for BodyLayoutError {}

/// The bodies of `file` laid out as AVL's `INPUT` lays them out
/// ([`build_bodies`]), with `shapes` the file's body shapes, one per body
/// (from `ravl_io::avl::read_body_shapes` or `body_shapes`).
///
/// - [`BodyShape::Shape`]: the thread line from its points
///   ([`body_thread_line`]).
/// - [`BodyShape::Missing`] (no usable `BFILE`): AVL still builds the body;
///   RAVL puts its nodes at the `TRANSLATE` point (see [`build_bodies`]).
/// - [`BodyShape::Dropped`]: AVL drops the body, so it is left out. (A file
///   read with `parse_avl_in` has its dropped bodies removed already.)
///
/// A negative `Nbody` gives no nodes, like 0. (AVL then sets the body's node
/// count negative and moves the next body's first node back over earlier
/// slots; the forces it prints are those of an empty body.)
pub fn body_layout(file: &AvlFile, shapes: &[BodyShape]) -> Result<BodyLayout, BodyLayoutError> {
    if shapes.len() != file.bodies.len() {
        return Err(BodyLayoutError::ShapeCount {
            bodies: file.bodies.len(),
            shapes: shapes.len(),
        });
    }
    let mut threads: Vec<Option<Camber>> = Vec::with_capacity(shapes.len());
    for (i, (body, shape)) in file.bodies.iter().zip(shapes).enumerate() {
        threads.push(match shape {
            BodyShape::Shape(c) => {
                let (x, y): (Vec<f64>, Vec<f64>) = c.points.iter().map(|p| (p[0], p[1])).unzip();
                Some(
                    body_thread_line(&x, &y).map_err(|error| BodyLayoutError::Thread {
                        body: i,
                        name: body.name.clone(),
                        error,
                    })?,
                )
            }
            BodyShape::Missing | BodyShape::Dropped(_) => None,
        });
    }
    let specs: Vec<BodySpec> = file
        .bodies
        .iter()
        .zip(shapes)
        .zip(&threads)
        .filter(|((_, s), _)| s.is_kept())
        .map(|((b, _), t)| BodySpec {
            name: &b.name,
            n_body: usize::try_from(b.n_body).unwrap_or(0),
            b_space: b.b_space,
            scale: b.scale,
            translate: b.translate,
            y_duplicate: b.y_duplicate,
            thread: t.as_ref(),
        })
        .collect();
    Ok(build_bodies(&specs))
}

/// A surface AVL stops on while placing its spanwise strips: its
/// `Nspanwise` is too small for its sections ([`span_nodes_uniform`]).
#[derive(Debug, Clone, PartialEq)]
pub struct SpanwiseError {
    /// The surface's `Nchordwise Cspace Nspanwise Sspace` line.
    pub line: usize,
    /// The surface's name.
    pub surface: String,
    /// Its `Nspanwise`.
    pub n_span: i32,
    /// Where AVL stops.
    pub stop: SpanSpacingStop,
}

impl std::fmt::Display for SpanwiseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let avl = self.stop.avl_message(&self.surface).replace('\n', " ");
        write!(
            f,
            "surface '{}': Nspanwise {} is too few for its sections; AVL 3.52 prints \"{avl}\" \
             and stops",
            self.surface, self.n_span
        )
    }
}

impl std::error::Error for SpanwiseError {}

/// Check every surface of `file` that gives a surface-level `Nspanwise` (not
/// 0) as AVL's MAKESURF places its strips, in file order, and return the
/// first one AVL stops on. (Surfaces without one are checked by the parser:
/// their sections' `Nspan` can't make AVL stop here.)
///
/// AVL stops while it reads the file, so an error the parser reports for a
/// later line comes first in RAVL; AVL would stop on this surface instead.
pub fn check_spanwise(file: &AvlFile) -> Result<(), SpanwiseError> {
    for s in &file.surfaces {
        let Some(span) = s.span.as_ref().filter(|p| p.n_span != 0) else {
            continue;
        };
        let xyzles: Vec<Vec3> = s
            .sections
            .iter()
            .map(|c| Vec3::new(c.xle[0], c.xle[1], c.xle[2]))
            .collect();
        let yzlen = section_arc_lengths(&xyzles);
        if let Err(stop) = span_nodes_uniform(&yzlen, span.n_span, span.s_space) {
            return Err(SpanwiseError {
                line: s.line,
                surface: s.name.clone(),
                n_span: span.n_span,
                stop,
            });
        }
    }
    Ok(())
}
