//! `volar compare FIRST SECOND` (T2960): the differences of two `volar solve
//! --json` files, such as two versions of an airplane's, as the VS Code
//! extension's results panel shows them (T2901): each number of the first
//! file, the second's and the change from the second to the first. Surfaces
//! go together by name, their strips by their place on the surface (AVL
//! numbers strips through the whole airplane, T2958).

use std::fmt::Write as _;

use serde_json::Value;

/// The numbers of a surface that `volar compare` shows, by their JSON keys.
const SURFACE_KEYS: [&str; 8] = ["area", "CL", "CD", "CY", "Cl", "Cm", "Cn", "CL_surface"];

/// The numbers of a strip that `--strips` shows, by their JSON keys.
const STRIP_KEYS: [&str; 4] = ["cl", "c_cl", "cd", "cm_c4"];

/// The run cases of a `volar solve --json` file's `text`; `name` is the file's.
pub fn cases_of(name: &str, text: &str) -> Result<Vec<Value>, String> {
    let whole: Value =
        serde_json::from_str(text).map_err(|e| format!("{name} is not a JSON file: {e}"))?;
    let cases = match whole.get("cases") {
        Some(Value::Array(c)) if !c.is_empty() => c.clone(),
        Some(Value::Array(_)) => return Err(format!("{name} holds no solved run case")),
        _ => return Err(format!("{name} is not a `volar solve --json` file")),
    };
    // The keys that only a solve's cases have together.
    let solved = |c: &Value| {
        c["case"].is_u64()
            && ["state", "totals"].iter().all(|k| c[*k].is_object())
            && ["controls", "surfaces"].iter().all(|k| c[*k].is_array())
    };
    if !cases.iter().all(solved) {
        return Err(format!("{name} is not a `volar solve --json` file"));
    }
    Ok(cases)
}

/// The cases to compare, by their places in the two files: the one case of
/// each file whatever their numbers, else those of the same number, in the
/// first file's order; with `only`, that number's alone.
pub fn pairs(
    first: &[Value],
    second: &[Value],
    only: Option<usize>,
) -> Result<Vec<(usize, usize)>, String> {
    let number = |c: &Value| c["case"].as_u64().unwrap_or(0) as usize;
    let find = |cases: &[Value], n: usize| cases.iter().position(|c| number(c) == n);
    if let Some(n) = only {
        return match (find(first, n), find(second, n)) {
            (Some(a), Some(b)) => Ok(vec![(a, b)]),
            (None, _) => Err(format!("the first file has no run case {n}")),
            (_, None) => Err(format!("the second file has no run case {n}")),
        };
    }
    if first.len() == 1 && second.len() == 1 {
        return Ok(vec![(0, 0)]);
    }
    let both: Vec<_> = first
        .iter()
        .enumerate()
        .filter_map(|(a, c)| find(second, number(c)).map(|b| (a, b)))
        .collect();
    if both.is_empty() {
        return Err("the two files have no run case of the same number".to_string());
    }
    Ok(both)
}

/// `x` with 5 decimals, never as `-0.00000`.
fn fixed(x: f64) -> String {
    let s = format!("{x:.5}");
    if s.trim_start_matches(['-', '0', '.']).is_empty() {
        s.trim_start_matches('-').to_string()
    } else {
        s
    }
}

/// The change from `b` to `a` with its sign, blank when it rounds to zero or
/// a number isn't finite.
fn change(a: f64, b: f64) -> String {
    if !(a - b).is_finite() {
        return String::new();
    }
    let s = fixed(a - b);
    if s.trim_matches(['0', '.']).is_empty() {
        String::new()
    } else if s.starts_with('-') {
        s
    } else {
        format!("+{s}")
    }
}

/// A number of a JSON object, NaN for a value that isn't one (a NaN or an
/// infinite value is written as text), `None` for a missing key.
fn value(v: &Value) -> Option<f64> {
    match v {
        Value::Null => None,
        v => Some(v.as_f64().unwrap_or(f64::NAN)),
    }
}

/// A line `name first second change`; a number that only one file has stands alone.
fn row(out: &mut String, name: &str, a: Option<f64>, b: Option<f64>) {
    let text = |x: Option<f64>| x.map_or_else(|| "-".to_string(), fixed);
    let d = match (a, b) {
        (Some(a), Some(b)) => change(a, b),
        _ => String::new(),
    };
    let line = format!("  {name:<16}{:>12}{:>12}{d:>12}", text(a), text(b));
    let _ = writeln!(out, "{}", line.trim_end());
}

/// Two lists of named objects, as pairs of places: each name's first with the
/// other's first, its second with the second.
fn by_name(a: &[Value], b: &[Value]) -> (Vec<(usize, Option<usize>)>, Vec<usize>) {
    let mut left: Vec<usize> = (0..b.len()).collect();
    let found = a
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let at = left.iter().position(|&k| b[k]["name"] == x["name"]);
            (i, at.map(|at| left.remove(at)))
        })
        .collect();
    (found, left)
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn name_of(v: &Value) -> &str {
    v["name"].as_str().unwrap_or("?")
}

/// The comparison of run case `a` with run case `b`, as text; `strips` adds
/// each strip's lines.
pub fn text(a: &Value, b: &Value, strips: bool) -> String {
    let mut out = String::new();
    let heading = |c: &Value| {
        format!(
            "{}, run case {}: {}",
            c["configuration"].as_str().unwrap_or("").trim(),
            c["case"],
            c["title"].as_str().unwrap_or("").trim()
        )
    };
    let _ = writeln!(out, "first:  {}\nsecond: {}", heading(a), heading(b));
    let head = |out: &mut String, title: &str| {
        let _ = writeln!(
            out,
            "\n{title:<18}{:>12}{:>12}{:>12}",
            "first", "second", "change"
        );
    };
    // An object's numbers, the first file's keys in order, then the second's own.
    for (title, key) in [("State", "state"), ("Totals", "totals")] {
        head(&mut out, title);
        let (x, y) = (&a[key], &b[key]);
        let own = x.as_object().into_iter().flatten().map(|(k, _)| k);
        let more = y.as_object().into_iter().flatten().map(|(k, _)| k);
        for k in own.chain(more.filter(|k| x.get(k.as_str()).is_none())) {
            row(&mut out, k, value(&x[k.as_str()]), value(&y[k.as_str()]));
        }
    }
    for (title, key) in [
        ("Controls (deg)", "controls"),
        ("Design variables", "designs"),
    ] {
        let (x, y) = (list(&a[key]), list(&b[key]));
        if x.is_empty() && y.is_empty() {
            continue;
        }
        head(&mut out, title);
        let (found, left) = by_name(x, y);
        for (i, k) in found {
            let other = k.and_then(|k| value(&y[k]["deflection"]));
            row(&mut out, name_of(&x[i]), value(&x[i]["deflection"]), other);
        }
        for k in left {
            row(&mut out, name_of(&y[k]), None, value(&y[k]["deflection"]));
        }
    }
    let (x, y) = (list(&a["surfaces"]), list(&b["surfaces"]));
    let (found, left) = by_name(x, y);
    let mut alone = Vec::new();
    for (i, k) in found {
        let Some(k) = k else {
            alone.push(name_of(&x[i]));
            continue;
        };
        head(&mut out, name_of(&x[i]));
        for key in SURFACE_KEYS {
            row(&mut out, key, value(&x[i][key]), value(&y[k][key]));
        }
        let (s, t) = (list(&x[i]["strips"]), list(&y[k]["strips"]));
        if s.len() != t.len() {
            let _ = writeln!(
                out,
                "  strips not compared: {} in the first, {} in the second",
                s.len(),
                t.len()
            );
        } else if strips {
            strip_table(&mut out, s, t);
        }
    }
    let rest: Vec<&str> = left.iter().map(|&k| name_of(&y[k])).collect();
    for (names, file) in [(alone, "first"), (rest, "second")] {
        if !names.is_empty() {
            let _ = writeln!(out, "\nOnly in the {file}: {}", names.join(", "));
        }
    }
    out
}

/// The strips of a surface, `s` with `t`: each number and its change.
fn strip_table(out: &mut String, s: &[Value], t: &[Value]) {
    let _ = write!(out, "\n  {:>5}{:>10}", "strip", "Yle");
    for key in STRIP_KEYS {
        let _ = write!(out, "{key:>10}{:>10}", "change");
    }
    out.push('\n');
    for (j, (p, q)) in s.iter().zip(t).enumerate() {
        let y = value(&p["Yle"]).unwrap_or(f64::NAN);
        let mut line = format!("  {:>5}{:>10}", j + 1, fixed(y));
        for key in STRIP_KEYS {
            let (u, v) = (value(&p[key]), value(&q[key]));
            let (u, v) = (u.unwrap_or(f64::NAN), v.unwrap_or(f64::NAN));
            let _ = write!(line, "{:>10}{:>10}", fixed(u), change(u, v));
        }
        let _ = writeln!(out, "{}", line.trim_end());
    }
}
