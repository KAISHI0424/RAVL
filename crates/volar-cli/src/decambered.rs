//! A solved state's stalled strips by decambering (`volar solve --polars
//! --decamber`, T1592): the section polars of a `--polars` side file as the
//! strips' lift curves (`volar_aero::strip_sections`), solved up to the
//! state's angle of attack (`volar_aero::decamber::stall_sweep`).

use volar_aero::decamber::{DecamberOptions, Decambered, StripSection, stall_listing, stall_sweep};
use volar_aero::polar::{SpanPolars, strip_weights};
use volar_aero::strip_sections::strip_sections;
use volar_aero::{OperatingPoint, Prepared};
use volar_geom::mesh::Mesh;
use volar_io::avl::AvlFile;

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
    /// Past a section's CLmax: which branch the solution follows
    /// (`volar_aero::decamber::branch_warning`).
    pub warning: Option<String>,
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

/// `point` with every strip decambered onto its section polar at the
/// Reynolds number `reynolds[j]`: the branch that comes from zero
/// decambering at 0 deg, the angle of attack raised a degree at a time
/// ([`approach`]) with the rest of the state held. The design variables are
/// zero.
///
/// # Errors
/// A message: polars that give a strip no lift curve, or a state on the way
/// that does not solve (an effective angle outside its polar, no
/// convergence).
pub fn decambered_state(
    prep: &Prepared,
    (file, mesh): (&AvlFile, &Mesh),
    polars: &SpanPolars,
    reynolds: &[f64],
    point: &OperatingPoint,
) -> Result<DecamberedState, String> {
    let weights = strip_weights(file).map_err(|e| format!("spanwise spacing: {e:?}"))?;
    let sections = strip_sections(polars, &weights, reynolds, point.mach)
        .map_err(|e| e.to_string())?
        .sections;
    let camber = prep.strip_camber(mesh).map_err(|e| e.to_string())?;
    let alphas = approach(point.alpha);
    let opts = DecamberOptions::default();
    let sweep = stall_sweep(prep, mesh, &camber, point, &alphas, &sections, opts);
    for p in &sweep.points {
        if let Err(e) = &p.solution {
            return Err(format!("at alpha {:.3} deg: {e}", p.alpha.to_degrees()));
        }
    }
    let last = sweep.points.into_iter().next_back().expect("a state");
    Ok(DecamberedState {
        sections,
        solution: last.solution.expect("solved above"),
        cl: last.cl.expect("a solved state has a lift"),
        warning: last.warning,
    })
}

impl DecamberedState {
    /// The listing's block for the state at angle of attack `alpha`
    /// (radians): `volar_aero::decamber::stall_listing`.
    #[must_use]
    pub fn listing(&self, mesh: &Mesh, alpha: f64) -> String {
        stall_listing(mesh, &self.sections, &self.solution, alpha)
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
