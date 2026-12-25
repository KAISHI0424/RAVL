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
    Ok(*slot(&mut copy, path).map_err(|r| r.message)?)
}

/// The path of `avl` that `path` is meant for when [`model_value`] refuses
/// it (T2922): each name or word its refusal has another for replaced, until
/// the path names a value; none when a step has no such word.
#[must_use]
pub fn path_meant(avl: &AvlFile, path: &str) -> Option<String> {
    let mut copy = avl.clone();
    let mut meant = path.to_string();
    // The surface, the section, the control and the key: four words at most.
    for _ in 0..4 {
        meant = slot(&mut copy, &meant).err()?.meant?;
        if slot(&mut copy, &meant).is_ok() {
            return Some(meant);
        }
    }
    None
}

/// Sets the value `path` names in `avl` to `value`, as editing that number
/// in the file by hand would (written back with
/// [`super::write_avl`], the files are the same).
///
/// # Errors
/// The reason, naming the path, when it names no value; `avl` is then
/// unchanged.
pub fn set_model_value(avl: &mut AvlFile, path: &str, value: f64) -> Result<(), String> {
    *slot(avl, path).map_err(|r| r.message)? = value;
    Ok(())
}

/// Whether `path` is a model path rather than a run-case name: a header
/// key, or anything with a dot.
pub fn is_model_path(path: &str) -> bool {
    HEADER_KEYS.contains(&path) || path.contains('.')
}

/// Why a path names no value.
struct Refusal {
    message: String,
    /// The path with the word meant in the place of the wrong one (T2922).
    meant: Option<String>,
}

impl From<String> for Refusal {
    fn from(message: String) -> Self {
        Refusal {
            message,
            meant: None,
        }
    }
}

/// The refusal `message` of a path whose end `rest` starts with `word`,
/// ending in the word `key` meant for it, if any (T2610).
fn refusal(message: &str, path: &str, rest: &str, word: &str, key: Option<String>) -> Refusal {
    let start = &path[..path.len() - rest.len()];
    Refusal {
        message: format!("{message}{}", meant(key.clone())),
        meant: key.map(|k| format!("{start}{k}{}", &rest[word.len()..])),
    }
}

fn slot<'a>(avl: &'a mut AvlFile, path: &str) -> Result<&'a mut f64, Refusal> {
    if let Some(k) = HEADER_KEYS.iter().position(|h| *h == path) {
        let h = &mut avl.header;
        return Ok(match k {
            0 => &mut h.mach,
            1 => &mut h.sref,
            2 => &mut h.cref,
            3 => &mut h.bref,
            4..=6 => &mut h.xyz_ref[k - 4],
            7 if h.izsym == 0 => {
                return Err(
                    format!("`{path}`: the file has no ground plane (its iZsym is 0)").into(),
                );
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
        0 => {
            let (word, name) = start_meant(avl, path).unzip();
            let message = format!(
                "`{path}` names no header value ({}), SURFACE or BODY",
                HEADER_KEYS.join(", ")
            );
            Err(refusal(&message, path, path, word.unwrap_or(""), name))
        }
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
            )
            .into())
        }
    }
}

fn starts_block(path: &str, name: &str) -> bool {
    !name.is_empty() && path.len() > name.len() + 1 && path.starts_with(name) && {
        path.as_bytes()[name.len()] == b'.'
    }
}

/// How many letters `a` must have changed, added, dropped or swapped with
/// their neighbour to read `b`, in any case (T2610).
fn letters_off(a: &str, b: &str) -> usize {
    let lower = |s: &str| -> Vec<char> { s.chars().flat_map(char::to_lowercase).collect() };
    let (a, b) = (lower(a), lower(b));
    let mut rows: Vec<Vec<usize>> = vec![(0..=b.len()).collect()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let mut least = (rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]))
                .min(rows[i - 1][j] + 1)
                .min(row[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                least = least.min(rows[i - 2][j - 2] + 1);
            }
            row.push(least);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}

/// The names of `names` nearest the word beside them, each with that word,
/// and how many letters off they are (T2610): in another case, or a letter
/// off (two from six letters on).
fn nearest<'a>(
    names: impl Iterator<Item = (&'a str, &'a str)>,
) -> Option<(usize, Vec<(&'a str, &'a str)>)> {
    let mut best: Option<(usize, Vec<(&str, &str)>)> = None;
    for (word, name) in names {
        let off = letters_off(word, name);
        let most = match word.chars().count() {
            0..=2 => 0,
            3..=5 => 1,
            _ => 2,
        };
        if name.is_empty() || word == name || off > most {
            continue;
        }
        match &mut best {
            Some((least, near)) if *least == off => {
                if near.iter().all(|(_, n)| *n != name) {
                    near.push((word, name));
                }
            }
            Some((least, _)) if *least < off => {}
            _ => best = Some((off, vec![(word, name)])),
        }
    }
    best
}

/// The one name [`nearest`] its word, after that word, or none when two are
/// as near.
pub(crate) fn name_meant<'a>(
    names: impl Iterator<Item = (&'a str, &'a str)>,
) -> Option<(&'a str, String)> {
    match nearest(names)?.1.as_slice() {
        [(word, name)] => Some((word, (*name).to_string())),
        _ => None,
    }
}

/// The name of `groups` meant by the word `name` in another case or a
/// letter or two off (T2921): the nearest, of the first group on a tie, and
/// none when that group has two as near.
pub(crate) fn meant_of(name: &str, groups: &[&[&str]]) -> Option<String> {
    let near = groups
        .iter()
        .filter_map(|g| nearest(g.iter().map(|n| (name, *n))))
        .min_by_key(|(off, _)| *off)?;
    match near.1.as_slice() {
        [(_, one)] => Some((*one).to_string()),
        _ => None,
    }
}

/// What a path that names nothing may start with (T2610), after the part of
/// the path it stands for: the header value in another case, or the surface
/// or body whose name is a letter or two off the part before one of the
/// path's dots.
fn start_meant<'a>(avl: &'a AvlFile, path: &'a str) -> Option<(&'a str, String)> {
    let header = HEADER_KEYS.iter().find(|k| k.eq_ignore_ascii_case(path));
    if let Some(k) = header {
        return Some((path, (*k).to_string()));
    }
    let heads = path.match_indices('.').map(|(dot, _)| &path[..dot]);
    let names: Vec<&str> = (avl.surfaces.iter().map(|s| s.name.as_str()))
        .chain(avl.bodies.iter().map(|b| b.name.as_str()))
        .collect();
    name_meant(heads.flat_map(|h| names.iter().map(move |n| (h, *n))))
}

/// The key of a `BODY` a word stands for (T2610), a `SURFACE`'s too: the key
/// in another case, or the everyday word or AVL's own label for it.
fn placement_word(word: &str) -> Option<&'static str> {
    let word = word.to_ascii_lowercase();
    if let Some(k) = BODY_KEYS.iter().find(|k| **k == word) {
        return Some(k);
    }
    Some(match word.as_str() {
        "x" | "dx" => "translate_x",
        "y" | "dy" => "translate_y",
        "z" | "dz" => "translate_z",
        "xscale" => "scale_x",
        "yscale" => "scale_y",
        "zscale" => "scale_z",
        "ydupl" | "yduplicate" => "ydup",
        _ => return None,
    })
}

/// The key of a `CONTROL` a word stands for (T2610).
fn control_word(word: &str) -> Option<&'static str> {
    let word = word.to_ascii_lowercase();
    if let Some(k) = CONTROL_KEYS.iter().find(|k| **k == word) {
        return Some(k);
    }
    Some(match word.as_str() {
        "cgain" => "gain",
        "hinge" | "x_hinge" => "xhinge",
        "x" => "hinge_x",
        "y" => "hinge_y",
        "z" => "hinge_z",
        "sign" | "sgn" => "sgndup",
        _ => return None,
    })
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

/// The key of `keys` that `word` is a letter or two off (T2925).
fn key_near(word: &str, keys: &[&str]) -> Option<String> {
    meant_of(word, &[keys])
}

/// The end of a refusal that knows what was meant.
pub(crate) fn meant(key: Option<String>) -> String {
    key.map_or_else(String::new, |k| format!("; did you mean `{k}`?"))
}

/// The key meant by a word after a surface's name: its own in another case or
/// by an everyday word, else a section's (`sectionK.chord`); else the nearest
/// of both that is a letter or two off (T2925).
fn surface_word(word: &str) -> Option<String> {
    let lower = word.to_ascii_lowercase();
    let own = SURFACE_KEYS.iter().find(|k| **k == lower).copied();
    let own = own
        .or_else(|| placement_word(word))
        .or(match lower.as_str() {
            "incidence" | "dainc" => Some("angle"),
            _ => None,
        });
    let section = |k: &str| format!("sectionK.{k}");
    own.map(str::to_string)
        .or_else(|| section_word(word).map(section))
        .or_else(|| {
            let near = meant_of(word, &[&SURFACE_KEYS, &SECTION_KEYS])?;
            Some(if SURFACE_KEYS.contains(&near.as_str()) {
                near
            } else {
                section(&near)
            })
        })
}

/// The `sectionK` meant by the part of a path between a surface's name and
/// the next dot (T2925), after that part: `Section2`, `sction2`, `sec2`, `2`.
fn section_meant(rest: &str) -> Option<(&str, String)> {
    let (part, _) = rest.split_once('.')?;
    let word = part.trim_end_matches(|c: char| c.is_ascii_digit());
    let number = &part[word.len()..];
    let meant = matches!(word.to_ascii_lowercase().as_str(), "" | "sec" | "sect")
        || meant_of(word, &[&["section"]]).is_some();
    (meant && !number.is_empty()).then(|| (part, format!("section{number}")))
}

fn surface_slot<'a>(s: &'a mut Surface, path: &str, rest: &str) -> Result<&'a mut f64, Refusal> {
    if let Some(after) = rest.strip_prefix("section")
        && let Some((number, tail)) = after.split_once('.')
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit())
    {
        let count = s.sections.len();
        let k: usize = number.parse().unwrap_or(0);
        if k == 0 || k > count {
            return Err(format!("`{path}`: SURFACE {} has sections 1 to {count}", s.name).into());
        }
        return section_slot(&mut s.sections[k - 1], path, tail, k);
    }
    let name = s.name.clone();
    let k = key_index(&SURFACE_KEYS, rest).ok_or_else(|| {
        let message = format!(
            "`{path}`: `{rest}` is not a SURFACE key ({}, or sectionK.key)",
            SURFACE_KEYS.join(", ")
        );
        match section_meant(rest) {
            Some((part, section)) => refusal(&message, path, rest, part, Some(section)),
            None => refusal(&message, path, rest, rest, surface_word(rest)),
        }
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
) -> Result<&'a mut f64, Refusal> {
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
        let Some(at) = sec.controls.iter().position(|c| c.name == control) else {
            let names = sec.controls.iter().map(|c| (control, c.name.as_str()));
            let name = name_meant(names).map(|(_, name)| name);
            let message = format!("`{path}`: section {number} has no CONTROL `{control}`");
            return Err(refusal(&message, path, rest, control, name));
        };
        let c = &mut sec.controls[at];
        let k = key_index(&CONTROL_KEYS, key).ok_or_else(|| {
            let message = format!(
                "`{path}`: `{key}` is not a CONTROL key ({})",
                CONTROL_KEYS.join(", ")
            );
            let near = control_word(key).map(str::to_string);
            let near = near.or_else(|| key_near(key, &CONTROL_KEYS));
            refusal(&message, path, key, key, near)
        })?;
        return Ok(match k {
            0 => &mut c.gain,
            1 => &mut c.x_hinge,
            2..=4 => &mut c.hinge_axis[k - 2],
            _ => &mut c.sgn_dup,
        });
    }
    let message = format!(
        "`{path}`: `{rest}` is not a section key ({}, or CONTROL.key)",
        SECTION_KEYS.join(", ")
    );
    let near = section_word(rest).map(str::to_string);
    let near = near.or_else(|| key_near(rest, &SECTION_KEYS));
    Err(refusal(&message, path, rest, rest, near))
}

fn body_slot<'a>(b: &'a mut Body, path: &str, rest: &str) -> Result<&'a mut f64, Refusal> {
    let name = b.name.clone();
    let k = key_index(&BODY_KEYS, rest).ok_or_else(|| {
        let message = format!(
            "`{path}`: `{rest}` is not a BODY key ({})",
            BODY_KEYS.join(", ")
        );
        let near = placement_word(rest).map(str::to_string);
        let near = near.or_else(|| key_near(rest, &BODY_KEYS));
        refusal(&message, path, rest, rest, near)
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
