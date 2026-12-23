//! Geometry sensitivities (T802, improvement plan B6a): the derivative of
//! every sweep output column ([`crate::sweep::OUTPUTS`] and
//! [`crate::sweep::DERIVATIVES`]) with respect to a model path
//! ([`volar_io::avl::set_model_value`], such as `WING.section2.chord`), by
//! central differences: the `.avl` file edited to `x + h` and `x - h`,
//! each meshed and solved at the same state, `(f(x + h) - f(x - h)) / 2h`.
//! The paths are done in parallel. A VOLAR addition; the adjoint is left
//! for later (plan B6).

use crate::exec::{AxisOptions, CaseValues};
use crate::sweep::{DERIVATIVES, OUTPUTS, row_with_derivatives, solve_grid};

/// The number of values a sensitivity holds: [`OUTPUTS`] then
/// [`DERIVATIVES`].
pub const COLUMNS: usize = OUTPUTS.len() + DERIVATIVES.len();

/// The default step of a path whose value is `x`: `1e-4 max(|x|, 1)`.
#[must_use]
pub fn default_step(x: f64) -> f64 {
    1e-4 * x.abs().max(1.0)
}

/// What one model path does to the outputs.
#[derive(Debug, Clone, PartialEq)]
pub struct Sensitivity {
    /// The model path.
    pub path: String,
    /// Its value in the file.
    pub value: f64,
    /// The step `h` used.
    pub step: f64,
    /// `d(column)/d(value)` for [`OUTPUTS`] then [`DERIVATIVES`], or why
    /// a side could not be built or solved.
    pub derivatives: Result<[f64; COLUMNS], String>,
}

/// The outputs and derivatives of `file` (meshed in `model_dir`) at the
/// state `base` with design changes `deldes`, solved as a sweep row is
/// ([`solve_grid`]; `fast` as it takes it).
///
/// # Errors
/// The geometry's or the solve's message.
pub fn outputs(
    file: &volar_io::avl::AvlFile,
    model_dir: &std::path::Path,
    latin1: bool,
    base: &CaseValues,
    deldes: &[f64],
    axes: AxisOptions,
    fast: bool,
) -> Result<[f64; COLUMNS], String> {
    let mesh = volar_geom::mesh::Mesh::from_avl(file, model_dir, latin1)
        .map_err(|e| format!("geometry: {e}"))?;
    let p = base.point(&file.header, axes);
    let (mut r, _) = solve_grid(file, &mesh, std::slice::from_ref(&p), deldes, fast);
    let r = r.pop().expect("one state");
    let refs = crate::exec::references(&file.header);
    let row = row_with_derivatives(&p, &r, refs, axes);
    let v = row.result?;
    let d = row.derivatives.unwrap_or([f64::NAN; 6]);
    let mut out = [0.0; COLUMNS];
    out[..OUTPUTS.len()].copy_from_slice(&v);
    out[OUTPUTS.len()..].copy_from_slice(&d);
    Ok(out)
}

/// The sensitivities of the outputs to each `(path, step)` of `paths` (a
/// `None` step takes [`default_step`] of the path's value), by central
/// differences on `file` at the state `base`, the paths in parallel.
///
/// # Errors
/// The first path that names no value of `file`
/// ([`volar_io::avl::model_value`]'s message). A side that can't be meshed
/// or solved gives that path's [`Sensitivity::derivatives`] its message.
#[allow(clippy::too_many_arguments)]
pub fn sensitivities(
    file: &volar_io::avl::AvlFile,
    model_dir: &std::path::Path,
    latin1: bool,
    base: &CaseValues,
    deldes: &[f64],
    paths: &[(String, Option<f64>)],
    axes: AxisOptions,
    fast: bool,
) -> Result<Vec<Sensitivity>, String> {
    use rayon::prelude::*;
    let mut values = Vec::with_capacity(paths.len());
    for (path, step) in paths {
        let x = volar_io::avl::model_value(file, path)?;
        let h = step.unwrap_or_else(|| default_step(x));
        if !(h.is_finite() && h > 0.0) {
            return Err(format!("`{path}`: the step must be positive, not {h}"));
        }
        values.push((x, h));
    }
    Ok(paths
        .par_iter()
        .zip(values)
        .map(|((path, _), (x, h))| {
            let side = |v: f64| {
                let mut f = file.clone();
                volar_io::avl::set_model_value(&mut f, path, v).expect("checked above");
                outputs(&f, model_dir, latin1, base, deldes, axes, fast)
            };
            // The values actually set, so the divisor is their exact
            // difference.
            let (up, down) = (x + h, x - h);
            let derivatives = side(up).and_then(|plus| {
                let minus = side(down)?;
                Ok(std::array::from_fn(|k| (plus[k] - minus[k]) / (up - down)))
            });
            Sensitivity {
                path: path.clone(),
                value: x,
                step: h,
                derivatives,
            }
        })
        .collect())
}

/// A sensitivity with its error estimate (T803, plan B6b).
#[derive(Debug, Clone, PartialEq)]
pub struct Estimated {
    /// The derivatives at the step finally used ([`Sensitivity::step`]).
    pub sensitivity: Sensitivity,
    /// Each column's error bound: Richardson's estimate of the central
    /// difference's truncation error, `|D(2h) - D(h)| / 3`, plus a
    /// rounding term `4 eps max(|f(x ± 2h)|, |f(x ± h)|) / h`.
    pub error: [f64; COLUMNS],
    /// How many times the starting step was halved.
    pub halvings: u32,
}

/// The most halvings [`estimated_sensitivities`] tries.
pub const MAX_HALVINGS: u32 = 8;

/// [`sensitivities`] with step-size control: for each path, central
/// differences at `2h` and `h` (starting from `step`, or
/// [`default_step`]) give the derivative `D(h)` and its error bound
/// ([`Estimated::error`]); while some column's bound is above `tol` times
/// that column's scale (`max(|f(x)|, |D(h)|, 1e-3)`), the step is halved,
/// at most [`MAX_HALVINGS`] times, keeping the step whose largest
/// relative bound was smallest. Paths in parallel.
///
/// # Errors
/// As [`sensitivities`]; also a `tol` that is not positive.
#[allow(clippy::too_many_arguments)]
pub fn estimated_sensitivities(
    file: &volar_io::avl::AvlFile,
    model_dir: &std::path::Path,
    latin1: bool,
    base: &CaseValues,
    deldes: &[f64],
    paths: &[(String, Option<f64>)],
    tol: f64,
    axes: AxisOptions,
    fast: bool,
) -> Result<Vec<Estimated>, String> {
    use rayon::prelude::*;
    if !(tol.is_finite() && tol > 0.0) {
        return Err(format!("the tolerance must be positive, not {tol}"));
    }
    let mut starts = Vec::with_capacity(paths.len());
    for (path, step) in paths {
        let x = volar_io::avl::model_value(file, path)?;
        let h = step.unwrap_or_else(|| default_step(x));
        if !(h.is_finite() && h > 0.0) {
            return Err(format!("`{path}`: the step must be positive, not {h}"));
        }
        starts.push((x, h));
    }
    let center = outputs(file, model_dir, latin1, base, deldes, axes, fast);
    Ok(paths
        .par_iter()
        .zip(starts)
        .map(|((path, _), (x, h0))| {
            let side = |v: f64| {
                let mut f = file.clone();
                volar_io::avl::set_model_value(&mut f, path, v).expect("checked above");
                outputs(&f, model_dir, latin1, base, deldes, axes, fast)
            };
            let diff = |h: f64| -> Result<([f64; COLUMNS], f64), String> {
                let (up, down) = (x + h, x - h);
                let (plus, minus) = (side(up)?, side(down)?);
                let big =
                    (0..COLUMNS).fold(0.0f64, |m, k| m.max(plus[k].abs()).max(minus[k].abs()));
                Ok((
                    std::array::from_fn(|k| (plus[k] - minus[k]) / (up - down)),
                    big,
                ))
            };
            let fail = |e: String, h: f64| Estimated {
                sensitivity: Sensitivity {
                    path: path.clone(),
                    value: x,
                    step: h,
                    derivatives: Err(e),
                },
                error: [f64::NAN; COLUMNS],
                halvings: 0,
            };
            let center = match &center {
                Ok(c) => *c,
                Err(e) => return fail(e.clone(), h0),
            };
            let mut wide = match diff(2.0 * h0) {
                Ok(d) => d,
                Err(e) => return fail(e, h0),
            };
            let mut best: Option<(f64, Estimated)> = None;
            let mut h = h0;
            for halvings in 0..=MAX_HALVINGS {
                let narrow = match diff(h) {
                    Ok(d) => d,
                    Err(e) => return best.map_or_else(|| fail(e, h), |(_, b)| b),
                };
                let big = wide.1.max(narrow.1);
                let error: [f64; COLUMNS] = std::array::from_fn(|k| {
                    (wide.0[k] - narrow.0[k]).abs() / 3.0 + 4.0 * f64::EPSILON * big / h
                });
                let worst = (0..COLUMNS).fold(0.0f64, |m, k| {
                    let scale = center[k].abs().max(narrow.0[k].abs()).max(1e-3);
                    m.max(error[k] / scale)
                });
                let this = Estimated {
                    sensitivity: Sensitivity {
                        path: path.clone(),
                        value: x,
                        step: h,
                        derivatives: Ok(narrow.0),
                    },
                    error,
                    halvings,
                };
                if best.as_ref().is_none_or(|(w, _)| worst < *w) {
                    best = Some((worst, this));
                }
                if worst <= tol {
                    break;
                }
                wide = narrow;
                h /= 2.0;
            }
            best.expect("one step tried").1
        })
        .collect())
}
