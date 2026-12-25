//! Which surfaces a wake's vortex cores reach (T2675, a VOLAR addition).
//!
//! AVL smooths a vortex seen from another component over a core of radius
//! `max(VRCOREC chord, VRCOREW width)` of its strip (`CORE`; by default twice
//! the strip's width). A tail nearer than that to a wing's wake feels too
//! little of the downwash until the wing's strips are fine enough (T1066).

use crate::mesh::{Mesh, Strip};
use volar_io::avl::VortexCore;
use volar_math::Portable;

/// A downstream surface within this many of the upstream strip's chords of
/// the wake lies in it: no mesh clears that, and it is what the cores are
/// for.
const IN_THE_WAKE: f64 = 0.05;

/// A surface that the cores of another's wake reach ([`Mesh::wake_cores`]).
#[derive(Debug, Clone, PartialEq)]
pub struct WakeCore {
    /// The surface that sheds the wake.
    pub upstream: String,
    /// The surface its cores reach.
    pub downstream: String,
    /// The least height of a reached control point over the wake.
    pub height: f64,
    /// The largest core radius that reaches a control point.
    pub radius: f64,
    /// The strip width of `upstream` whose core is `height`; `None` when the
    /// core of the strip's chord alone is larger, which no mesh changes.
    pub strip_width: Option<f64>,
    /// The core factors (`CORE`'s numbers: chord, width and, as it is, the
    /// bodies') whose cores just stop short of the surface on this mesh.
    pub clear: VortexCore,
}

impl std::fmt::Display for WakeCore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let short = |x: f64| significant(x, 3);
        write!(
            f,
            "the wake of {} passes {} from {}, inside its vortex cores (radius up to {}), so the \
             downwash there depends on the mesh; ",
            self.upstream,
            short(self.height),
            self.downstream,
            short(self.radius)
        )?;
        if let Some(w) = self.strip_width {
            let up = &self.upstream;
            write!(f, "strips of {up} no wider than {} or ", floor(w))?;
        }
        write!(f, "`CORE` {} keep them apart", core_numbers(self.advised()))
    }
}

impl WakeCore {
    /// [`WakeCore::clear`] as the note names it: its chord and width factors
    /// cut down to two digits.
    #[must_use]
    pub fn advised(&self) -> VortexCore {
        VortexCore {
            chord_factor: floor(self.clear.chord_factor),
            width_factor: floor(self.clear.width_factor),
            ..self.clear
        }
    }
}

/// The numbers of a `CORE` line.
#[must_use]
pub fn core_numbers(c: VortexCore) -> String {
    format!("{} {} {}", c.chord_factor, c.width_factor, c.source_factor)
}

/// The factors that end the notes of all of `cores`: the least of each one's
/// [`WakeCore::advised`]. `None` when there are no notes.
#[must_use]
pub fn advised_core(cores: &[WakeCore]) -> Option<VortexCore> {
    cores
        .iter()
        .map(WakeCore::advised)
        .reduce(|a, b| VortexCore {
            chord_factor: a.chord_factor.min(b.chord_factor),
            width_factor: a.width_factor.min(b.width_factor),
            ..a
        })
}

/// `x` to `n` significant digits, without trailing zeros.
fn significant(x: f64, n: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let places = (n - 1 - x.abs().plog10().floor() as i32).max(0) as usize;
    format!("{x:.places$}").parse().unwrap_or(x)
}

/// `x` cut down to two significant digits: a limit that must not be passed.
fn floor(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return x;
    }
    let near = significant(x, 2);
    if near <= x {
        return near;
    }
    let step = 10f64.powi(x.plog10().floor() as i32 - 1);
    significant(near - step, 2)
}

/// Where a point lies over a strip's part of the wake: its height, or `None`
/// when it is ahead of the trailing edge or beside the strip.
fn height_over(s: &Strip, p: crate::Vec3) -> Option<f64> {
    let (a, b) = (s.le_left, s.le_right);
    if p.x <= (a.x + s.chord_left).max(b.x + s.chord_right) {
        return None;
    }
    let (dy, dz) = (b.y - a.y, b.z - a.z);
    let length = dy.phypot(dz);
    let along = ((p.y - a.y) * dy + (p.z - a.z) * dz) / length;
    let height = ((p.z - a.z) * dy - (p.y - a.y) * dz).abs() / length;
    (0.0..=length).contains(&along).then_some(height)
}

impl Mesh {
    /// The surfaces that lie over (or under) another component's wake within
    /// its vortex cores of the factors `core`, by name, each pair once (an
    /// image counts as its surface). Every control point of a downstream
    /// surface is compared with the core of the strip whose wake passes
    /// nearest over or under it. Points that lie in the wake itself (within
    /// 0.05 of the strip's chord) are left out, as are surfaces across the
    /// wake, such as a fin over a wing, and `NOWAKE` surfaces.
    #[must_use]
    pub fn wake_cores(&self, core: VortexCore) -> Vec<WakeCore> {
        struct Reach {
            pair: [String; 2],
            height: f64,
            radius: f64,
            // The factors at which the worst point's core is its height.
            chord: f64,
            width: f64,
        }
        let mut found: Vec<Reach> = Vec::new();
        for (u, up) in self.surfaces.iter().enumerate() {
            if !up.sheds_wake {
                continue;
            }
            for (d, down) in self.surfaces.iter().enumerate() {
                if up.component == down.component {
                    continue;
                }
                // An image is named as its surface, which comes right before
                // it (AVL cuts the image's own `NAME (YDUP)` to 40 bytes).
                let pair = [u, d].map(|s| {
                    let own = s - usize::from(self.surfaces[s].reflected && s > 0);
                    self.surfaces[own].name.trim_end_matches(' ').to_string()
                });
                for k in self.surface_strips(d) {
                    let along = |s: &Strip| {
                        let t = &self.strips[k];
                        let dot = s.trefftz_normal_y * t.trefftz_normal_y
                            + s.trefftz_normal_z * t.trefftz_normal_z;
                        dot.abs() > 0.7
                    };
                    let own: Vec<&Strip> = self.strips[self.surface_strips(u)]
                        .iter()
                        .filter(|s| along(s))
                        .collect();
                    for v in self.strip_vortices(k) {
                        let p = self.vortices[v].control_point;
                        let over = own
                            .iter()
                            .filter_map(|s| Some((height_over(s, p)?, *s)))
                            .min_by(|a, b| a.0.total_cmp(&b.0));
                        let Some((height, s)) = over else { continue };
                        let radius = (core.chord_factor * s.chord).max(core.width_factor * s.width);
                        if height >= radius || height <= IN_THE_WAKE * s.chord {
                            continue;
                        }
                        let (chord, width) = (height / s.chord, height / s.width);
                        match found.iter_mut().find(|r| r.pair == pair) {
                            Some(r) => {
                                r.height = r.height.min(height);
                                r.radius = r.radius.max(radius);
                                r.chord = r.chord.min(chord);
                                r.width = r.width.min(width);
                            }
                            None => found.push(Reach {
                                pair: pair.clone(),
                                height,
                                radius,
                                chord,
                                width,
                            }),
                        }
                    }
                }
            }
        }
        found
            .into_iter()
            .map(|r| {
                let [upstream, downstream] = r.pair;
                WakeCore {
                    upstream,
                    downstream,
                    height: r.height,
                    radius: r.radius,
                    strip_width: (core.width_factor > 0.0 && core.chord_factor <= r.chord)
                        .then(|| r.height / core.width_factor),
                    clear: VortexCore {
                        chord_factor: core.chord_factor.min(r.chord),
                        width_factor: core.width_factor.min(r.width),
                        ..core
                    },
                }
            })
            .collect()
    }
}
