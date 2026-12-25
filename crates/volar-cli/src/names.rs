//! The refusals of a control or design variable that a model doesn't have
//! (T2978): the names it has, and the one meant when the name given is in
//! another case or a letter or two off.

/// That the configuration `file` (as given) has no control named `wanted`,
/// but `names`.
pub fn no_control(file: &str, wanted: &str, names: &[&str]) -> String {
    missing(file, "control", wanted, names)
}

/// That the configuration `file` (as given) has no design variable named
/// `wanted`, but `names`.
pub fn no_design(file: &str, wanted: &str, names: &[&str]) -> String {
    missing(file, "design variable", wanted, names)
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

fn missing(file: &str, kind: &str, wanted: &str, names: &[&str]) -> String {
    let list = if names.is_empty() {
        "it has none".to_string()
    } else {
        format!("its {kind}s: {}", names.join(", "))
    };
    let hint = volar_io::sweep::name_hint(wanted, names);
    format!("{file} has no {kind} named {wanted:?} ({list}){hint}")
}
