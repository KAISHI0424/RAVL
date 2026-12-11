//! Section drag and moment from polar tables (RAVL's own, not in AVL;
//! improvement plan P3, task T1028).
//!
//! A table is a list of [`PolarSet`]s (one per Reynolds and Mach number,
//! as `ravl_io::polar::read_polar_csv` reads them). [`lookup`] gives cd
//! and cm at a section lift coefficient cl: linear in cl within a set,
//! then linear in log(Re) between the two sets of the nearest Reynolds
//! numbers, then linear in Mach between the two nearest Mach numbers.
//! Outside the table each step clamps to its edge and says so in
//! [`Clamped`].

use ravl_io::polar::PolarSet;

/// Which steps of a [`lookup`] went past the table's edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Clamped {
    /// cl outside a set's range (the row of its largest or smallest cl
    /// was used).
    pub cl: bool,
    /// The Reynolds number outside the sets of a Mach number.
    pub reynolds: bool,
    /// The Mach number outside the table's.
    pub mach: bool,
}

impl Clamped {
    /// `true` when any step clamped.
    #[must_use]
    pub fn any(self) -> bool {
        self.cl || self.reynolds || self.mach
    }

    fn or(self, o: Self) -> Self {
        Self {
            cl: self.cl || o.cl,
            reynolds: self.reynolds || o.reynolds,
            mach: self.mach || o.mach,
        }
    }
}

/// The section drag and moment of a [`lookup`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SectionPolar {
    /// Profile drag coefficient.
    pub cd: f64,
    /// Section moment coefficient.
    pub cm: f64,
    /// What was clamped.
    pub clamped: Clamped,
}

/// cd and cm of one set at `cl`: at a row whose cl equals `cl` that row
/// exactly (the first such row in alpha order); otherwise linear in cl
/// on the first segment (in alpha order) whose ends bracket `cl`;
/// outside the set's cl range the row of its largest (or smallest) cl,
/// clamped.
///
/// # Panics
/// If the set has no rows.
#[must_use]
pub fn set_at_cl(set: &PolarSet, cl: f64) -> SectionPolar {
    let n = set.cl.len();
    let row = |k: usize, clamped: bool| SectionPolar {
        cd: set.cd[k],
        cm: set.cm[k],
        clamped: Clamped {
            cl: clamped,
            ..Clamped::default()
        },
    };
    if let Some(k) = set.cl.iter().position(|&c| c == cl) {
        return row(k, false);
    }
    for k in 0..n.saturating_sub(1) {
        let (a, b) = (set.cl[k], set.cl[k + 1]);
        if a.min(b) < cl && cl < a.max(b) {
            let t = (cl - a) / (b - a);
            return SectionPolar {
                cd: set.cd[k] + t * (set.cd[k + 1] - set.cd[k]),
                cm: set.cm[k] + t * (set.cm[k + 1] - set.cm[k]),
                clamped: Clamped::default(),
            };
        }
    }
    let pick = |better: fn(f64, f64) -> bool| {
        (0..n).fold(0, |m, k| if better(set.cl[k], set.cl[m]) { k } else { m })
    };
    let k = if cl > set.cl[0] {
        pick(|x, y| x > y)
    } else {
        pick(|x, y| x < y)
    };
    row(k, true)
}

/// Linear interpolation of two lookups with weight `t` on `b`.
fn blend(a: SectionPolar, b: SectionPolar, t: f64) -> SectionPolar {
    SectionPolar {
        cd: a.cd + t * (b.cd - a.cd),
        cm: a.cm + t * (b.cm - a.cm),
        clamped: a.clamped.or(b.clamped),
    }
}

/// Where `x` falls among the sorted distinct `keys`: one index (exactly
/// on a key, or clamped past an end) or two with the weight on the
/// second, `f` mapping the variable (log for Reynolds numbers).
fn bracket(keys: &[f64], x: f64, f: fn(f64) -> f64) -> (usize, usize, f64, bool) {
    let last = keys.len() - 1;
    if x.is_nan() || x <= keys[0] {
        return (0, 0, 0.0, x.is_nan() || x < keys[0]);
    }
    if x >= keys[last] {
        return (last, last, 0.0, x > keys[last]);
    }
    let i = keys.partition_point(|&k| k < x);
    if keys[i] == x {
        return (i, i, 0.0, false);
    }
    let t = (f(x) - f(keys[i - 1])) / (f(keys[i]) - f(keys[i - 1]));
    (i - 1, i, t, false)
}

/// cd and cm at section lift coefficient `cl`, Reynolds number
/// `reynolds` and Mach number `mach` from `table`; see the module notes.
/// At a table point (a row's cl, a set's Reynolds and Mach numbers) the
/// row exactly.
///
/// # Panics
/// If `table` is empty or holds a set without rows.
#[must_use]
pub fn lookup(table: &[PolarSet], cl: f64, reynolds: f64, mach: f64) -> SectionPolar {
    let mut machs: Vec<f64> = table.iter().map(|s| s.mach).collect();
    machs.sort_by(f64::total_cmp);
    machs.dedup();
    let at_mach = |m: f64| {
        let mut sets: Vec<&PolarSet> = table.iter().filter(|s| s.mach == m).collect();
        sets.sort_by(|a, b| a.reynolds.total_cmp(&b.reynolds));
        let res: Vec<f64> = sets.iter().map(|s| s.reynolds).collect();
        let (i, j, t, clamped) = bracket(&res, reynolds, f64::ln);
        let mut out = if i == j {
            set_at_cl(sets[i], cl)
        } else {
            blend(set_at_cl(sets[i], cl), set_at_cl(sets[j], cl), t)
        };
        out.clamped.reynolds |= clamped;
        out
    };
    let (i, j, t, clamped) = bracket(&machs, mach, |x| x);
    let mut out = if i == j {
        at_mach(machs[i])
    } else {
        blend(at_mach(machs[i]), at_mach(machs[j]), t)
    };
    out.clamped.mach |= clamped;
    out
}

/// The International Standard Atmosphere at one altitude.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Atmosphere {
    /// Temperature, K.
    pub temperature: f64,
    /// Pressure, Pa.
    pub pressure: f64,
    /// Density, kg/m^3.
    pub density: f64,
    /// Dynamic viscosity by Sutherland's law, Pa s.
    pub viscosity: f64,
}

impl Atmosphere {
    /// Kinematic viscosity, m^2/s.
    #[must_use]
    pub fn kinematic_viscosity(&self) -> f64 {
        self.viscosity / self.density
    }
}

/// ISA sea-level temperature, K.
pub const ISA_T0: f64 = 288.15;
/// ISA sea-level pressure, Pa.
pub const ISA_P0: f64 = 101_325.0;
/// ISA lapse rate up to 11 km, K/m.
pub const ISA_LAPSE: f64 = 0.0065;
/// ISA gas constant of air, J/(kg K).
pub const ISA_R: f64 = 287.052_87;
/// Standard gravity, m/s^2.
pub const ISA_G0: f64 = 9.806_65;
/// Sutherland's constant for air, kg/(m s K^0.5).
pub const SUTHERLAND_C1: f64 = 1.458e-6;
/// Sutherland's temperature for air, K.
pub const SUTHERLAND_S: f64 = 110.4;

/// The ISA at geopotential altitude `h` metres, for -2 km to 20 km: the
/// troposphere's lapse rate up to 11 km, then the isothermal layer at
/// 216.65 K. `None` outside that range.
#[must_use]
pub fn isa(h: f64) -> Option<Atmosphere> {
    if !(-2000.0..=20_000.0).contains(&h) {
        return None;
    }
    let exponent = ISA_G0 / (ISA_LAPSE * ISA_R);
    let t11 = ISA_T0 - ISA_LAPSE * 11_000.0;
    let (temperature, pressure) = if h <= 11_000.0 {
        let t = ISA_T0 - ISA_LAPSE * h;
        (t, ISA_P0 * (t / ISA_T0).powf(exponent))
    } else {
        let p11 = ISA_P0 * (t11 / ISA_T0).powf(exponent);
        (t11, p11 * (-ISA_G0 * (h - 11_000.0) / (ISA_R * t11)).exp())
    };
    Some(Atmosphere {
        temperature,
        pressure,
        density: pressure / (ISA_R * temperature),
        viscosity: SUTHERLAND_C1 * temperature.powf(1.5) / (temperature + SUTHERLAND_S),
    })
}

/// Each strip's Reynolds number `V c / nu`: `speed` in m/s, the strip
/// chord in the geometry's units times `unitl` (metres per unit, the
/// mass file's `Lunit`), `nu` from `atmosphere`.
#[must_use]
pub fn strip_reynolds(
    mesh: &ravl_geom::mesh::Mesh,
    speed: f64,
    unitl: f64,
    atmosphere: &Atmosphere,
) -> Vec<f64> {
    let nu = atmosphere.kinematic_viscosity();
    mesh.strips
        .iter()
        .map(|s| speed * (s.chord * unitl) / nu)
        .collect()
}

/// A density the ISA does not reach between -2 and 20 km.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DensityOutsideIsa(pub f64);

impl std::fmt::Display for DensityOutsideIsa {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (lo, hi) = (isa_density(20_000.0), isa_density(-2000.0));
        write!(
            f,
            "density {} kg/m^3 is outside the ISA's {lo:.5} to {hi:.5} (20 km to -2 km)",
            self.0
        )
    }
}

impl std::error::Error for DensityOutsideIsa {}

fn isa_density(h: f64) -> f64 {
    isa(h).map_or(f64::NAN, |a| a.density)
}

/// The ISA altitude (m) whose density is `density`: the inverse of
/// [`isa`]'s density, by bisection to the last bit of the altitude.
///
/// # Errors
/// [`DensityOutsideIsa`] for a density outside -2 to 20 km (or NaN).
pub fn isa_altitude(density: f64) -> Result<f64, DensityOutsideIsa> {
    let (mut lo, mut hi) = (-2000.0f64, 20_000.0f64);
    if !(isa_density(hi)..=isa_density(lo)).contains(&density) {
        return Err(DensityOutsideIsa(density));
    }
    // Density falls with altitude.
    loop {
        let mid = 0.5 * (lo + hi);
        if mid <= lo || mid >= hi {
            break;
        }
        if isa_density(mid) > density {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let pick = |h: f64| (isa_density(h) - density).abs();
    Ok(if pick(lo) <= pick(hi) { lo } else { hi })
}

/// [`strip_reynolds`] for a run case: its speed `VEE` (m/s) and its
/// density `RHO`, which gives the ISA altitude ([`isa_altitude`]) and so
/// the viscosity.
///
/// # Errors
/// [`DensityOutsideIsa`] when the run case's density is not an ISA one.
pub fn strip_reynolds_for_case(
    mesh: &ravl_geom::mesh::Mesh,
    parval: &[f64; ravl_dyn::sysmat::ip::TOT],
    unitl: f64,
) -> Result<Vec<f64>, DensityOutsideIsa> {
    use ravl_dyn::sysmat::ip;
    let h = isa_altitude(parval[ip::RHO])?;
    let atmosphere = isa(h).ok_or(DensityOutsideIsa(parval[ip::RHO]))?;
    Ok(strip_reynolds(mesh, parval[ip::VEE], unitl, &atmosphere))
}

/// Which polar table each section of each surface uses (RAVL's own,
/// improvement plan P5): `sections[s][k]` is the index into `tables` of
/// surface `s`'s section `k` (file order, from 0), `None` for no polar.
#[derive(Debug, Clone, PartialEq)]
pub struct SpanPolars {
    /// The polar tables.
    pub tables: Vec<Vec<PolarSet>>,
    /// Per file surface, per section: its table.
    pub sections: Vec<Vec<Option<usize>>>,
}

/// Where a strip sits between its two sections: the left section `section`
/// of file surface `surface` and the next one, with AVL's blending
/// fraction `frac` (`FC`, the control point's spanwise fraction in the
/// interval) that `MAKESURF` uses for the strip's `CDCL` polar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripWeight {
    /// The file surface (an image strip has its surface's).
    pub surface: usize,
    /// The section on the strip's left (its interval's first).
    pub section: usize,
    /// The weight of the right section; the left one gets `1 - frac`.
    pub frac: f64,
}

/// Every strip's [`StripWeight`], in the mesh's strip order (each surface,
/// then its `YDUPLICATE` image, whose strips keep their surface's
/// weights as `SDUPL` keeps `CLCD`).
///
/// # Errors
/// AVL's stop on the spanwise spacing, as building the mesh gives it.
pub fn strip_weights(
    file: &ravl_io::avl::AvlFile,
) -> Result<Vec<StripWeight>, ravl_geom::span::SpanSpacingStop> {
    let mut out = Vec::new();
    let mut last: Vec<StripWeight> = Vec::new();
    for avl in ravl_geom::strips::avl_surfaces(file) {
        if !avl.image {
            last = ravl_geom::strips::surface_strips(&file.surfaces[avl.surface])?
                .iter()
                .map(|s| StripWeight {
                    surface: avl.surface,
                    section: s.section,
                    frac: s.frac,
                })
                .collect();
        }
        out.extend_from_slice(&last);
    }
    Ok(out)
}

/// The strip's cd and cm at `cl`, Reynolds and Mach number: its two
/// sections' [`lookup`]s blended with AVL's `CDCL` weights,
/// `(1 - frac) left + frac right`, a section without a polar counting
/// as zero drag and moment (as a section without `CDCL` counts in AVL).
/// When both sections use the same table that table's lookup is returned
/// as it is. `None` when neither section has a polar.
///
/// # Panics
/// If `weight` names a surface or section that `polars` lacks, or a
/// table is empty.
#[must_use]
pub fn strip_lookup(
    polars: &SpanPolars,
    weight: &StripWeight,
    cl: f64,
    reynolds: f64,
    mach: f64,
) -> Option<SectionPolar> {
    let secs = &polars.sections[weight.surface];
    let (l, r) = (secs[weight.section], secs[weight.section + 1]);
    let at = |k: Option<usize>| k.map(|k| lookup(&polars.tables[k], cl, reynolds, mach));
    if l.is_some() && l == r {
        return at(l);
    }
    let zero = SectionPolar {
        cd: 0.0,
        cm: 0.0,
        clamped: Clamped::default(),
    };
    let (a, b) = match (at(l), at(r)) {
        (None, None) => return None,
        (a, b) => (a.unwrap_or(zero), b.unwrap_or(zero)),
    };
    let fc = weight.frac;
    Some(SectionPolar {
        cd: (1.0 - fc) * a.cd + fc * b.cd,
        cm: (1.0 - fc) * a.cm + fc * b.cm,
        clamped: a.clamped.or(b.clamped),
    })
}
