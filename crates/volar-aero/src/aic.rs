//! The normalwash influence (AIC) matrix of a mesh, as AVL's `SETUP`
//! assembles it before factoring (T078).
//!
//! Row `i` is control point `i`'s equation, column `j` vortex `j`:
//! `AICN(i,j) = WC_GAM(:,i,j) . ENC(:,i)`, the normalwash at control point
//! `i` from a unit circulation on horseshoe `j` (images included, `VVOR`).
//! On a surface that sheds no wake (`NOWAKE`), the trailing-edge row of each
//! strip is replaced by `sum(Gamma) = 0` over that strip's vortices (ones on
//! the strip, zeros elsewhere) and loses its V.n equation (`LVNC` false).

use volar_geom::mesh::Mesh;
use volar_io::avl::{Header, VortexCore};

use crate::influence::{CoreSize, ImagePlanes, vvor, vvor_par, vvor_rows_cols};
use crate::lattice::{control_points, horseshoes};

/// The image planes of a file's header as AVL's `INPUT` keeps them: the
/// flags reduced to their sign, `YSYM` = 0.
// Ported from AVL 3.52 ainput.f: INPUT (YSYM = 0, IYSYM/IZSYM signs)
pub fn image_planes(header: &Header) -> ImagePlanes {
    ImagePlanes {
        iysym: header.y_symmetry().flag(),
        ysym: 0.0,
        izsym: header.z_symmetry().flag(),
        zsym: header.zsym,
    }
}

/// The vortex core sizes: the file's `CORE` line, or AVL's defaults
/// (`VRCOREC` 0, `VRCOREW` 2).
pub fn core_size(header: &Header) -> CoreSize {
    let c = header.core.unwrap_or_default();
    let VortexCore {
        chord_factor,
        width_factor,
        ..
    } = c;
    CoreSize {
        chord_fraction: chord_factor,
        width_fraction: width_factor,
    }
}

/// An assembled AIC matrix.
#[derive(Debug, Clone, PartialEq)]
pub struct Aic {
    /// Size: the number of vortex elements (`NVOR`).
    pub n: usize,
    /// `AICN`, row-major: entry `i * n + j` is `AICN(i+1, j+1)`.
    pub matrix: Vec<f64>,
    /// `LVNC`: true where the row is a V.n equation, false for the
    /// `sum(Gamma) = 0` rows of surfaces that shed no wake.
    pub lvnc: Vec<bool>,
}

impl Aic {
    /// Row `i` (0-based).
    pub fn row(&self, i: usize) -> &[f64] {
        &self.matrix[i * self.n..(i + 1) * self.n]
    }
}

/// The normalwash AIC matrix of `mesh` at Prandtl-Glauert factor `beta`,
/// with the rows computed in parallel (`rayon`); bit-identical to
/// [`normalwash_aic_serial`].
// Ported from AVL 3.52 asetup.f: SETUP (lines 50-90, before LUDCMP)
pub fn normalwash_aic(mesh: &Mesh, beta: f64, planes: &ImagePlanes, core: &CoreSize) -> Aic {
    assemble(mesh, beta, planes, core, true)
}

/// [`normalwash_aic`] on one thread.
pub fn normalwash_aic_serial(mesh: &Mesh, beta: f64, planes: &ImagePlanes, core: &CoreSize) -> Aic {
    assemble(mesh, beta, planes, core, false)
}

/// Full AIC assemblies ([`normalwash_aic`], [`normalwash_aic_serial`])
/// made by this process so far, for tests that pin how often a sweep
/// assembles (T1606).
static FULL_ASSEMBLIES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The number of full AIC assemblies this process has made
/// ([`normalwash_aic`] and [`normalwash_aic_serial`]; [`update_aic`] does
/// not count).
#[must_use]
pub fn full_assemblies() -> usize {
    FULL_ASSEMBLIES.load(std::sync::atomic::Ordering::Relaxed)
}

fn assemble(mesh: &Mesh, beta: f64, planes: &ImagePlanes, core: &CoreSize, par: bool) -> Aic {
    let hs = horseshoes(mesh);
    let cps = control_points(mesh);
    let wc = if par {
        vvor_par(beta, planes, core, &hs, &cps, false)
    } else {
        vvor(beta, planes, core, &hs, &cps, false)
    };
    normalwash_aic_from(mesh, &wc)
}

/// [`normalwash_aic`] from `wc`, the velocities at the control points that
/// [`crate::velsum::velocity_matrices`] holds (`WC_GAM`): AVL computes them
/// twice, for the AIC matrix and for the forces, with the same arguments
/// (T3039).
///
/// # Panics
/// When `wc` is not `mesh`'s size.
pub(crate) fn normalwash_aic_from(mesh: &Mesh, wc: &[volar_geom::Vec3]) -> Aic {
    FULL_ASSEMBLIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let n = mesh.vortices.len();
    assert_eq!(wc.len(), n * n, "normalwash_aic_from: matrix size");
    // AICN(I,J) = WC_GAM(1,I,J)*ENC(1,I) + WC_GAM(2,I,J)*ENC(2,I)
    //           + WC_GAM(3,I,J)*ENC(3,I), added left to right.
    let mut matrix = Vec::with_capacity(n * n);
    for (i, v) in mesh.vortices.iter().enumerate() {
        let e = v.normal_control;
        matrix.extend(
            wc[i * n..(i + 1) * n]
                .iter()
                .map(|w| w.x * e.x + w.y * e.y + w.z * e.z),
        );
    }
    let mut aic = Aic {
        n,
        matrix,
        lvnc: vec![true; n],
    };
    zero_sum_rows(&mut aic, mesh);
    aic
}

/// The `sum(Gamma) = 0` rows of the surfaces that shed no wake.
fn zero_sum_rows(aic: &mut Aic, mesh: &Mesh) {
    let n = aic.n;
    for s in mesh.surfaces.iter().filter(|s| !s.sheds_wake) {
        for st in &mesh.strips[s.first_strip..s.first_strip + s.n_span] {
            let first = st.first_vortex;
            let te = first + st.n_vortices - 1;
            let row = &mut aic.matrix[te * n..(te + 1) * n];
            row.fill(0.0);
            row[first..=te].fill(1.0);
            aic.lvnc[te] = false;
        }
    }
}

/// The vortices whose AIC rows and columns differ between `old` and `new`
/// (T1604, plan B8a): those whose bound leg or its midpoint, strip chord,
/// component, control point or normal differs (bitwise). `None` when the two
/// meshes do not have the same vortices, strips and surfaces in the same
/// places (another count, another strip or surface layout, another wake
/// flag), so only a full [`normalwash_aic`] fits.
#[must_use]
pub fn changed_vortices(old: &Mesh, new: &Mesh) -> Option<Vec<usize>> {
    let same_layout = old.vortices.len() == new.vortices.len()
        && old.strips.len() == new.strips.len()
        && old.surfaces.len() == new.surfaces.len()
        && old
            .strips
            .iter()
            .zip(&new.strips)
            .all(|(a, b)| a.first_vortex == b.first_vortex && a.n_vortices == b.n_vortices)
        && old.surfaces.iter().zip(&new.surfaces).all(|(a, b)| {
            a.first_strip == b.first_strip && a.n_span == b.n_span && a.sheds_wake == b.sheds_wake
        });
    if !same_layout {
        return None;
    }
    Some(
        old.vortices
            .iter()
            .zip(&new.vortices)
            .enumerate()
            .filter(|(_, (a, b))| {
                displaced(a, b) || bits(a.normal_control) != bits(b.normal_control)
            })
            .map(|(k, _)| k)
            .collect(),
    )
}

/// Those of `changed` (from [`changed_vortices`]) whose induced velocities
/// differ: more than their normal changed (T3039). A twist turns only the
/// normals.
pub(crate) fn displaced_vortices(old: &Mesh, new: &Mesh, changed: &[usize]) -> Vec<usize> {
    let moved = |k: &usize| displaced(&old.vortices[*k], &new.vortices[*k]);
    changed.iter().copied().filter(moved).collect()
}

/// Whether the bound leg or its midpoint, control point, strip chord or component of a
/// vortex differs (bitwise).
fn displaced(a: &volar_geom::mesh::VortexElement, b: &volar_geom::mesh::VortexElement) -> bool {
    bits(a.left) != bits(b.left)
        || bits(a.right) != bits(b.right)
        || bits(a.center) != bits(b.center)
        || bits(a.control_point) != bits(b.control_point)
        || a.strip_chord.to_bits() != b.strip_chord.to_bits()
        || a.component != b.component
}

fn bits(v: volar_geom::Vec3) -> [u64; 3] {
    [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()]
}

/// `aic`, the AIC matrix of another mesh with the layout of `mesh`,
/// brought up to `mesh` by recomputing only the rows and columns of the
/// vortices `changed` (from [`changed_vortices`]; T1604, plan B8a): bit
/// for bit what [`normalwash_aic`] gives for `mesh`, because every entry
/// is computed by the same code. The `sum(Gamma) = 0` rows are written
/// again as [`normalwash_aic`] writes them.
///
/// # Panics
/// When `aic` is not `mesh`'s size or an index is out of range.
pub fn update_aic(
    aic: &mut Aic,
    mesh: &Mesh,
    beta: f64,
    planes: &ImagePlanes,
    core: &CoreSize,
    changed: &[usize],
) {
    let n = aic.n;
    assert_eq!(n, mesh.vortices.len(), "update_aic: matrix size");
    if changed.is_empty() {
        return;
    }
    let hs = horseshoes(mesh);
    let cps = control_points(mesh);
    let parts = vvor_rows_cols(beta, planes, core, &hs, &cps, false, changed, changed);
    let mut whole = vec![false; n];
    for &i in changed {
        whole[i] = true;
    }
    for (i, (v, part)) in mesh.vortices.iter().zip(parts).enumerate() {
        let e = v.normal_control;
        let dot = |w: &volar_geom::Vec3| w.x * e.x + w.y * e.y + w.z * e.z;
        let row = &mut aic.matrix[i * n..(i + 1) * n];
        if whole[i] {
            for (slot, w) in row.iter_mut().zip(&part) {
                *slot = dot(w);
            }
        } else {
            for (&j, w) in changed.iter().zip(&part) {
                row[j] = dot(w);
            }
        }
    }
    zero_sum_rows(aic, mesh);
}

/// [`update_aic`] from `wc`, the velocities at the control points already
/// brought up to `mesh` ([`crate::velsum::update_velocity_matrices`]).
pub(crate) fn update_aic_from(
    aic: &mut Aic,
    mesh: &Mesh,
    wc: &[volar_geom::Vec3],
    changed: &[usize],
) {
    let n = aic.n;
    assert_eq!(n, mesh.vortices.len(), "update_aic_from: matrix size");
    assert_eq!(wc.len(), n * n, "update_aic_from: velocities' size");
    if changed.is_empty() {
        return;
    }
    let mut whole = vec![false; n];
    for &i in changed {
        whole[i] = true;
    }
    for (i, v) in mesh.vortices.iter().enumerate() {
        let e = v.normal_control;
        let at = i * n..(i + 1) * n;
        let (row, wc) = (&mut aic.matrix[at.clone()], &wc[at]);
        let dot = |w: &volar_geom::Vec3| w.x * e.x + w.y * e.y + w.z * e.z;
        if whole[i] {
            for (slot, w) in row.iter_mut().zip(wc) {
                *slot = dot(w);
            }
        } else {
            for &j in changed {
                row[j] = dot(&wc[j]);
            }
        }
    }
    zero_sum_rows(aic, mesh);
}
