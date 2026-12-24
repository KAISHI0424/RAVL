//! The per-case JSON of `volar shear --json` (T737; T2636 moved it from
//! the binary's solve.rs): a solved run case's shear and bending-moment
//! curves, so the Python module's `shear` gives the same numbers.

use serde_json::{Value, json};
use volar_aero::exec::{OperatingPoint, Solution};
use volar_aero::{AxisOptions, ShearStation, references, shear_bending, total_force_values};
use volar_geom::mesh::Mesh;
use volar_io::avl::AvlFile;

use crate::modes_json::number;

/// `volar shear --json`'s object of run case `case` (from 1) of `file`
/// solved at `point`: the curves at full precision, each surface's
/// stations from its root to its tip, with the VM listing's header
/// numbers.
pub fn shear_json(
    file: &AvlFile,
    mesh: &Mesh,
    case: usize,
    p: &OperatingPoint,
    solution: &Solution,
) -> Value {
    let axes = AxisOptions::default();
    let refs = references(&file.header);
    let cnc: Vec<f64> = solution.strips.iter().map(|x| x.cnc).collect();
    let station = |x: &ShearStation| json!({"y": number(x.y), "shear": number(x.shear), "moment": number(x.moment)});
    let surfaces: Vec<Value> = mesh
        .surfaces
        .iter()
        .zip(shear_bending(mesh, &cnc, refs))
        .map(|(surface, c)| {
            let stations: Vec<Value> = std::iter::once(&c.root)
                .chain(&c.strips)
                .chain(std::iter::once(&c.tip))
                .map(station)
                .collect();
            json!({
                "name": surface.name,
                "y_min": number(c.y_min),
                "y_max": number(c.y_max),
                "stations": stations,
            })
        })
        .collect();
    json!({
        "case": case,
        "title": file.header.title,
        "Mach": number(p.mach),
        "alpha": number(p.alpha.to_degrees()),
        "beta": number(p.beta.to_degrees()),
        "CL": number(total_force_values(p, solution, refs, axes).cl),
        "Sref": number(refs.sref),
        "Bref": number(refs.bref),
        "surfaces": surfaces,
    })
}
