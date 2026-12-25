//! A solved state's stalled strips by decambering (`volar solve --polars
//! --decamber`, T1592): the section polars of a `--polars` side file as the
//! strips' lift curves (`volar_aero::strip_sections`), solved up to the
//! state's angle of attack (`volar_aero::decamber::stall_sweep`), as a
//! listing or as JSON (T2714).

use serde_json::{Value, json};
use volar_aero::compress::karman_tsien_polar;
use volar_aero::decamber::{
    DecamberOptions, Decambered, FlapTable, StallPoint, StripCamber, StripSection,
    flapped_sections, stall_alpha, stall_listing, stall_margins, stall_sweep_while,
};
use volar_aero::polar::{SpanPolars, StripWeight, strip_weights};
use volar_aero::side_flaps::SideFlap;
use volar_aero::strip_sections::{StripSections, strip_sections};
use volar_aero::{OperatingPoint, Prepared};
use volar_geom::mesh::Mesh;
use volar_io::avl::AvlFile;

use crate::modes_json::number;

/// A state with its strips decambered.
#[derive(Debug, Clone)]
pub struct DecamberedState {
    /// Each strip's section polar; `None` for one the side file covers with
    /// none.
    pub sections: Vec<Option<StripSection>>,
    /// The strips' lift and decambering.
    pub solution: Decambered,
    /// The wing's lift coefficient from the strips' (area-weighted).
    pub cl: f64,
    /// Every strip's profile drag coefficient ([`strip_drag`], T2997).
    pub cd: Vec<Option<f64>>,
    /// The wing's from them ([`wing_drag`]).
    pub cdvis: f64,
    /// Past a section's CLmax: which branch the solution follows
    /// (`volar_aero::decamber::branch_warning`).
    pub warning: Option<String>,
}

/// Every strip's profile drag coefficient at a decambered state (T2736): its
/// section polar's at the angle its section sees, so a stalled strip has the
/// drag of the far side of its lift peak, or its `CDCL`'s at its lift where
/// it has no polar; `None` for a strip with neither.
///
/// # Panics
/// If a strip's effective angle is outside its polar (a solved state's is
/// inside) or the slices don't hold one entry per strip.
#[must_use]
pub fn strip_drag(
    sections: &[Option<StripSection>],
    weights: &[StripWeight],
    solution: &Decambered,
) -> Vec<Option<f64>> {
    let strip = |(i, s): (usize, &Option<StripSection>)| match s {
        Some(s) => {
            let sees = s.curve.effective_alpha(solution.cl[i], solution.delta[i]);
            let at = s.polar.at_alpha(sees.to_degrees());
            Some(at.expect("a solved strip is inside its polar").cd)
        }
        None => weights[i].cdcl_drag(solution.cl[i]).map(|(cd, _)| cd),
    };
    sections.iter().enumerate().map(strip).collect()
}

/// The wing's profile drag coefficient from its strips' `cd`, area-weighted
/// over all the strips as a decambered state's lift is; a strip without a
/// drag adds none.
#[must_use]
pub fn wing_drag(mesh: &Mesh, cd: &[Option<f64>]) -> f64 {
    let area = |s: &volar_geom::mesh::Strip| s.chord * s.width;
    let total: f64 = mesh.strips.iter().map(area).sum();
    let sum = cd.iter().zip(&mesh.strips);
    sum.map(|(c, s)| c.unwrap_or(0.0) * area(s)).sum::<f64>() / total
}

/// The angles of attack (radians) on the way to `alpha`: 0, then every whole
/// degree towards it, then `alpha` itself.
#[must_use]
pub fn approach(alpha: f64) -> Vec<f64> {
    let mut out = vec![0.0];
    for degree in 1..=90_i32 {
        let step = (f64::from(degree) * alpha.signum()).to_radians();
        if step.abs() >= alpha.abs() - 1e-9 {
            break;
        }
        out.push(step);
    }
    if alpha != 0.0 {
        out.push(alpha);
    }
    out
}

/// What decambering a state at the Mach number `mach` needs: each strip's
/// section polar at the Reynolds number `reynolds[j]` (and which strips are
/// outside a table), and the strips' camber solutions. The strips a control
/// of `flaps` moves get its table's polar at their deflection, from the
/// control values `delcon` (degrees; T2727).
///
/// # Errors
/// The message of polars that give a strip no lift curve, or of a deflection
/// outside its flap table.
pub fn strips(
    prep: &Prepared,
    (file, mesh): (&AvlFile, &Mesh),
    (polars, flaps): (&SpanPolars, &[SideFlap]),
    reynolds: &[f64],
    (mach, delcon): (f64, &[f64]),
) -> Result<(StripSections, StripCamber), String> {
    let weights = strip_weights(file).map_err(|e| format!("spanwise spacing: {e:?}"))?;
    let mut sections =
        strip_sections(polars, &weights, reynolds, mach).map_err(|e| e.to_string())?;
    for flap in flaps {
        let SideFlap { control, table } = flap;
        let corrected = polars
            .karman_tsien
            .then(|| at_mach(table, mach))
            .transpose()?;
        let table = corrected.as_ref().unwrap_or(table);
        sections.sections = flapped_sections(mesh, &sections.sections, *control, table, delcon)
            .map_err(|e| e.to_string())?;
    }
    let camber = prep.strip_camber(mesh).map_err(|e| e.to_string())?;
    Ok((sections, camber))
}

/// A flap table measured at Mach 0 at Mach `mach` by the Karman-Tsien rule
/// (T2711), as `strip_sections` takes the sections' own.
fn at_mach(table: &FlapTable, mach: f64) -> Result<FlapTable, String> {
    let deflections = table.deflections().to_vec();
    let polars: Option<Vec<_>> = deflections
        .iter()
        .map(|&d| karman_tsien_polar(&table.polar_at(d)?, mach))
        .collect();
    let polars = polars.ok_or(
        "a flap table's lift or moment is too negative for the Karman-Tsien rule at its Mach number",
    )?;
    FlapTable::new(deflections, polars).map_err(|e| e.to_string())
}

/// `point` with every strip decambered onto its section polar at the
/// Reynolds number `reynolds[j]`: the branch that comes from zero
/// decambering at 0 deg, the angle of attack raised a degree at a time
/// ([`approach`]) with the rest of the state held. The design variables are
/// zero, or those `prep` has built in ([`Prepared::twisted`]).
///
/// # Errors
/// A message: polars that give a strip no lift curve, or a state on the way
/// that does not solve (an effective angle outside its polar, no
/// convergence).
pub fn decambered_state(
    prep: &Prepared,
    (file, mesh): (&AvlFile, &Mesh),
    polars: (&SpanPolars, &[SideFlap]),
    reynolds: &[f64],
    point: &OperatingPoint,
) -> Result<DecamberedState, String> {
    let at = (point.mach, &point.delcon[..]);
    let (sections, camber) = strips(prep, (file, mesh), polars, reynolds, at)?;
    let sections = sections.sections;
    let alphas = approach(point.alpha);
    // States Newton's steps don't reach from the last one, right at a peak or
    // inside a stall jump, come from paths through the polars (T2716).
    let opts = DecamberOptions {
        follow: true,
        ..DecamberOptions::default()
    };
    // The first state without a solution is the error: no need to look for
    // the ones after it.
    let solved = |p: &StallPoint| p.solution.is_ok();
    let sweep = stall_sweep_while(prep, mesh, &camber, point, &alphas, &sections, opts, solved);
    let last = sweep.points.into_iter().next_back().expect("a state");
    if let Err(e) = &last.solution {
        return Err(format!("at alpha {:.3} deg: {e}", last.alpha.to_degrees()));
    }
    let solution = last.solution.expect("solved above");
    let weights = strip_weights(file).map_err(|e| format!("spanwise spacing: {e:?}"))?;
    let cd = strip_drag(&sections, &weights, &solution);
    Ok(DecamberedState {
        sections,
        solution,
        cdvis: wing_drag(mesh, &cd),
        cd,
        cl: last.cl.expect("a solved state has a lift"),
        warning: last.warning,
    })
}

impl DecamberedState {
    /// The listing's block for the state at angle of attack `alpha`
    /// (radians): `volar_aero::decamber::stall_listing`, then a line with
    /// the wing's lift and profile drag (T2997), referred to the area of all
    /// the strips, not to the file's `Sref`.
    #[must_use]
    pub fn listing(&self, mesh: &Mesh, alpha: f64) -> String {
        let block = stall_listing(mesh, &self.sections, &self.solution, alpha);
        let (cl, cd) = (self.cl, self.cdvis);
        format!("{block} VOLAR: CL {cl:.5}, CDvis {cd:.5} over the area of all strips\n")
    }

    /// The state as a case's `decambered` object (T2714): the wing's lift
    /// `CL` and profile drag `CDvis`, the `stalled` strips (from 1), the
    /// `warning` past stall, and each strip's `cl`, `cd`, its `decambering`, and by its section polar the
    /// effective angle `alpha_eff`, the stall angle `alpha_stall` and the
    /// `margin` left, all in degrees; null for a strip without a polar.
    #[must_use]
    pub fn json(&self) -> Value {
        let margins = stall_margins(&self.sections, &self.solution);
        let (cl, delta) = (&self.solution.cl, &self.solution.delta);
        let strips: Vec<Value> = self
            .sections
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let given = |v: Option<f64>| v.map_or(Value::Null, number);
                json!({
                    "strip": i + 1,
                    "cl": number(cl[i]),
                    "cd": given(self.cd[i]),
                    "decambering": given(s.as_ref().map(|_| delta[i].to_degrees())),
                    "alpha_eff": given(s.as_ref().map(|s| {
                        s.curve.effective_alpha(cl[i], delta[i]).to_degrees()
                    })),
                    "alpha_stall": given(s.as_ref().map(|s| stall_alpha(&s.polar))),
                    "margin": given(margins[i]),
                })
            })
            .collect();
        let stalled: Vec<usize> = (0..margins.len())
            .filter(|&i| margins[i].is_some_and(|m| m < 0.0))
            .map(|i| i + 1)
            .collect();
        json!({
            "CL": number(self.cl),
            "CDvis": number(self.cdvis),
            "stalled": stalled,
            "warning": self.warning,
            "strips": strips,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::approach;

    /// 0, whole degrees strictly between, the angle itself bit for bit.
    #[test]
    fn the_way_to_an_angle() {
        let degrees = |a: f64| -> Vec<f64> {
            let way = approach(a.to_radians());
            assert_eq!(way.last(), Some(&a.to_radians()));
            way.iter()
                .map(|x| (x.to_degrees() * 1e9).round() / 1e9)
                .collect()
        };
        assert_eq!(degrees(0.0), [0.0]);
        assert_eq!(degrees(0.4), [0.0, 0.4]);
        assert_eq!(degrees(1.0), [0.0, 1.0]);
        assert_eq!(degrees(3.25), [0.0, 1.0, 2.0, 3.0, 3.25]);
        assert_eq!(degrees(3.0), [0.0, 1.0, 2.0, 3.0]);
        assert_eq!(degrees(-2.5), [0.0, -1.0, -2.0, -2.5]);
        assert_eq!(approach(7f64.to_radians()).len(), 8);
    }
}
