//! `volar stall` (T2712): an alpha sweep with every strip decambered onto its
//! section polar (`volar_aero::decamber::stall_sweep`), the wing's largest
//! lift and where stall starts (`volar_aero::decamber::stall_onset`), as CSV,
//! as JSON and as lines for stderr.

use std::fmt::Write as _;

use serde_json::{Value, json};
use volar_aero::compress::{StripCritical, strip_critical_rows};
use volar_aero::decamber::{
    DecamberOptions, StallOnset, StallSweep, StripSection, stall_margins, stall_onset, stall_sweep,
};
use volar_aero::polar::{SpanPolars, strip_weights};
use volar_aero::side_flaps::SideFlap;
use volar_aero::strip_sections::StripSections;
use volar_aero::{OperatingPoint, Prepared};
use volar_geom::mesh::Mesh;
use volar_io::avl::AvlFile;

use crate::decambered::{airplane_drag, airplane_lift, strip_drag, strips};
use crate::modes_json::number;
use crate::strip_polars::strip_runs;

/// The onset angle is found to this many degrees.
pub const ONSET_TOLERANCE: f64 = 0.01;

/// The table's columns.
pub const HEADER: &str = "alpha,CL,CL_lattice,CDvis,stalled,on_branch,message";

/// An alpha sweep past stall.
#[derive(Debug, Clone)]
pub struct StallTable {
    /// Each strip's section polar; `None` for one the side file covers with
    /// none.
    pub sections: Vec<Option<StripSection>>,
    /// The strips (from 0) whose Reynolds or Mach number lies outside a
    /// polar table, whose nearest set stands in.
    pub clamped: Vec<usize>,
    /// Whether the run case has no velocity (T3008): every Reynolds number is
    /// then 0, and every table's lowest set is read.
    pub no_velocity: bool,
    /// Every state and the first stalled one. Its own lift coefficients are
    /// referred to the area of all the strips: use [`Self::cl`] and
    /// [`Self::clmax`].
    pub sweep: StallSweep,
    /// The airplane's lift coefficient at each state, from the decambered
    /// strips on the file's `Sref` ([`airplane_lift`], T2999); `None` for a
    /// state that did not solve.
    pub cl: Vec<Option<f64>>,
    /// The largest of them and its angle (radians); `None` when no state
    /// solved.
    pub clmax: Option<(f64, f64)>,
    /// The lattice's own lift coefficient at each angle, as `cl`: the
    /// solve's `CLff`.
    pub lattice: Vec<f64>,
    /// Every strip's profile drag coefficient at each state (T2736): its
    /// polar's at the angle its section sees, or its `CDCL`'s at its lift
    /// where the side file has no polar for it; `None` for a strip with
    /// neither. Empty for a state that did not solve.
    pub strip_cd: Vec<Vec<Option<f64>>>,
    /// The airplane's profile drag coefficient at each state, from the
    /// strips' on the file's `Sref` ([`airplane_drag`]; a strip with neither
    /// polar nor `CDCL` adds none); `None` for a state that did not solve.
    pub cdvis: Vec<Option<f64>>,
    /// Where stall starts, `None` when no state is stalled; the message when
    /// no state between two of the sweep's solves.
    pub onset: Result<Option<StallOnset>, String>,
}

/// The sweep of `alphas` (radians, in the order given: up and back down
/// follows the stalled branch down) about the state `point`, the strips'
/// polars read at the Reynolds numbers `reynolds` and those of the flap
/// tables at the state's deflections. States that Newton's steps
/// from the last one don't reach come from
/// [`DecamberOptions::follow`]. The design variables are zero, or those
/// `prep` has built in ([`Prepared::twisted`]).
///
/// # Errors
/// The message of polars that give a strip no lift curve, or of a deflection
/// outside its flap table.
pub fn stall_table(
    prep: &Prepared,
    (file, mesh): (&AvlFile, &Mesh),
    polars: (&SpanPolars, &[SideFlap]),
    reynolds: &[f64],
    point: &OperatingPoint,
    alphas: &[f64],
) -> Result<StallTable, String> {
    let at = (point.mach, &point.delcon[..]);
    let (sections, camber) = strips(prep, (file, mesh), polars, reynolds, at)?;
    let StripSections { sections, clamped } = sections;
    let opts = DecamberOptions {
        follow: true,
        ..DecamberOptions::default()
    };
    let sweep = stall_sweep(prep, mesh, &camber, point, alphas, &sections, opts);
    let tolerance = ONSET_TOLERANCE.to_radians();
    let onset = stall_onset(
        prep, mesh, &camber, point, &sections, opts, &sweep, tolerance,
    )
    .map_err(|e| e.to_string());
    let designs = vec![0.0; mesh.n_designs];
    let lattice = alphas
        .iter()
        .map(|&alpha| {
            let p = OperatingPoint {
                alpha,
                ..point.clone()
            };
            airplane_lift((file, mesh), &prep.strip_cl0(mesh, &p, &designs))
        })
        .collect();
    let weights = strip_weights(file).map_err(|e| format!("spanwise spacing: {e:?}"))?;
    let strip_cd: Vec<Vec<Option<f64>>> = sweep
        .points
        .iter()
        .map(|p| {
            let Ok(d) = &p.solution else {
                return Vec::new();
            };
            strip_drag(&sections, &weights, d)
        })
        .collect();
    let cdvis = strip_cd
        .iter()
        .map(|cd| (!cd.is_empty()).then(|| airplane_drag((file, mesh), cd)))
        .collect();
    let cl: Vec<Option<f64>> = sweep
        .points
        .iter()
        .map(|p| {
            let d = p.solution.as_ref().ok()?;
            Some(airplane_lift((file, mesh), &d.cl))
        })
        .collect();
    let mut clmax: Option<(f64, f64)> = None;
    for (p, cl) in sweep.points.iter().zip(&cl) {
        if let Some(cl) = *cl
            && clmax.is_none_or(|(most, _)| cl > most)
        {
            clmax = Some((cl, p.alpha));
        }
    }
    Ok(StallTable {
        sections,
        clamped,
        no_velocity: !reynolds.is_empty() && reynolds.iter().all(|re| *re == 0.0),
        sweep,
        cl,
        clmax,
        lattice,
        strip_cd,
        cdvis,
        onset,
    })
}

impl StallTable {
    /// The strips (from 1) past their polar's largest lift at state `k`;
    /// `None` for a state that did not solve.
    #[must_use]
    pub fn stalled(&self, k: usize) -> Option<Vec<usize>> {
        let solution = self.sweep.points[k].solution.as_ref().ok()?;
        let margins = stall_margins(&self.sections, solution);
        let past = |i: &usize| margins[*i].is_some_and(|m| m < 0.0);
        Some((0..margins.len()).filter(past).map(|i| i + 1).collect())
    }

    /// How many states did not solve.
    #[must_use]
    pub fn failed(&self) -> usize {
        let points = &self.sweep.points;
        points.iter().filter(|p| p.solution.is_err()).count()
    }

    /// Every strip's critical Mach number at the largest lift (T2734), from
    /// its lift there, its thickness ratio `t_over_c` and the technology
    /// factor `kappa`; empty when no state solved.
    #[must_use]
    pub fn criticals_at_clmax(
        &self,
        mesh: &Mesh,
        t_over_c: &[f64],
        kappa: f64,
    ) -> Vec<StripCritical> {
        let top = |cl: &Option<f64>| *cl == self.clmax.map(|(cl, _)| cl);
        let k = self.cl.iter().position(top);
        let Some(Ok(d)) = k.map(|k| &self.sweep.points[k].solution) else {
            return Vec::new();
        };
        strip_critical_rows(mesh, &d.cl, t_over_c, kappa)
    }

    /// The table: a row per angle of `alphas` (degrees, as swept) with the
    /// airplane's lift coefficient `CL` from the decambered strips, the
    /// lattice's own, the strips' profile drag `CDvis`, how many strips are
    /// stalled, whether the state continues the branch of the one before (`yes`, or `no` for the nearest solution
    /// found), and the message of a state that did not solve, whose other
    /// cells are empty but for the lattice's lift.
    #[must_use]
    pub fn csv(&self, alphas: &[f64]) -> String {
        let mut out = format!("{HEADER}\n");
        for (k, (p, alpha)) in self.sweep.points.iter().zip(alphas).enumerate() {
            let lattice = self.lattice[k];
            let _ = match (&p.solution, self.cl[k].zip(self.cdvis[k]), self.stalled(k)) {
                (Ok(_), Some((cl, cd)), Some(stalled)) => {
                    let on = if p.on_branch { "yes" } else { "no" };
                    writeln!(out, "{alpha},{cl},{lattice},{cd},{},{on},", stalled.len())
                }
                (Err(e), ..) => {
                    let message = e.to_string().replace('"', "\"\"");
                    writeln!(out, "{alpha},,{lattice},,,,\"{message}\"")
                }
                _ => unreachable!("a solved state has a lift"),
            };
        }
        out
    }

    /// Strip `i`'s (from 0) name for a reader: its number, its surface and
    /// where it is.
    fn strip(&self, mesh: &Mesh, i: usize) -> String {
        let s = &mesh.strips[i];
        let surface = mesh.surfaces[s.surface].name.trim();
        format!("strip {} ({surface}, y {:.4})", i + 1, s.le.y)
    }

    /// The strips read outside a polar table, named, and why when the run
    /// case has no velocity, or `None`.
    #[must_use]
    pub fn clamp_note(&self) -> Option<String> {
        let strips: Vec<usize> = self.clamped.iter().map(|j| j + 1).collect();
        (!strips.is_empty()).then(|| {
            let why = if self.no_velocity {
                "; the run case's velocity is 0, so each table is read at its lowest \
                 Reynolds number"
            } else {
                ""
            };
            format!(
                "section polars read past their tables' edges (Reynolds or Mach number on {}){why}",
                strip_runs(&strips)
            )
        })
    }

    /// The largest lift and where stall starts, a line each, for stderr.
    #[must_use]
    pub fn summary(&self, mesh: &Mesh) -> Vec<String> {
        let mut out = Vec::new();
        out.push(match self.clmax {
            Some((cl, a)) => format!("largest CL {cl:.5} at alpha {:.4} deg", a.to_degrees()),
            None => "no state solved".to_string(),
        });
        out.push(match (&self.onset, self.sweep.onset) {
            (Ok(Some(o)), _) => {
                let (alpha, strip) = (o.alpha.to_degrees(), self.strip(mesh, o.strip));
                if o.below.is_some() {
                    format!("stall starts at alpha {alpha:.4} deg, on {strip}")
                } else {
                    format!(
                        "stalled from the first state on, alpha {alpha:.4} deg, most on {strip}"
                    )
                }
            }
            (Err(e), Some((a, i))) => format!(
                "stall starts below alpha {:.4} deg, on {}; no state nearer solves: {e}",
                a.to_degrees(),
                self.strip(mesh, i)
            ),
            _ if self.clmax.is_none() => return out,
            _ => "no strip stalls at the angles given".to_string(),
        });
        out
    }

    /// The table's parts of the JSON: `points`, `CLmax` and `onset`; angles
    /// in degrees, `alphas` as swept.
    #[must_use]
    pub fn json(&self, mesh: &Mesh, alphas: &[f64]) -> Value {
        let points: Vec<Value> = self
            .sweep
            .points
            .iter()
            .zip(alphas)
            .enumerate()
            .map(|(k, (p, alpha))| {
                json!({
                    "alpha": number(*alpha),
                    "CL": self.cl[k].map(number),
                    "CL_lattice": number(self.lattice[k]),
                    "CDvis": self.cdvis[k].map(number),
                    "stalled": self.stalled(k),
                    "on_branch": p.solution.is_ok().then_some(p.on_branch),
                    "warning": p.warning,
                    "message": p.solution.as_ref().err().map(ToString::to_string),
                })
            })
            .collect();
        let strip = |i: usize| {
            let s = &mesh.strips[i];
            json!({
                "strip": i + 1,
                "surface": mesh.surfaces[s.surface].name.trim(),
                "y": number(s.le.y),
            })
        };
        let onset = match (&self.onset, self.sweep.onset) {
            (Ok(Some(o)), _) => Some((o.alpha, o.below, o.strip, None)),
            (Err(e), Some((a, i))) => Some((a, None, i, Some(e))),
            _ => None,
        };
        json!({
            "points": points,
            "CLmax": self.clmax.map(|(cl, a)| {
                json!({"CL": number(cl), "alpha": number(a.to_degrees())})
            }),
            "onset": onset.map(|(alpha, below, i, message)| {
                json!({
                    "alpha": number(alpha.to_degrees()),
                    "below": below.map(|b| number(b.to_degrees())),
                    "at": strip(i),
                    "message": message,
                })
            }),
        })
    }
}
