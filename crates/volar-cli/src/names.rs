//! The refusals of a control, design variable or surface that a model
//! doesn't have (T2978, T2981): the names it has, and the one meant when the name given is in
//! another case or a letter or two off.

/// That the configuration `file` (as given) has no control named `wanted`,
/// but `names`.
pub fn no_control(file: &str, wanted: &str, names: &[&str]) -> String {
    missing_name(file, "control", wanted, names)
}

/// That the configuration `file` (as given) has no design variable named
/// `wanted`, but `names`.
pub fn no_design(file: &str, wanted: &str, names: &[&str]) -> String {
    missing_name(file, "design variable", wanted, names)
}

/// The lag pairs `pairs` of surface names (upstream, downstream) on `mesh`,
/// the lattice of the configuration `file` (as given).
///
/// # Errors
/// That it has no surface of the first name it doesn't have, with the names
/// it has (an image's `NAME (YDUP)` is taken too, but not listed).
pub fn lag_pairs(
    file: &str,
    mesh: &volar_geom::mesh::Mesh,
    pairs: &[(String, String)],
) -> Result<Vec<volar_aero::lag::LagPair>, String> {
    let all = mesh.surfaces.iter().map(|s| s.name.trim_end_matches(' '));
    let mut names: Vec<&str> = Vec::new();
    for name in all {
        let of = name.strip_suffix(" (YDUP)").unwrap_or(name);
        if !names.contains(&of) {
            names.push(of);
        }
    }
    let missing = |n: &&String| volar_aero::lag::surfaces_named(mesh, n).is_empty();
    match pairs.iter().flat_map(|(u, d)| [u, d]).find(missing) {
        Some(wanted) => Err(missing_name(file, "surface", wanted, &names)),
        None => volar_aero::operx::named_pairs(mesh, pairs),
    }
}

/// The design variables `names` (AVL's DELDES) of the configuration `file`
/// (as given) with the values `given` by name, zero for the rest (T2984).
///
/// # Errors
/// The first name it doesn't have, with its value and [`no_design`]'s words.
pub fn design_values(
    file: &str,
    names: &[&str],
    given: &[(String, f64)],
) -> Result<Vec<f64>, (String, f64, String)> {
    let mut deldes = vec![0.0; names.len()];
    for (wanted, value) in given {
        match names.iter().position(|d| d == wanted) {
            Some(i) => deldes[i] = *value,
            None => return Err((wanted.clone(), *value, no_design(file, wanted, names))),
        }
    }
    Ok(deldes)
}

fn missing_name(file: &str, kind: &str, wanted: &str, names: &[&str]) -> String {
    let list = if names.is_empty() {
        "it has none".to_string()
    } else {
        format!("its {kind}s: {}", names.join(", "))
    };
    let hint = volar_io::sweep::name_hint(wanted, names);
    format!("{file} has no {kind} named {wanted:?} ({list}){hint}")
}
