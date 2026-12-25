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

fn missing(file: &str, kind: &str, wanted: &str, names: &[&str]) -> String {
    let list = if names.is_empty() {
        "it has none".to_string()
    } else {
        format!("its {kind}s: {}", names.join(", "))
    };
    let hint = volar_io::sweep::name_hint(wanted, names);
    format!("{file} has no {kind} named {wanted:?} ({list}){hint}")
}
