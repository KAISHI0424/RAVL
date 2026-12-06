//! Geometry export to JSON (T070), for debugging and for the GUI.
//!
//! The document wraps a whole [`Mesh`]: surfaces, strips, horseshoe
//! vortices, bodies and their source-line nodes, with every field under its
//! Rust name. Vectors are `[x, y, z]` arrays in AVL's geometry axes (x aft,
//! y right, z up), in the file's own length unit. Indices are 0-based (AVL's
//! are 1-based). Floats are written with the shortest text that reads back to
//! the same bits, so [`from_json`] returns exactly the mesh that was saved.
//!
//! ```text
//! { "schema": 1, "axes": "x aft, y right, z up", "mesh": { ... } }
//! ```
//!
//! JSON has no NaN or infinity, yet AVL's own arrays can hold NaN (the d81
//! sample's thickness nodes do). Such a value is written as one of the
//! strings `"NaN"`, `"Infinity"` and `"-Infinity"` where the number would
//! be, and read back as that float (NaN as `f64::NAN`). A document never
//! holds `null`, and [`from_json`] refuses `null` for a number.

use std::fmt;

use serde::{Deserialize, Serialize};

mod nonfinite;
use nonfinite::{De, Wrap};

use crate::mesh::Mesh;

/// Version of the document layout. Bump it when a field changes meaning.
pub const SCHEMA: u32 = 1;

/// Axis note written into every document.
pub const AXES: &str = "x aft, y right, z up";

#[derive(Serialize)]
struct DocRef<'a> {
    schema: u32,
    axes: &'a str,
    mesh: &'a Mesh,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Doc {
    schema: u32,
    axes: String,
    mesh: Mesh,
}

/// Why a JSON document could not be read.
#[derive(Debug)]
pub enum JsonError {
    /// Not valid JSON, or not a geometry document.
    Parse(serde_json::Error),
    /// A document of another schema version.
    Schema(u32),
    /// The axis note is not [`AXES`].
    Axes(String),
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JsonError::Parse(e) => write!(f, "geometry JSON: {e}"),
            JsonError::Schema(v) => {
                write!(f, "geometry JSON: schema {v}, expected {SCHEMA}")
            }
            JsonError::Axes(a) => {
                write!(f, "geometry JSON: axes \"{a}\", expected \"{AXES}\"")
            }
        }
    }
}

impl std::error::Error for JsonError {}

/// The mesh as a JSON value (the document [`to_json`] writes).
pub fn to_value(mesh: &Mesh) -> serde_json::Value {
    serde_json::to_value(Wrap(&DocRef {
        schema: SCHEMA,
        axes: AXES,
        mesh,
    }))
    .expect("a mesh always serializes")
}

/// The mesh as pretty-printed JSON, ending in a newline.
pub fn to_json(mesh: &Mesh) -> String {
    let mut s = serde_json::to_string_pretty(&Wrap(&DocRef {
        schema: SCHEMA,
        axes: AXES,
        mesh,
    }))
    .expect("a mesh always serializes");
    s.push('\n');
    s
}

/// Read a document written by [`to_json`].
pub fn from_json(text: &str) -> Result<Mesh, JsonError> {
    let mut de = serde_json::Deserializer::from_str(text);
    let doc = Doc::deserialize(De(&mut de)).map_err(JsonError::Parse)?;
    de.end().map_err(JsonError::Parse)?;
    if doc.schema != SCHEMA {
        return Err(JsonError::Schema(doc.schema));
    }
    if doc.axes != AXES {
        return Err(JsonError::Axes(doc.axes));
    }
    Ok(doc.mesh)
}
