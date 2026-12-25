//! T2969: the crates that compute VOLAR's numbers call `volar_math::Portable`'s
//! sines, logarithms and the like, not `f64`'s own, whose last digit depends on
//! the computer's math library.

use std::path::{Path, PathBuf};

use volar_testdata::workspace_root;

/// `f64`'s functions that the system's math library computes.
const OWN: [&str; 25] = [
    "sin", "cos", "tan", "asin", "acos", "atan", "atan2", "sin_cos", "sinh", "cosh", "tanh",
    "asinh", "acosh", "atanh", "exp", "exp2", "exp_m1", "ln", "ln_1p", "log2", "log10", "log",
    "cbrt", "hypot", "powf",
];

/// The line numbers of `text` with a call of one of [`OWN`], as a method or
/// as `f64::NAME`, outside comments.
fn own_calls(text: &str) -> Vec<usize> {
    let calls = |line: &str| {
        OWN.iter().any(|f| {
            let method = line.match_indices(&format!(".{f}(")).any(|(at, _)| {
                // A logger's `.log(` has text in it.
                *f != "log"
                    || !line[at..].starts_with(".log(format!") && !line[..at].ends_with("self")
            });
            let path = line.match_indices(&format!("f64::{f}")).any(|(at, m)| {
                let after = line[at + m.len()..].chars().next();
                !after.is_some_and(|c| c.is_alphanumeric() || c == '_')
            });
            method || path
        })
    };
    let code = |line: &&str| !line.trim_start().starts_with("//");
    text.lines()
        .enumerate()
        .filter(|(_, l)| code(l) && calls(l))
        .map(|(i, _)| i + 1)
        .collect()
}

fn rust_files(dir: &Path, into: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            rust_files(&p, into);
        } else if p.extension().is_some_and(|x| x == "rs") {
            into.push(p);
        }
    }
}

#[test]
fn the_solver_calls_the_portable_functions() {
    let root = workspace_root();
    let mut files = Vec::new();
    for krate in ["io", "geom", "aero", "dyn", "cli", "lsp"] {
        rust_files(&root.join(format!("crates/volar-{krate}/src")), &mut files);
    }
    rust_files(&root.join("python/volar-py/src"), &mut files);
    let (mut found, mut users) = (Vec::new(), 0);
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        users += usize::from(text.contains("use volar_math::Portable;"));
        let name = f.strip_prefix(&root).unwrap().display();
        found.extend(own_calls(&text).into_iter().map(|l| format!("{name}:{l}")));
    }
    assert!(users >= 40, "only {users} files use volar_math");
    assert!(
        found.is_empty(),
        "f64's own functions: {}",
        found.join(", ")
    );
}

#[test]
fn finds_every_way_to_call_them() {
    let text = "\
let a = x.sin();
// x.sin()
let b = x.psin();
let c = f64::ln(x) + y;
v.iter().map(|x| x.powf(2.0));
v.iter().copied().map(f64::hypot);
let d = f64::log10;
self.log(format!(\"{x}\"));
let e = f64::expected();
let f = x.log(2.0);
let g = x.sqrt().abs();
";
    assert_eq!(own_calls(text), [1, 4, 5, 6, 7, 10]);
}
