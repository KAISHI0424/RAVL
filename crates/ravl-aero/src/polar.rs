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
