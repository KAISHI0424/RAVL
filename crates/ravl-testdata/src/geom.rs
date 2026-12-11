//! Parser for the geometry dumps `reference/outputs/<case>/geom.txt`
//! (written by `tools/gen_geom_dumps.sh` with the driver
//! `tools/geomdump/geomdump.f`, T183-T300): AVL 3.52's own geometry after
//! `INPUT` and `ENCALC`, with 17 significant digits.
//!
//! Format, one row per line (all indices 1-based, as in AVL):
//!
//! ```text
//! # comment lines
//! FILE <ERROR 0/1> <NSURF> <NSTRIP> <NVOR> <NBODY> <NLNODE> <NCONTROL> <NDESIGN>
//! CTRL <n> <DNAME>
//! SURF <n> <IMAGS> <JFRST> <NJ> <IFRST> <NK> <name>
//! STRIP <j> <LSSURF> <IJFRST> <NVSTRP> <RLE1(3)> <RLE2(3)> <RLE(3)>
//!       <CHORD1> <CHORD2> <CHORD> <WSTRIP> <AINC1> <AINC2> <AINC>
//! VORT <i> <LVCOMP> <LVNC T/F> <LVALBE T/F> <RV1(3)> <RV2(3)> <RV(3)>
//!      <RC(3)> <RS(3)> <DXV> <CHORDV> <SLOPEC> <SLOPEV>
//! NORM <i> <ENC(3)> <ENV(3)>
//! GAIN <i> <n> <DCONTROL> <ENC_D(3)> <ENV_D(3)>   (only when not all zero)
//! SS <n> <SSURF> <CAVESURF>                  (T303: after SURF n)
//! FL <n> <LNCOMP> <LFWAKE> <LFALBE> <LFLOAD>  (T303: after SS n; flags T/F)
//! A <j> <IJFRST> <NVSTRP> <ESS(3)> <ENSY> <ENSZ> <XSREF> <YSREF> <ZSREF>
//!                                             (T303: after STRIP j)
//! DSGN <n> <GNAME>                                  (T302: design names)
//! G <j> <AINC_G(j,1:NDESIGN)>     (T302: after STRIP j, when not all zero)
//! NG <i> <n> <ENC_G(3)> <ENV_G(3)>   (T302: after vortex i, when not all zero)
//! BODY <ib> [<name>] <LFRST> <NL> <ELBDY> <SRFBDY> <VOLBDY>
//! NODE <l> <RL(3)> <RADL>
//! ```
//!
//! Other lines are `INPUT`'s own messages; they are kept as text. The parser
//! is strict: every row must have its exact field count, rows of a kind are
//! numbered 1, 2, ... in order, and their counts must equal the FILE line.

use crate::DataError;

/// One surface (`SURF` row).
#[derive(Debug, Clone, PartialEq)]
pub struct GeomSurface {
    /// `IMAGS`: 1, or -1 for a mirror image made by `YDUPLICATE`.
    pub imags: i32,
    /// First strip (`JFRST`, 1-based).
    pub first_strip: usize,
    /// Strip count (`NJ`).
    pub strips: usize,
    /// First vortex (`IFRST`, 1-based).
    pub first_vortex: usize,
    /// Chordwise vortex count (`NK`).
    pub chordwise: usize,
    /// Surface name (`STITLE`).
    pub name: String,
    /// Area and mean chord (`SSURF`, `CAVESURF`; `SS` row).
    pub area: f64,
    pub mean_chord: f64,
    /// Component (`LNCOMP`; `FL` row).
    pub component: usize,
    /// `LFWAKE`, `LFALBE`, `LFLOAD` (`FL` row).
    pub flags: [bool; 3],
}

/// One strip (`STRIP` row).
#[derive(Debug, Clone, PartialEq)]
pub struct GeomStrip {
    /// Surface of the strip (`LSSURF`, 1-based).
    pub surface: usize,
    /// First vortex (`IJFRST`, 1-based).
    pub first_vortex: usize,
    /// Vortex count (`NVSTRP`).
    pub vortices: usize,
    /// Leading edge at the left edge, right edge and middle (`RLE1`, `RLE2`, `RLE`).
    pub rle1: [f64; 3],
    pub rle2: [f64; 3],
    pub rle: [f64; 3],
    /// Chords at the left edge, right edge and middle (`CHORD1`, `CHORD2`, `CHORD`).
    pub chord1: f64,
    pub chord2: f64,
    pub chord: f64,
    /// Strip width (`WSTRIP`).
    pub width: f64,
    /// Incidence at the left edge, right edge and middle, radians (`AINC1`, `AINC2`, `AINC`).
    pub ainc1: f64,
    pub ainc2: f64,
    pub ainc: f64,
    /// ENCALC's spanwise axis (`ESS`; `A` row).
    pub ess: [f64; 3],
    /// Trefftz-plane normal (`ENSY`, `ENSZ`).
    pub ens: [f64; 2],
    /// Strip reference point (`XSREF`, `YSREF`, `ZSREF`).
    pub sref: [f64; 3],
    /// Incidence sensitivities to the design variables (`AINC_G`, `G`
    /// row; zeros when the dump has none for the strip, empty without
    /// design variables).
    pub ainc_g: Vec<f64>,
}

/// One horseshoe vortex (`VORT` and `NORM` rows).
#[derive(Debug, Clone, PartialEq)]
pub struct GeomVortex {
    /// Component index (`LVCOMP`).
    pub component: usize,
    /// `LVNC`: V.n = 0 is enforced at this control point.
    pub enforce_normal: bool,
    /// `LVALBE`: the control point sees the freestream alpha and beta.
    pub sees_freestream: bool,
    /// Bound leg's left and right ends and middle (`RV1`, `RV2`, `RV`).
    pub rv1: [f64; 3],
    pub rv2: [f64; 3],
    pub rv: [f64; 3],
    /// Control point (`RC`) and source point (`RS`).
    pub rc: [f64; 3],
    pub rs: [f64; 3],
    /// Element chord (`DXV`) and its strip's chord (`CHORDV`).
    pub dxv: f64,
    pub chordv: f64,
    /// Camber slopes at the control point and at the bound leg (`SLOPEC`, `SLOPEV`).
    pub slopec: f64,
    pub slopev: f64,
    /// Normals at the control point and at the vortex (`ENC`, `ENV`).
    pub enc: [f64; 3],
    pub env: [f64; 3],
}

/// Control gains of one vortex for one control (`GAIN` row).
#[derive(Debug, Clone, PartialEq)]
pub struct GeomGain {
    /// Vortex (1-based).
    pub vortex: usize,
    /// Control variable (1-based).
    pub control: usize,
    /// `DCONTROL(i, n)`: normal-angle change per unit control.
    pub dcontrol: f64,
    /// `ENC_D`, `ENV_D`: normal derivatives.
    pub enc_d: [f64; 3],
    pub env_d: [f64; 3],
}

/// Normal sensitivities of one vortex to one design variable (`NG` row).
#[derive(Debug, Clone, PartialEq)]
pub struct GeomDesignGain {
    /// Vortex (from 1).
    pub vortex: usize,
    /// Design variable (from 1).
    pub design: usize,
    pub enc_g: [f64; 3],
    pub env_g: [f64; 3],
}

/// One body (`BODY` row).
#[derive(Debug, Clone, PartialEq)]
pub struct GeomBody {
    /// Body name (`BTITLE`), as between the brackets.
    pub name: String,
    /// First source-line node (`LFRST`, 1-based) and node count (`NL`).
    pub first_node: usize,
    pub nodes: usize,
    /// Length, surface area and volume (`ELBDY`, `SRFBDY`, `VOLBDY`).
    pub length: f64,
    pub area: f64,
    pub volume: f64,
}

/// A geometry dump.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GeomDump {
    /// AVL stopped on the file (`FILE` error flag 1); nothing else follows.
    pub error: bool,
    /// Design variable count (`NDESIGN`).
    pub designs: usize,
    /// Control variable names (`DNAME`), in order.
    pub controls: Vec<String>,
    pub surfaces: Vec<GeomSurface>,
    pub strips: Vec<GeomStrip>,
    pub vortices: Vec<GeomVortex>,
    /// Gains in (vortex, control) order; the ones not listed are zero.
    pub gains: Vec<GeomGain>,
    /// Design variable names (`GNAME`), in order.
    pub design_names: Vec<String>,
    /// Design sensitivities in (vortex, design) order; the ones not
    /// listed are zero.
    pub design_gains: Vec<GeomDesignGain>,
    pub bodies: Vec<GeomBody>,
    /// Source-line nodes: `RL(1:3)` and `RADL`.
    pub nodes: Vec<[f64; 4]>,
    /// `INPUT`'s own messages, in order.
    pub messages: Vec<String>,
}

impl GeomDump {
    /// The `NG` row of one vortex and design variable, if it is not all
    /// zero.
    pub fn design_gain(&self, vortex: usize, design: usize) -> Option<&GeomDesignGain> {
        self.design_gains
            .binary_search_by_key(&(vortex, design), |g| (g.vortex, g.design))
            .ok()
            .map(|k| &self.design_gains[k])
    }

    /// The gain row of one vortex and control, if it is not all zero.
    pub fn gain(&self, vortex: usize, control: usize) -> Option<&GeomGain> {
        self.gains
            .binary_search_by_key(&(vortex, control), |g| (g.vortex, g.control))
            .ok()
            .map(|k| &self.gains[k])
    }
}

/// Load `reference/outputs/<case>/geom.txt`.
pub fn reference_geom(case: &str) -> Result<GeomDump, DataError> {
    let path = crate::outputs_dir().join(case).join("geom.txt");
    let bytes = std::fs::read(&path).map_err(|e| DataError(format!("{}: {e}", path.display())))?;
    // INPUT's messages may hold raw name bytes that are not UTF-8.
    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    parse_geom(&text).map_err(|e| DataError(format!("{}: {}", path.display(), e.0)))
}

pub(crate) struct Fields<'a> {
    pub(crate) line: usize,
    pub(crate) key: &'a str,
    pub(crate) rest: std::str::SplitWhitespace<'a>,
}

impl<'a> Fields<'a> {
    pub(crate) fn err(&self, what: &str) -> DataError {
        DataError(format!("line {}: {} row: {what}", self.line, self.key))
    }
    pub(crate) fn word(&mut self) -> Result<&'a str, DataError> {
        self.rest.next().ok_or_else(|| self.err("too few fields"))
    }
    pub(crate) fn int(&mut self) -> Result<usize, DataError> {
        let w = self.word()?;
        w.parse()
            .map_err(|_| self.err(&format!("'{w}' is not a count")))
    }
    pub(crate) fn real(&mut self) -> Result<f64, DataError> {
        let w = self.word()?;
        match w.parse::<f64>() {
            Ok(v) if v.is_finite() && w.contains('E') => Ok(v),
            _ => Err(self.err(&format!("'{w}' is not an ES25.16E3 number"))),
        }
    }
    pub(crate) fn vec3(&mut self) -> Result<[f64; 3], DataError> {
        Ok([self.real()?, self.real()?, self.real()?])
    }
    pub(crate) fn flag(&mut self) -> Result<bool, DataError> {
        match self.word()? {
            "T" => Ok(true),
            "F" => Ok(false),
            w => Err(self.err(&format!("'{w}' is not T or F"))),
        }
    }
    /// The row's number, which must be `expect`.
    pub(crate) fn index(&mut self, expect: usize) -> Result<(), DataError> {
        let n = self.int()?;
        if n != expect {
            return Err(self.err(&format!("number {n}, expected {expect}")));
        }
        Ok(())
    }
    /// The rest of the line, which must be empty.
    pub(crate) fn end(mut self) -> Result<(), DataError> {
        match self.rest.next() {
            None => Ok(()),
            Some(w) => Err(self.err(&format!("extra field '{w}'"))),
        }
    }
}

const KEYS: [&str; 14] = [
    "FILE", "CTRL", "SURF", "STRIP", "VORT", "NORM", "GAIN", "BODY", "DSGN", "G", "NG", "SS", "FL",
    "A",
];

/// Parse a geometry dump.
pub fn parse_geom(text: &str) -> Result<GeomDump, DataError> {
    let mut d = GeomDump::default();
    // NSURF, NSTRIP, NVOR, NBODY, NLNODE, NCONTROL, once FILE is read.
    let mut counts: Option<[usize; 6]> = None;
    for (k, raw) in text.lines().enumerate() {
        let line = k + 1;
        if raw.starts_with('#') {
            continue;
        }
        let (key, rest) = raw.split_once(' ').unwrap_or((raw, ""));
        if !KEYS.contains(&key) && key != "NODE" {
            d.messages.push(raw.to_string());
            continue;
        }
        let mut f = Fields {
            line,
            key,
            rest: rest.split_whitespace(),
        };
        if key == "FILE" {
            if counts.is_some() || d.error {
                return Err(f.err("a second FILE row"));
            }
            let error = match f.word()? {
                "0" => false,
                "1" => true,
                w => return Err(f.err(&format!("error flag '{w}'"))),
            };
            let mut c = [0; 6];
            let (nsurf, nstrip, nvor, nbody, nlnode) =
                (f.int()?, f.int()?, f.int()?, f.int()?, f.int()?);
            let (ncontrol, ndesign) = (f.int()?, f.int()?);
            f.end()?;
            d.error = error;
            d.designs = ndesign;
            c.copy_from_slice(&[nsurf, nstrip, nvor, nbody, nlnode, ncontrol]);
            if !error {
                counts = Some(c);
            }
            continue;
        }
        if counts.is_none() {
            return Err(f.err(if d.error {
                "a row after a FILE row with the error flag"
            } else {
                "a row before the FILE row"
            }));
        }
        match key {
            "CTRL" => {
                f.index(d.controls.len() + 1)?;
                let name = rest.trim_start().split_once(' ').map_or("", |(_, n)| n);
                d.controls.push(name.trim().to_string());
            }
            "SURF" => {
                f.index(d.surfaces.len() + 1)?;
                let imags = match f.word()? {
                    "1" => 1,
                    "-1" => -1,
                    w => return Err(f.err(&format!("IMAGS '{w}'"))),
                };
                let (first_strip, strips, first_vortex, chordwise) =
                    (f.int()?, f.int()?, f.int()?, f.int()?);
                // The name: what follows the sixth number (one blank
                // separates the fields).
                let name = rest.splitn(7, ' ').nth(6).unwrap_or("").to_string();
                d.surfaces.push(GeomSurface {
                    imags,
                    first_strip,
                    strips,
                    first_vortex,
                    chordwise,
                    name,
                    area: f64::NAN,
                    mean_chord: f64::NAN,
                    component: 0,
                    flags: [false; 3],
                });
            }
            "STRIP" => {
                f.index(d.strips.len() + 1)?;
                let s = GeomStrip {
                    surface: f.int()?,
                    first_vortex: f.int()?,
                    vortices: f.int()?,
                    rle1: f.vec3()?,
                    rle2: f.vec3()?,
                    rle: f.vec3()?,
                    chord1: f.real()?,
                    chord2: f.real()?,
                    chord: f.real()?,
                    width: f.real()?,
                    ainc1: f.real()?,
                    ainc2: f.real()?,
                    ainc: f.real()?,
                    ess: [f64::NAN; 3],
                    ens: [f64::NAN; 2],
                    sref: [f64::NAN; 3],
                    ainc_g: vec![0.0; d.designs],
                };
                f.end()?;
                d.strips.push(s);
            }
            "VORT" => {
                f.index(d.vortices.len() + 1)?;
                let v = GeomVortex {
                    component: f.int()?,
                    enforce_normal: f.flag()?,
                    sees_freestream: f.flag()?,
                    rv1: f.vec3()?,
                    rv2: f.vec3()?,
                    rv: f.vec3()?,
                    rc: f.vec3()?,
                    rs: f.vec3()?,
                    dxv: f.real()?,
                    chordv: f.real()?,
                    slopec: f.real()?,
                    slopev: f.real()?,
                    enc: [f64::NAN; 3],
                    env: [f64::NAN; 3],
                };
                f.end()?;
                d.vortices.push(v);
            }
            "NORM" => {
                let i = d.vortices.len();
                f.index(i)?;
                let (enc, env) = (f.vec3()?, f.vec3()?);
                f.end()?;
                let v = &mut d.vortices[i - 1];
                if !v.enc[0].is_nan() {
                    return Err(DataError(format!(
                        "line {line}: a second NORM row for vortex {i}"
                    )));
                }
                (v.enc, v.env) = (enc, env);
            }
            "GAIN" => {
                let (vortex, control) = (f.int()?, f.int()?);
                if vortex != d.vortices.len() {
                    return Err(f.err(&format!("vortex {vortex} after VORT {}", d.vortices.len())));
                }
                if control == 0 || control > counts.unwrap()[5] {
                    return Err(f.err(&format!("control {control}")));
                }
                if d.gains
                    .last()
                    .is_some_and(|g| (g.vortex, g.control) >= (vortex, control))
                {
                    return Err(f.err("out of order"));
                }
                let g = GeomGain {
                    vortex,
                    control,
                    dcontrol: f.real()?,
                    enc_d: f.vec3()?,
                    env_d: f.vec3()?,
                };
                f.end()?;
                d.gains.push(g);
            }
            "SS" => {
                let n = d.surfaces.len();
                f.index(n)?;
                let (area, mean_chord) = (f.real()?, f.real()?);
                f.end()?;
                let sf = &mut d.surfaces[n - 1];
                if !sf.area.is_nan() {
                    return Err(DataError(format!(
                        "line {line}: a second SS row for surface {n}"
                    )));
                }
                (sf.area, sf.mean_chord) = (area, mean_chord);
            }
            "FL" => {
                let n = d.surfaces.len();
                f.index(n)?;
                let component = f.int()?;
                let flags = [f.flag()?, f.flag()?, f.flag()?];
                f.end()?;
                let sf = &mut d.surfaces[n - 1];
                if sf.area.is_nan() || sf.component != 0 {
                    return Err(DataError(format!(
                        "line {line}: FL row for surface {n} not right after its SS row"
                    )));
                }
                if component == 0 {
                    return Err(DataError(format!("line {line}: FL row: component 0")));
                }
                (sf.component, sf.flags) = (component, flags);
            }
            "A" => {
                let j = d.strips.len();
                f.index(j)?;
                let (first, count) = (f.int()?, f.int()?);
                let (ess, ens) = (f.vec3()?, [f.real()?, f.real()?]);
                let sref = f.vec3()?;
                f.end()?;
                let st = &mut d.strips[j - 1];
                if (first, count) != (st.first_vortex, st.vortices) {
                    return Err(DataError(format!(
                        "line {line}: A row: vortices {first}, {count}, but the STRIP row says {}, {}",
                        st.first_vortex, st.vortices
                    )));
                }
                if !st.ess[0].is_nan() {
                    return Err(DataError(format!(
                        "line {line}: a second A row for strip {j}"
                    )));
                }
                (st.ess, st.ens, st.sref) = (ess, ens, sref);
            }
            "DSGN" => {
                f.index(d.design_names.len() + 1)?;
                let name = rest.trim_start().split_once(' ').map_or("", |(_, n)| n);
                d.design_names.push(name.trim().to_string());
            }
            "G" => {
                let j = f.int()?;
                if j == 0 || j != d.strips.len() || !d.vortices.is_empty() {
                    return Err(f.err(&format!("strip {j} after STRIP {}", d.strips.len())));
                }
                let mut g = Vec::with_capacity(d.designs);
                for _ in 0..d.designs {
                    g.push(f.real()?);
                }
                f.end()?;
                let s = &mut d.strips[j - 1];
                if s.ainc_g.iter().any(|x| *x != 0.0) {
                    return Err(DataError(format!(
                        "line {line}: a second G row for strip {j}"
                    )));
                }
                if g.iter().all(|x| *x == 0.0) {
                    return Err(DataError(format!("line {line}: G row: all zero")));
                }
                s.ainc_g = g;
            }
            "NG" => {
                let (vortex, design) = (f.int()?, f.int()?);
                if vortex != d.vortices.len() {
                    return Err(f.err(&format!("vortex {vortex} after VORT {}", d.vortices.len())));
                }
                if design == 0 || design > d.designs {
                    return Err(f.err(&format!("design {design}")));
                }
                if d.design_gains
                    .last()
                    .is_some_and(|g| (g.vortex, g.design) >= (vortex, design))
                {
                    return Err(f.err("out of order"));
                }
                let g = GeomDesignGain {
                    vortex,
                    design,
                    enc_g: f.vec3()?,
                    env_g: f.vec3()?,
                };
                f.end()?;
                d.design_gains.push(g);
            }
            "BODY" => {
                f.index(d.bodies.len() + 1)?;
                let (open, close) = match (rest.find('['), rest.rfind(']')) {
                    (Some(a), Some(b)) if a < b => (a, b),
                    _ => return Err(f.err("no [name]")),
                };
                let name = rest[open + 1..close].to_string();
                let mut f = Fields {
                    line,
                    key,
                    rest: rest[close + 1..].split_whitespace(),
                };
                let b = GeomBody {
                    name,
                    first_node: f.int()?,
                    nodes: f.int()?,
                    length: f.real()?,
                    area: f.real()?,
                    volume: f.real()?,
                };
                f.end()?;
                d.bodies.push(b);
            }
            "NODE" => {
                f.index(d.nodes.len() + 1)?;
                let n = [f.real()?, f.real()?, f.real()?, f.real()?];
                f.end()?;
                d.nodes.push(n);
            }
            _ => unreachable!(),
        }
    }
    if d.error {
        return Ok(d);
    }
    let Some([nsurf, nstrip, nvor, nbody, nlnode, ncontrol]) = counts else {
        return Err(DataError("no FILE row".into()));
    };
    let got = [
        d.surfaces.len(),
        d.strips.len(),
        d.vortices.len(),
        d.bodies.len(),
        d.nodes.len(),
        d.controls.len(),
    ];
    let want = [nsurf, nstrip, nvor, nbody, nlnode, ncontrol];
    for (what, (g, w)) in ["SURF", "STRIP", "VORT", "BODY", "NODE", "CTRL"]
        .iter()
        .zip(got.iter().zip(want))
    {
        if *g != w {
            return Err(DataError(format!(
                "{g} {what} rows, but the FILE row says {w}"
            )));
        }
    }
    if d.design_names.len() != d.designs {
        return Err(DataError(format!(
            "{} DSGN rows, but the FILE row says {}",
            d.design_names.len(),
            d.designs
        )));
    }
    if let Some(n) = d.surfaces.iter().position(|s| s.component == 0) {
        return Err(DataError(format!(
            "no SS and FL rows for surface {}",
            n + 1
        )));
    }
    if let Some(j) = d.strips.iter().position(|s| s.ess[0].is_nan()) {
        return Err(DataError(format!("no A row for strip {}", j + 1)));
    }
    if let Some(i) = d.vortices.iter().position(|v| v.enc[0].is_nan()) {
        return Err(DataError(format!("no NORM row for vortex {}", i + 1)));
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    const Z: &str = " 0.0000000000000000E+000";

    fn row(key: &str, ids: &str, n: usize) -> String {
        format!("{key} {ids}{}", Z.repeat(n))
    }

    /// A small valid dump: one surface, one strip, two vortices, one
    /// control, one body with two nodes.
    fn small() -> String {
        [
            "# Geometry of AVL 3.52".to_string(),
            " Reading file: x.avl  ...".to_string(),
            "FILE 0 1 1 2 1 2 1 0".to_string(),
            "CTRL 1 flap  two".to_string(),
            "SURF 1 1 1 1 1 2 Main wing".to_string(),
            row("SS", "1", 2),
            "FL 1 1 T T T".to_string(),
            row("STRIP", "1 1 1 2", 16),
            row("A", "1 1 2", 8),
            row("VORT", "1 1 T F", 19),
            row("NORM", "1", 6),
            "GAIN 1 1 -1.0000000000000000E+000".to_string() + &Z.repeat(6),
            row("VORT", "2 1 T T", 19),
            row("NORM", "2", 6),
            "BODY 1 [Fuse pod] 1 2".to_string() + &Z.repeat(3),
            row("NODE", "1", 4),
            row("NODE", "2", 4),
        ]
        .join("\n")
    }

    #[test]
    fn reads_a_small_dump() {
        let d = parse_geom(&small()).unwrap();
        assert!(!d.error);
        assert_eq!(d.controls, ["flap  two"]);
        assert_eq!(d.surfaces[0].name, "Main wing");
        assert_eq!((d.strips.len(), d.vortices.len()), (1, 2));
        assert!(d.vortices[0].enforce_normal && !d.vortices[0].sees_freestream);
        assert_eq!(d.gain(1, 1).unwrap().dcontrol, -1.0);
        assert!(d.gain(2, 1).is_none());
        assert_eq!(d.bodies[0].name, "Fuse pod");
        assert_eq!(d.nodes.len(), 2);
        assert_eq!(d.messages, [" Reading file: x.avl  ..."]);
    }

    #[test]
    fn needs_a_file_row() {
        assert_eq!(parse_geom("# empty\n").unwrap_err().0, "no FILE row");
        let e = parse_geom("FILE 0 0 0 0 0 0 0 0\nFILE 0 0 0 0 0 0 0 0\n").unwrap_err();
        assert_eq!(e.0, "line 2: FILE row: a second FILE row");
        let e = parse_geom("FILE 0 0 0 0 0 0 0\n").unwrap_err();
        assert_eq!(e.0, "line 1: FILE row: too few fields");
    }

    #[test]
    fn reads_a_file_avl_stops_on() {
        let d = parse_geom(" ** error\nFILE 1 0 0 0 0 0 0 0\n").unwrap();
        assert!(d.error);
        let e = parse_geom("FILE 1 0 0 0 0 0 0 0\nCTRL 1 a\n").unwrap_err();
        assert_eq!(
            e.0,
            "line 2: CTRL row: a row after a FILE row with the error flag"
        );
    }

    /// Each broken variant of the small dump gives its exact error.
    #[test]
    fn rejects_broken_dumps() {
        let base = small();
        let cases: [(&str, &str, &str); 12] = [
            (
                "FILE 0 1 1 2 1 2 1 0",
                "",
                "line 4: CTRL row: a row before the FILE row",
            ),
            (
                "FILE 0 1 1 2 1 2 1 0",
                "FILE 2 1 1 2 1 2 1 0",
                "line 3: FILE row: error flag '2'",
            ),
            (
                "FILE 0 1 1 2 1 2 1 0",
                "FILE 0 1 1 3 1 2 1 0",
                "2 VORT rows, but the FILE row says 3",
            ),
            (
                "CTRL 1 flap",
                "CTRL 2 flap",
                "line 4: CTRL row: number 2, expected 1",
            ),
            ("SURF 1 1 1", "SURF 1 0 1", "line 5: SURF row: IMAGS '0'"),
            (
                "VORT 1 1 T F",
                "VORT 1 1 X F",
                "line 10: VORT row: 'X' is not T or F",
            ),
            (
                "NORM 2",
                "NORM 1",
                "line 14: NORM row: number 1, expected 2",
            ),
            ("GAIN 1 1", "GAIN 1 2", "line 12: GAIN row: control 2"),
            (
                "GAIN 1 1 -1.0000000000000000E+000",
                "GAIN 1 1 -1.0",
                "line 12: GAIN row: '-1.0' is not an ES25.16E3 number",
            ),
            (
                "BODY 1 [Fuse pod]",
                "BODY 1 Fuse pod",
                "line 15: BODY row: no [name]",
            ),
            (
                "NODE 2",
                "NODE 3",
                "line 17: NODE row: number 3, expected 2",
            ),
            (
                "STRIP 1 1 1 2",
                "STRIP 1 1 1 2 0.0000000000000000E+000",
                "line 8: STRIP row: extra field '0.0000000000000000E+000'",
            ),
        ];
        for (from, to, err) in cases {
            assert!(base.contains(from), "{from}");
            let text = base.replacen(from, to, 1);
            assert_eq!(parse_geom(&text).unwrap_err().0, err, "{from} -> {to}");
        }
    }

    #[test]
    fn rejects_broken_encalc_rows() {
        let base = small();
        let ss = row("SS", "1", 2);
        let a = row("A", "1 1 2", 8);
        let cases: Vec<(String, String, &str)> = vec![
            (
                format!("{ss}\n"),
                String::new(),
                "line 6: FL row for surface 1 not right after its SS row",
            ),
            (
                "FL 1 1 T T T\n".into(),
                String::new(),
                "no SS and FL rows for surface 1",
            ),
            (
                "FL 1 1 T T T".into(),
                "FL 1 0 T T T".into(),
                "line 7: FL row: component 0",
            ),
            (
                "FL 1 1 T T T".into(),
                "FL 1 1 T X T".into(),
                "line 7: FL row: 'X' is not T or F",
            ),
            (
                ss.clone(),
                format!("{ss}\n{ss}"),
                "line 7: a second SS row for surface 1",
            ),
            (format!("{a}\n"), String::new(), "no A row for strip 1"),
            (
                a.clone(),
                format!("{a}\n{a}"),
                "line 10: a second A row for strip 1",
            ),
            (
                a.clone(),
                row("A", "1 1 3", 8),
                "line 9: A row: vortices 1, 3, but the STRIP row says 1, 2",
            ),
            (
                a.clone(),
                row("A", "2 1 2", 8),
                "line 9: A row: number 2, expected 1",
            ),
        ];
        for (from, to, err) in cases {
            assert!(base.contains(&from), "{from}");
            let text = base.replacen(&from, &to, 1);
            assert_eq!(parse_geom(&text).unwrap_err().0, err, "{from} -> {to}");
        }
        let d = parse_geom(&base).unwrap();
        assert_eq!(
            (d.surfaces[0].component, d.surfaces[0].flags),
            (1, [true; 3])
        );
        assert_eq!(d.strips[0].ens, [0.0, 0.0]);
    }

    /// The small dump with one design variable, a G row on its strip and
    /// an NG row on its first vortex.
    fn small_designs() -> String {
        let one = " 1.0000000000000000E+000";
        small()
            .replacen("FILE 0 1 1 2 1 2 1 0", "FILE 0 1 1 2 1 2 1 1", 1)
            .replacen("CTRL 1 flap  two", "CTRL 1 flap  two\nDSGN 1 twist  a", 1)
            .replacen(
                &row("A", "1 1 2", 8),
                &(row("A", "1 1 2", 8) + "\nG 1" + one),
                1,
            )
            .replacen(
                &row("VORT", "2 1 T T", 19),
                &(format!("NG 1 1{one}{}\n", Z.repeat(5)) + &row("VORT", "2 1 T T", 19)),
                1,
            )
    }

    #[test]
    fn reads_design_rows_and_rejects_broken_ones() {
        let base = small_designs();
        let d = parse_geom(&base).unwrap();
        assert_eq!(d.design_names, ["twist  a"]);
        assert_eq!(d.strips[0].ainc_g, [1.0]);
        assert_eq!(d.design_gain(1, 1).unwrap().enc_g, [1.0, 0.0, 0.0]);
        assert!(d.design_gain(2, 1).is_none());
        // Without designs, a strip's AINC_G is empty.
        assert!(parse_geom(&small()).unwrap().strips[0].ainc_g.is_empty());
        let cases: [(&str, &str, &str); 6] = [
            (
                "DSGN 1 twist  a\n",
                "",
                "0 DSGN rows, but the FILE row says 1",
            ),
            ("DSGN 1", "DSGN 2", "line 5: DSGN row: number 2, expected 1"),
            ("G 1 ", "G 2 ", "line 11: G row: strip 2 after STRIP 1"),
            (
                "G 1 1.0000000000000000E+000",
                "G 1 0.0000000000000000E+000",
                "line 11: G row: all zero",
            ),
            ("NG 1 1", "NG 1 2", "line 15: NG row: design 2"),
            ("NG 1 1", "NG 2 1", "line 15: NG row: vortex 2 after VORT 1"),
        ];
        for (from, to, err) in cases {
            assert!(base.contains(from), "{from}");
            let text = base.replacen(from, to, 1);
            assert_eq!(parse_geom(&text).unwrap_err().0, err, "{from} -> {to}");
        }
        let g = "G 1 1.0000000000000000E+000";
        let twice = base.replacen(g, &format!("{g}\n{g}"), 1);
        assert_eq!(
            parse_geom(&twice).unwrap_err().0,
            "line 12: a second G row for strip 1"
        );
        let ng = format!("NG 1 1 1.0000000000000000E+000{}", Z.repeat(5));
        let twice = base.replacen(&ng, &format!("{ng}\n{ng}"), 1);
        assert_eq!(
            parse_geom(&twice).unwrap_err().0,
            "line 16: NG row: out of order"
        );
    }

    #[test]
    fn rejects_missing_or_doubled_normals_and_gains_out_of_order() {
        let base = small();
        let no_norm = base.replacen(&(row("NORM", "2", 6) + "\n"), "", 1);
        assert_eq!(
            parse_geom(&no_norm).unwrap_err().0,
            "no NORM row for vortex 2"
        );
        let two = base.replacen(
            &row("NORM", "1", 6),
            &(row("NORM", "1", 6) + "\n" + &row("NORM", "1", 6)),
            1,
        );
        assert_eq!(
            parse_geom(&two).unwrap_err().0,
            "line 12: a second NORM row for vortex 1"
        );
        let gain = "GAIN 1 1 -1.0000000000000000E+000".to_string() + &Z.repeat(6);
        let twice = base.replacen(&gain, &format!("{gain}\n{gain}"), 1);
        assert_eq!(
            parse_geom(&twice).unwrap_err().0,
            "line 13: GAIN row: out of order"
        );
        let early = base.replacen(&gain, &gain.replacen("GAIN 1 1", "GAIN 2 1", 1), 1);
        assert_eq!(
            parse_geom(&early).unwrap_err().0,
            "line 12: GAIN row: vortex 2 after VORT 1"
        );
    }
}
