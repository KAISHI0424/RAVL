//! Model paths (T796, improvement plan B4c): a sweep file's parameter can
//! name a value of the `.avl` file itself, such as `WING.section2.chord`,
//! and [`set_model_value`] writes it into a parsed [`AvlFile`], as editing
//! that number in the file by hand would. A VOLAR addition: AVL has no
//! sweep files.
//!
//! The paths (names as written in the file, case-sensitive):
//!
//! - header values: `Mach`, `Sref`, `Cref`, `Bref`, `Xref`, `Yref`,
//!   `Zref`, `Zsym` (only with a nonzero `iZsym`, T2775), `CDp` (only with
//!   a `CDp` line);
//! - `SURFACE.key` with key `angle`, `cspace`, `ydup` (only for a surface
//!   with `YDUPLICATE`), `scale_x`, `scale_y`, `scale_z`, `translate_x`,
//!   `translate_y`, `translate_z`;
//! - `SURFACE.sectionK.key` (K from 1, file order) with key `xle`, `yle`,
//!   `zle`, `chord`, `ainc`, `claf`;
//! - `SURFACE.sectionK.CONTROL.key` with key `gain`, `xhinge`, `hinge_x`,
//!   `hinge_y`, `hinge_z`, `sgndup` (the section's own `CONTROL` line);
//! - `BODY.key` with key `ydup` (only with `YDUPLICATE`), `scale_x`,
//!   `scale_y`, `scale_z`, `translate_x`, `translate_y`, `translate_z`.
//!
//! [`key_meaning`] says what each key names (T2278).
//!
//! A surface or body name may hold dots and blanks: the path starts with
//! the whole name. A name that two blocks share, or that starts another
//! block's path, is refused as ambiguous.

use super::model::{AvlFile, Body, Section, Surface};

/// The header values a path can name, in [`set_model_value`]'s order.
pub const HEADER_KEYS: [&str; 9] = [
    "Mach", "Sref", "Cref", "Bref", "Xref", "Yref", "Zref", "Zsym", "CDp",
];

/// The keys of a `SURFACE` path.
pub const SURFACE_KEYS: [&str; 9] = [
    "angle",
    "cspace",
    "ydup",
    "scale_x",
    "scale_y",
    "scale_z",
    "translate_x",
    "translate_y",
    "translate_z",
];

/// The keys of a `SURFACE.sectionK` path.
pub const SECTION_KEYS: [&str; 6] = ["xle", "yle", "zle", "chord", "ainc", "claf"];

/// The keys of a `SURFACE.sectionK.CONTROL` path.
pub const CONTROL_KEYS: [&str; 6] = ["gain", "xhinge", "hinge_x", "hinge_y", "hinge_z", "sgndup"];

/// The keys of a `BODY` path.
pub const BODY_KEYS: [&str; 7] = [
    "ydup",
    "scale_x",
    "scale_y",
    "scale_z",
    "translate_x",
    "translate_y",
    "translate_z",
];

/// What the value a model path names is (T2278), by its header key or its
/// last key (a surface's and a body's `ydup`, `scale_*` and `translate_*`
/// mean the same), in the words of AVL's user guide; lengths are in the
/// file's units. `None` for a path with no such key.
///
/// ```
/// use volar_io::avl::key_meaning;
/// assert_eq!(key_meaning("Sref"), Some("the reference area (Sref)"));
/// assert_eq!(
///     key_meaning("WING.section2.ainc"),
///     Some("the section's incidence angle, in degrees (Ainc)")
/// );
/// assert_eq!(key_meaning("WING.nope"), None);
/// ```
#[must_use]
pub fn key_meaning(path: &str) -> Option<&'static str> {
    if let Some(m) = header_meaning(path) {
        return Some(m);
    }
    let key = path.rsplit('.').next()?;
    Some(match key {
        "angle" => "the incidence angle added to every section of the surface, in degrees (ANGLE)",
        "cspace" => "the chordwise vortex spacing parameter (Cspace)",
        "ydup" => "the y of the plane the YDUPLICATE image is reflected about",
        "scale_x" => "the x scale factor (SCALE)",
        "scale_y" => "the y scale factor (SCALE)",
        "scale_z" => "the z scale factor (SCALE)",
        "translate_x" => "the x offset (TRANSLATE)",
        "translate_y" => "the y offset (TRANSLATE)",
        "translate_z" => "the z offset (TRANSLATE)",
        "xle" => "the x of the section's leading edge (Xle)",
        "yle" => "the y of the section's leading edge (Yle)",
        "zle" => "the z of the section's leading edge (Zle)",
        "chord" => "the section's chord (Chord)",
        "ainc" => "the section's incidence angle, in degrees (Ainc)",
        "claf" => "the section's lift-slope factor (CLAF)",
        "gain" => "the control's deflection per unit of the control variable (gain)",
        "xhinge" => "the hinge's x over the chord (Xhinge)",
        "hinge_x" => "the x of the hinge axis vector (XYZhvec)",
        "hinge_y" => "the y of the hinge axis vector (XYZhvec)",
        "hinge_z" => "the z of the hinge axis vector (XYZhvec)",
        "sgndup" => "the sign of the deflection on the YDUPLICATE image (SgnDup)",
        _ => return None,
    })
}

/// [`key_meaning`] for the header keys.
fn header_meaning(key: &str) -> Option<&'static str> {
    Some(match key {
        "Mach" => "the default Mach number (Mach)",
        "Sref" => "the reference area (Sref)",
        "Cref" => "the reference chord (Cref)",
        "Bref" => "the reference span (Bref)",
        "Xref" => "the x of the moment reference point (Xref)",
        "Yref" => "the y of the moment reference point (Yref)",
        "Zref" => "the z of the moment reference point (Zref)",
        "Zsym" => "the z of the ground plane for IZsym (Zsym)",
        "CDp" => "the profile drag coefficient added to CD (CDp)",
        _ => return None,
    })
}

/// Every model path `avl` has (T1751), in file order: the header values
/// (`Zsym` only with a nonzero `iZsym`, `CDp` only with a `CDp` line), then each surface's keys (`ydup` only
/// with `YDUPLICATE`), its sections' keys (`claf` only with a `CLAF`
/// line) and their `CONTROL` keys, then each body's keys. A path that
/// [`model_value`] refuses (an ambiguous name) is left out, so each one
/// listed reads.
#[must_use]
pub fn model_paths(avl: &AvlFile) -> Vec<String> {
    paths_with(avl, |_| true)
}

/// The keys that leave the airplane's shape as it is: a surface's
/// chordwise spacing, a section's lift-curve factor and a control's gain
/// and its image's sign.
const NOT_SHAPE: [&str; 4] = ["cspace", "claf", "gain", "sgndup"];

/// The [`model_paths`] that change the airplane's shape (T2642): where its
/// surfaces, sections, hinge lines and bodies are, and how long and how
/// twisted. The header's values are left out (Mach, the references, Zsym,
/// CDp), and so are `cspace`, `claf`, `gain` and `sgndup`.
#[must_use]
pub fn shape_paths(avl: &AvlFile) -> Vec<String> {
    paths_with(avl, |key| {
        !HEADER_KEYS.contains(&key) && !NOT_SHAPE.contains(&key)
    })
}

/// The model paths of the keys `keep` wants.
fn paths_with(avl: &AvlFile, keep: impl Fn(&str) -> bool) -> Vec<String> {
    let kept = |keys: &[&'static str]| -> Vec<&'static str> {
        keys.iter().copied().filter(|k| keep(k)).collect()
    };
    let mut all: Vec<String> = kept(&HEADER_KEYS).into_iter().map(String::from).collect();
    let (surface, section) = (kept(&SURFACE_KEYS), kept(&SECTION_KEYS));
    let (control, body) = (kept(&CONTROL_KEYS), kept(&BODY_KEYS));
    for s in &avl.surfaces {
        all.extend(surface.iter().map(|k| format!("{}.{k}", s.name)));
        for (n, sec) in s.sections.iter().enumerate() {
            let head = format!("{}.section{}", s.name, n + 1);
            all.extend(section.iter().map(|k| format!("{head}.{k}")));
            for c in &sec.controls {
                all.extend(control.iter().map(|k| format!("{head}.{}.{k}", c.name)));
            }
        }
    }
    for b in &avl.bodies {
        all.extend(body.iter().map(|k| format!("{}.{k}", b.name)));
    }
    let mut seen = std::collections::HashSet::new();
    all.into_iter()
        .filter(|p| seen.insert(p.clone()) && model_value(avl, p).is_ok())
        .collect()
}

/// The value `path` names in `avl`.
///
/// # Errors
/// The reason, naming the path, when it names no value (see the module
/// documentation for the paths).
pub fn model_value(avl: &AvlFile, path: &str) -> Result<f64, String> {
    let mut copy = avl.clone();
    Ok(*slot(&mut copy, path)?)
}

/// Sets the value `path` names in `avl` to `value`, as editing that number
/// in the file by hand would (written back with
/// [`super::write_avl`], the files are the same).
///
/// # Errors
/// The reason, naming the path, when it names no value; `avl` is then
/// unchanged.
pub fn set_model_value(avl: &mut AvlFile, path: &str, value: f64) -> Result<(), String> {
    *slot(avl, path)? = value;
    Ok(())
}

/// Whether `path` is a model path rather than a run-case name: a header
/// key, or anything with a dot.
pub fn is_model_path(path: &str) -> bool {
    HEADER_KEYS.contains(&path) || path.contains('.')
}

fn slot<'a>(avl: &'a mut AvlFile, path: &str) -> Result<&'a mut f64, String> {
    if let Some(k) = HEADER_KEYS.iter().position(|h| *h == path) {
        let h = &mut avl.header;
        return Ok(match k {
            0 => &mut h.mach,
            1 => &mut h.sref,
            2 => &mut h.cref,
            3 => &mut h.bref,
            4..=6 => &mut h.xyz_ref[k - 4],
            7 if h.izsym == 0 => {
                return Err(format!(
                    "`{path}`: the file has no ground plane (its iZsym is 0)"
                ));
            }
            7 => &mut h.zsym,
            _ => h
                .cdp
                .as_mut()
                .ok_or_else(|| format!("`{path}`: the file has no CDp line"))?,
        });
    }
    // Every block whose name starts the path, followed by a dot.
    let mut found: Vec<(bool, usize, usize)> = Vec::new();
    for (k, s) in avl.surfaces.iter().enumerate() {
        if starts_block(path, &s.name) {
            found.push((true, k, s.name.len()));
        }
    }
    for (k, b) in avl.bodies.iter().enumerate() {
        if starts_block(path, &b.name) {
            found.push((false, k, b.name.len()));
        }
    }
    match found.len() {
        0 => Err(format!(
            "`{path}` names no header value ({}), SURFACE or BODY",
            HEADER_KEYS.join(", ")
        )),
        1 => {
            let (is_surface, k, len) = found[0];
            let rest = &path[len + 1..];
            if is_surface {
                surface_slot(&mut avl.surfaces[k], path, rest)
            } else {
                body_slot(&mut avl.bodies[k], path, rest)
            }
        }
        _ => {
            let names: Vec<String> = found
                .iter()
                .map(|&(s, k, _)| {
                    if s {
                        format!("SURFACE {}", avl.surfaces[k].name)
                    } else {
                        format!("BODY {}", avl.bodies[k].name)
                    }
                })
                .collect();
            Err(format!(
                "`{path}` is ambiguous: it can start with {}",
                names.join(" or ")
            ))
        }
    }
}

fn starts_block(path: &str, name: &str) -> bool {
    !name.is_empty() && path.len() > name.len() + 1 && path.starts_with(name) && {
        path.as_bytes()[name.len()] == b'.'
    }
}

/// The section key a word stands for (T2605): the key in another case, or
/// the everyday word for it.
fn section_word(word: &str) -> Option<&'static str> {
    let word = word.to_ascii_lowercase();
    if let Some(k) = SECTION_KEYS.iter().find(|k| **k == word) {
        return Some(k);
    }
    Some(match word.as_str() {
        "x" => "xle",
        "y" => "yle",
        "z" => "zle",
        "c" => "chord",
        "angle" | "twist" | "incidence" => "ainc",
        _ => return None,
    })
}

/// The end of a refusal that knows what was meant.
fn meant(key: Option<String>) -> String {
    key.map_or_else(String::new, |k| format!("; did you mean `{k}`?"))
}

/// [`meant`] for a word after a surface's name: its own key in another case
/// or everyday word, else a section's key.
fn surface_hint(word: &str) -> String {
    let lower = word.to_ascii_lowercase();
    let own = SURFACE_KEYS.iter().find(|k| **k == lower).copied();
    let own = own.or(match lower.as_str() {
        "x" => Some("translate_x"),
        "y" => Some("translate_y"),
        "z" => Some("translate_z"),
        "incidence" => Some("angle"),
        _ => None,
    });
    meant(
        own.map(str::to_string)
            .or_else(|| section_word(word).map(|k| format!("sectionK.{k}"))),
    )
}

fn surface_slot<'a>(s: &'a mut Surface, path: &str, rest: &str) -> Result<&'a mut f64, String> {
    if let Some(after) = rest.strip_prefix("section")
        && let Some((number, tail)) = after.split_once('.')
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit())
    {
        let count = s.sections.len();
        let k: usize = number.parse().unwrap_or(0);
        if k == 0 || k > count {
            return Err(format!(
                "`{path}`: SURFACE {} has sections 1 to {count}",
                s.name
            ));
        }
        return section_slot(&mut s.sections[k - 1], path, tail, k);
    }
    let name = s.name.clone();
    let k = key_index(&SURFACE_KEYS, rest).ok_or_else(|| {
        format!(
            "`{path}`: `{rest}` is not a SURFACE key ({}, or sectionK.key){}",
            SURFACE_KEYS.join(", "),
            surface_hint(rest)
        )
    })?;
    Ok(match k {
        0 => &mut s.angle_deg,
        1 => &mut s.c_space,
        2 => s
            .y_duplicate
            .as_mut()
            .ok_or_else(|| format!("`{path}`: SURFACE {name} has no YDUPLICATE"))?,
        3..=5 => &mut s.scale[k - 3],
        _ => &mut s.translate[k - 6],
    })
}

fn section_slot<'a>(
    sec: &'a mut Section,
    path: &str,
    rest: &str,
    number: usize,
) -> Result<&'a mut f64, String> {
    if let Some(k) = key_index(&SECTION_KEYS, rest) {
        return Ok(match k {
            0..=2 => &mut sec.xle[k],
            3 => &mut sec.chord,
            4 => &mut sec.ainc_deg,
            _ => sec
                .claf
                .as_mut()
                .ok_or_else(|| format!("`{path}`: section {number} has no CLAF line"))?,
        });
    }
    if let Some((control, key)) = rest.rsplit_once('.') {
        let Some(c) = sec.controls.iter_mut().find(|c| c.name == control) else {
            return Err(format!(
                "`{path}`: section {number} has no CONTROL `{control}`"
            ));
        };
        let k = key_index(&CONTROL_KEYS, key).ok_or_else(|| {
            format!(
                "`{path}`: `{key}` is not a CONTROL key ({})",
                CONTROL_KEYS.join(", ")
            )
        })?;
        return Ok(match k {
            0 => &mut c.gain,
            1 => &mut c.x_hinge,
            2..=4 => &mut c.hinge_axis[k - 2],
            _ => &mut c.sgn_dup,
        });
    }
    Err(format!(
        "`{path}`: `{rest}` is not a section key ({}, or CONTROL.key){}",
        SECTION_KEYS.join(", "),
        meant(section_word(rest).map(str::to_string))
    ))
}

fn body_slot<'a>(b: &'a mut Body, path: &str, rest: &str) -> Result<&'a mut f64, String> {
    let name = b.name.clone();
    let k = key_index(&BODY_KEYS, rest).ok_or_else(|| {
        format!(
            "`{path}`: `{rest}` is not a BODY key ({})",
            BODY_KEYS.join(", ")
        )
    })?;
    Ok(match k {
        0 => b
            .y_duplicate
            .as_mut()
            .ok_or_else(|| format!("`{path}`: BODY {name} has no YDUPLICATE"))?,
        1..=3 => &mut b.scale[k - 1],
        _ => &mut b.translate[k - 4],
    })
}

fn key_index(keys: &[&str], key: &str) -> Option<usize> {
    keys.iter().position(|k| *k == key)
}
