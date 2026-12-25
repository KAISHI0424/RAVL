//! `volar compare FIRST SECOND` (T2960): the differences of two `volar solve
//! --json` files, such as two versions of an airplane's, as the VS Code
//! extension's results panel shows them (T2901): each number of the first
//! file, the second's and the change from the second to the first. Surfaces
//! go together by name, their strips by their place on the surface (AVL
//! numbers strips through the whole airplane, T2958). [`compared`] gives the
//! comparison as `--json` prints it (T2964), and [`text`] writes that out.

use std::fmt::Write as _;

use serde_json::{Map, Value, json};

/// The numbers of a surface that `volar compare` shows, by their JSON keys.
const SURFACE_KEYS: [&str; 8] = ["area", "CL", "CD", "CY", "Cl", "Cm", "Cn", "CL_surface"];

/// The numbers of a strip that `--strips` shows, by their JSON keys.
const STRIP_KEYS: [&str; 4] = ["cl", "c_cl", "cd", "cm_c4"];

/// The run cases of a `volar solve --json` file's `text`; `name` is the file's.
pub fn cases_of(name: &str, text: &str) -> Result<Vec<Value>, String> {
    let whole: Value =
        serde_json::from_str(text).map_err(|e| format!("{name} is not a JSON file: {e}"))?;
    let wrong = format!("{name} is not a `volar solve --json` file");
    match whole.get("cases") {
        Some(Value::Array(c)) if c.is_empty() => Err(format!("{name} holds no solved run case")),
        Some(Value::Array(c)) if are_solved(c) => Ok(c.clone()),
        _ => Err(wrong),
    }
}

/// Whether each of `cases` is a run case as `volar solve --json` gives it.
pub fn are_solved(cases: &[Value]) -> bool {
    // The keys that only a solve's cases have together.
    let solved = |c: &Value| {
        c["case"].is_u64()
            && ["state", "totals"].iter().all(|k| c[*k].is_object())
            && ["controls", "surfaces"].iter().all(|k| c[*k].is_array())
    };
    cases.iter().all(solved)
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

/// One number of two objects as `{"first", "second", "change"}`: null where
/// a file doesn't have it, and no change unless both are finite numbers.
fn pair(a: &Value, b: &Value) -> Value {
    let change = match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => json!(a - b),
        _ => Value::Null,
    };
    json!({ "first": a, "second": b, "change": change })
}

/// The numbers `keys` of two objects, each as a [`pair`].
fn numbers<'a>(a: &Value, b: &Value, keys: impl Iterator<Item = &'a str>) -> Map<String, Value> {
    keys.map(|k| (k.to_string(), pair(&a[k], &b[k]))).collect()
}

/// Every number of two objects, those of the second only too.
fn all_numbers(a: &Value, b: &Value) -> Value {
    let keys = |v: &'_ Value| -> Vec<String> {
        v.as_object()
            .into_iter()
            .flatten()
            .map(|(k, _)| k.clone())
            .collect()
    };
    let both = [keys(a), keys(b)].concat();
    Value::Object(numbers(a, b, both.iter().map(String::as_str)))
}

/// Two lists of named objects, as pairs of places: each name's first with the
/// other's first, its second with the second; then the second list's others.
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

/// The deflections of two lists of controls or design variables.
fn deflections(a: &Value, b: &Value) -> Value {
    let (a, b) = (list(a), list(b));
    let one = |x: &Value, y: &Value, name: &Value| {
        let mut row = pair(&x["deflection"], &y["deflection"]);
        row["name"] = name.clone();
        row
    };
    let (found, left) = by_name(a, b);
    let of_first = found.into_iter().map(|(i, k)| {
        let other = k.map_or(&Value::Null, |k| &b[k]);
        one(&a[i], other, &a[i]["name"])
    });
    let of_second = left
        .into_iter()
        .map(|k| one(&Value::Null, &b[k], &b[k]["name"]));
    of_first.chain(of_second).collect()
}

/// The comparison of run case `a` with run case `b`; `strips` adds each
/// strip's numbers, where a surface has as many strips in both.
pub fn compared(a: &Value, b: &Value, strips: bool) -> Value {
    let from = |c: &Value| json!({ "case": c["case"], "configuration": c["configuration"], "title": c["title"] });
    let (x, y) = (list(&a["surfaces"]), list(&b["surfaces"]));
    let (found, left) = by_name(x, y);
    let mut surfaces = Vec::new();
    let mut alone = Vec::new();
    for (i, k) in found {
        let Some(k) = k else {
            alone.push(x[i]["name"].clone());
            continue;
        };
        let mut one = numbers(&x[i], &y[k], SURFACE_KEYS.into_iter());
        one.insert("name".into(), x[i]["name"].clone());
        let (s, t) = (list(&x[i]["strips"]), list(&y[k]["strips"]));
        let counts = json!({ "first": s.len(), "second": t.len() });
        one.insert("strip_counts".into(), counts);
        if strips && s.len() == t.len() {
            let rows = s.iter().zip(t).map(|(p, q)| {
                let mut row = numbers(p, q, STRIP_KEYS.into_iter());
                row.insert("Yle".into(), p["Yle"].clone());
                Value::Object(row)
            });
            one.insert("strips".into(), rows.collect());
        }
        surfaces.push(Value::Object(one));
    }
    let rest: Vec<&Value> = left.iter().map(|&k| &y[k]["name"]).collect();
    json!({
        "first": from(a),
        "second": from(b),
        "state": all_numbers(&a["state"], &b["state"]),
        "totals": all_numbers(&a["totals"], &b["totals"]),
        "controls": deflections(&a["controls"], &b["controls"]),
        "designs": deflections(&a["designs"], &b["designs"]),
        "surfaces": surfaces,
        "only_first": alone,
        "only_second": rest,
    })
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

/// A number with 5 decimals, `-` when its file doesn't have it, and the text
/// that stands for a NaN or an infinite one.
fn number(v: &Value) -> String {
    match v {
        Value::Null => "-".to_string(),
        Value::String(s) => s.clone(),
        v => fixed(v.as_f64().unwrap_or(f64::NAN)),
    }
}

/// A [`pair`]'s change with its sign, blank when it rounds to zero or there
/// is none.
fn change(pair: &Value) -> String {
    let Some(d) = pair["change"].as_f64() else {
        return String::new();
    };
    let s = fixed(d);
    if s.trim_matches(['0', '.']).is_empty() {
        String::new()
    } else if s.starts_with('-') {
        s
    } else {
        format!("+{s}")
    }
}

/// A line `name first second change`.
fn row(out: &mut String, name: &str, pair: &Value) {
    let (a, b) = (number(&pair["first"]), number(&pair["second"]));
    let line = format!("  {name:<16}{a:>12}{b:>12}{:>12}", change(pair));
    let _ = writeln!(out, "{}", line.trim_end());
}

/// A table's title and the names of its columns.
fn head(out: &mut String, title: &str) {
    let _ = writeln!(
        out,
        "\n{title:<18}{:>12}{:>12}{:>12}",
        "first", "second", "change"
    );
}

fn text_of(v: &Value) -> &str {
    v.as_str().unwrap_or("").trim()
}

/// A comparison ([`compared`]) as text.
pub fn text(c: &Value) -> String {
    let mut out = String::new();
    for (of, label) in [("first", "first: "), ("second", "second:")] {
        let (name, title) = (text_of(&c[of]["configuration"]), text_of(&c[of]["title"]));
        let _ = writeln!(out, "{label} {name}, run case {}: {title}", c[of]["case"]);
    }
    for (title, key) in [("State", "state"), ("Totals", "totals")] {
        head(&mut out, title);
        for (name, pair) in c[key].as_object().into_iter().flatten() {
            row(&mut out, name, pair);
        }
    }
    for (title, key) in [
        ("Controls (deg)", "controls"),
        ("Design variables", "designs"),
    ] {
        if !list(&c[key]).is_empty() {
            head(&mut out, title);
        }
        for pair in list(&c[key]) {
            row(&mut out, text_of(&pair["name"]), pair);
        }
    }
    for s in list(&c["surfaces"]) {
        head(&mut out, text_of(&s["name"]));
        for key in SURFACE_KEYS {
            row(&mut out, key, &s[key]);
        }
        let (n, m) = (&s["strip_counts"]["first"], &s["strip_counts"]["second"]);
        if n != m {
            let _ = writeln!(
                out,
                "  strips not compared: {n} in the first, {m} in the second"
            );
        }
        if !list(&s["strips"]).is_empty() {
            strip_table(&mut out, list(&s["strips"]));
        }
    }
    for (key, file) in [("only_first", "first"), ("only_second", "second")] {
        let names: Vec<&str> = list(&c[key]).iter().map(text_of).collect();
        if !names.is_empty() {
            let _ = writeln!(out, "\nOnly in the {file}: {}", names.join(", "));
        }
    }
    out
}

/// The strips of a surface: each number of the first file and its change.
fn strip_table(out: &mut String, strips: &[Value]) {
    let _ = write!(out, "\n  {:>5}{:>10}", "strip", "Yle");
    for key in STRIP_KEYS {
        let _ = write!(out, "{key:>10}{:>10}", "change");
    }
    out.push('\n');
    for (j, s) in strips.iter().enumerate() {
        let mut line = format!("  {:>5}{:>10}", j + 1, number(&s["Yle"]));
        for key in STRIP_KEYS {
            let first = number(&s[key]["first"]);
            let _ = write!(line, "{first:>10}{:>10}", change(&s[key]));
        }
        let _ = writeln!(out, "{}", line.trim_end());
    }
}
