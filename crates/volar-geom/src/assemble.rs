//! The whole vortex-lattice [`Mesh`] of a loaded `.avl` file, laid out as
//! AVL's `INPUT` builds it: each surface of the file (`MAKESURF`), then its
//! `YDUPLICATE` image (`SDUPL`), their strips and vortex elements numbered
//! on from the previous surface's.
//!
//! Filled so far: the surfaces (names, counts, first indices, image flag,
//! component and flags, area and mean chord), the strips' geometry (leading
//! edges, chords, width, sweep slopes, incidences, hinges) and the vortex
//! elements' geometry (bound legs, control and source points, chords, camber
//! slopes, control gains `DCONTROL`, component, `LVNC`, `LVALBE`) (T305);
//! `ENCALC` at zero control and design deflection: the strip axes `ESS`,
//! `ENSY`, `ENSZ`, `XSREF`..`ZSREF` (with `SAXFR` 0.25, as AVL starts), the
//! normals `ENC`, `ENV` and their control derivatives `ENC_D`, `ENV_D`
//! (T306); the bodies and their source-line nodes as `MAKEBODY` and `BDUPL`
//! lay them out, the stray node after each image included (T307); the strip
//! polars `CLCD`, `LVISCSTRP` and the airfoil-thickness aft nodes (T308).
//!
//! Left as AVL leaves them: `LSTRIPOFF` (false; set later by `SETUP` from
//! the run case) and the section-edge flags `LJ1SECT`, `LJ2SECT`, which AVL
//! 3.52 declares but never sets (false).

use std::fmt;
use std::path::Path;

use volar_io::avl::AvlFile;

use crate::Vec3;
use crate::input::{
    BodyLayoutError, NVMAX, body_layout, control_counts, control_slots, design_counts, design_slots,
};
use crate::mesh::{AftNode, Mesh, Strip, StripHinge, Surface, VortexElement};
use crate::normals::{
    SAXFR, StripAxes, design_derivatives, design_terms, normal_derivatives, strip_axes,
    vortex_normals,
};
use crate::section::{section_shape, shape_refusal};
use crate::strips::{
    self, PanelNodes, StripControl, StripControls, StripPolar, Vortex, avl_surfaces,
    image_controls, image_strips, image_thickness_nodes, image_vortices, outline_slots,
    surface_area, surface_camber_slopes, surface_controls, surface_design_gradients,
    surface_span_nodes, surface_strip_polars, surface_strips, surface_thickness_nodes,
    surface_vortices,
};

/// Why a mesh could not be built: AVL stops on these files too.
#[derive(Debug, Clone, PartialEq)]
pub struct AssembleError(pub String);

impl fmt::Display for AssembleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for AssembleError {}

/// Why AVL stops on a body's `BFILE` points, in the loader's words
/// ([`crate::input::check_shape`]).
fn body_refusal(shape: &volar_io::avl::BodyShape) -> Option<String> {
    let volar_io::avl::BodyShape::Shape(c) = shape else {
        return None;
    };
    let shape = volar_io::avl::ShapePoints {
        kind: volar_io::avl::ShapeKind::Body,
        line: 0,
        points: &c.points,
        x_range: None,
    };
    crate::input::check_shape(&shape).err().map(|e| e.message)
}

/// One surface's strips, vortices and camber slopes, in AVL's order.
struct SurfaceParts {
    section_edges: Vec<usize>,
    strips: Vec<strips::Strip>,
    vortices: Vec<Vec<strips::Vortex>>,
    slopes: Vec<Vec<[f64; 2]>>,
    controls: Vec<StripControls>,
    polars: Vec<StripPolar>,
    thickness: Vec<Vec<PanelNodes>>,
    /// `AINC_G` per strip, padded to every design variable.
    ainc_g: Vec<Vec<f64>>,
    area: (f64, f64),
}

impl Mesh {
    /// The mesh of `file`, whose airfoil and body files are read from `dir`
    /// (the `.avl` file's folder); `latin1` tells whether the file was read
    /// as Latin-1 ([`volar_io::text::decode`]), which sets how image names are
    /// cut. See the module notes for the fields filled so far.
    // Ported from AVL 3.52 ainput.f: INPUT (the MAKESURF/SDUPL loop over the surfaces)
    // Ported from AVL 3.52 amake.f: ENCALC (per strip and vortex, at zero deflection)
    // Ported from AVL 3.52 ainput.f: INPUT (MAKEBODY and BDUPL per body, through body_layout)
    pub fn from_avl(file: &AvlFile, dir: &Path, latin1: bool) -> Result<Mesh, AssembleError> {
        Mesh::from_avl_with_span_axis(file, dir, latin1, SAXFR)
    }

    /// [`Mesh::from_avl`] with the strips' spanwise axis at the chordwise
    /// fraction `saxfr` instead of AVL's starting 0.25 (OPER's `O` menu
    /// `S` item, which runs `ENCALC` again; pass the value through
    /// [`crate::normals::clamp_span_axis`] as AVL does). It moves each
    /// strip's axes ([`crate::normals::StripAxes`]) and, where a strip's
    /// bound legs are not parallel, the normals made from them.
    ///
    /// # Errors
    /// As [`Mesh::from_avl`].
    // Ported from AVL 3.52 aoper.f: OPTGET (S: SAXFR, then ENCALC)
    pub fn from_avl_with_span_axis(
        file: &AvlFile,
        dir: &Path,
        latin1: bool,
        saxfr: f64,
    ) -> Result<Mesh, AssembleError> {
        // AVL stops on a file past its variable limits (T2045) or the
        // strip, vortex and surface limits a YDUPLICATE image or surface
        // NFMAX + 1 runs into (T1306); building past them would be a mesh
        // AVL never builds.
        crate::input::check_array_limits(file).map_err(|e| AssembleError(e.message))?;
        Mesh::assembled(file, dir, latin1, saxfr)
    }

    /// [`Mesh::from_avl`] also where AVL's strip and vortex arrays are too
    /// small for the file (T1601: a model at twice its vortex counts, to
    /// see how far its own mesh is from a fine one). Within them the mesh is
    /// `from_avl`'s.
    ///
    /// # Errors
    /// As [`Mesh::from_avl`], but for the arrays' limits.
    pub fn from_avl_past_limits(
        file: &AvlFile,
        dir: &Path,
        latin1: bool,
    ) -> Result<Mesh, AssembleError> {
        Mesh::assembled(file, dir, latin1, SAXFR)
    }

    fn assembled(
        file: &AvlFile,
        dir: &Path,
        latin1: bool,
        saxfr: f64,
    ) -> Result<Mesh, AssembleError> {
        let counts = control_counts(file);
        let n_controls = counts.last().copied().unwrap_or(0);
        let slots = control_slots(file);
        let n_designs = file.design_names().len();
        let dcounts = design_counts(file);
        let dslots = design_slots(file);
        let no_design = vec![0.0; n_designs];
        let mut empty_strips = Vec::new();
        let mut mesh = Mesh {
            n_controls,
            n_designs,
            ..Mesh::default()
        };
        // Every surface's section shapes, in file order: MAKESURF's outline
        // slots are shared by all surfaces (`outline_slots`).
        let mut all_shapes = Vec::with_capacity(file.surfaces.len());
        for s in &file.surfaces {
            let mut shapes = Vec::with_capacity(s.sections.len());
            for sec in &s.sections {
                let shape = section_shape(sec, dir);
                // T1311: a stop in the loader's words, and one where AVL
                // hangs, which comes out as numbers that aren't.
                let bad = match &shape {
                    Ok(s) => (s.slope.iter().chain(&s.thickness)).any(|v| v.is_nan()),
                    Err(_) => true,
                };
                if bad && let Some(message) = shape_refusal(sec, dir) {
                    return Err(AssembleError(message));
                }
                shapes.push(shape.map_err(|e| {
                    AssembleError(format!("surface {}, line {}: {e}", s.name, sec.line))
                })?);
            }
            all_shapes.push(shapes);
        }
        let outlines = outline_slots(&all_shapes);
        let mut parts: Option<SurfaceParts> = None;
        for avl in avl_surfaces(file) {
            let s = &file.surfaces[avl.surface];
            let p = if avl.image {
                let prev = parts.take().expect("an image follows its surface");
                let y = s.y_duplicate.expect("an image has YDUPLICATE");
                SurfaceParts {
                    // SDUPL copies ICNTSEC.
                    section_edges: prev.section_edges,
                    strips: image_strips(&prev.strips, y),
                    vortices: image_vortices(&prev.vortices, y),
                    slopes: prev.slopes,
                    controls: image_controls(&prev.controls, y),
                    // SDUPL copies CLCD and LVISCSTRP.
                    polars: prev.polars,
                    thickness: image_thickness_nodes(&prev.thickness, y),
                    // SDUPL copies AINC_G.
                    ainc_g: prev.ainc_g,
                    area: prev.area,
                }
            } else {
                let stop = |e: crate::span::SpanSpacingStop| AssembleError(e.avl_message(&s.name));
                let shapes = &all_shapes[avl.surface];
                let strips = surface_strips(s).map_err(stop)?;
                SurfaceParts {
                    // MAKESURF stores IPTLOC in ICNTSEC.
                    section_edges: surface_span_nodes(s).map_err(stop)?.section_edge,
                    area: surface_area(&strips),
                    vortices: surface_vortices(s).map_err(stop)?,
                    slopes: surface_camber_slopes(s, shapes).map_err(stop)?,
                    polars: surface_strip_polars(s).map_err(stop)?,
                    thickness: surface_thickness_nodes(s, shapes, &outlines[avl.surface])
                        .map_err(stop)?,
                    controls: surface_controls(s, &slots[avl.surface], counts[avl.surface])
                        .map_err(stop)?,
                    // AVL's starting zeros for the variables declared after
                    // this surface.
                    ainc_g: surface_design_gradients(s, &dslots[avl.surface], dcounts[avl.surface])
                        .map_err(stop)?
                        .into_iter()
                        .map(|mut g| {
                            g.resize(n_designs, 0.0);
                            g
                        })
                        .collect(),
                    strips,
                }
            };
            // AVL reads COMPONENT / INDEX as any integer (zero and
            // negative values included) and only compares them.
            let component = avl.component;
            let index = mesh.surfaces.len();
            // AVL's NK: Nchordwise cut to 0..=KCMAX, also with no strips.
            let n_chord = s.n_chord.clamp(0, volar_io::avl::CHORD_VORTEX_LIMIT) as usize;
            mesh.surfaces.push(Surface {
                name: if avl.image {
                    strips::image_surface_name(&s.name, latin1)
                } else {
                    s.name.clone()
                },
                n_span: p.strips.len(),
                n_chord,
                first_vortex: mesh.vortices.len(),
                first_strip: mesh.strips.len(),
                reflected: avl.image,
                component,
                sheds_wake: avl.wake,
                sees_freestream: avl.albe,
                in_total_loads: avl.load,
                full_airfoil_range: s.full_range,
                section_edges: p.section_edges.clone(),
                area: p.area.0,
                mean_chord: p.area.1,
            });
            for ((((((st, vs), sl), sc), pol), th), ainc_g) in p
                .strips
                .iter()
                .zip(&p.vortices)
                .zip(&p.slopes)
                .zip(&p.controls)
                .zip(&p.polars)
                .zip(&p.thickness)
                .zip(&p.ainc_g)
            {
                // Variables declared after this surface keep AVL's starting
                // zeros on it (and on its image).
                if vs.is_empty() {
                    // AVL loads a surface with Nchordwise 0 (T608). Its
                    // strips hold no vortex element; ENCALC still reads
                    // their axes from the elements around them, which
                    // only exist once every surface is built.
                    let n_chord = s.n_chord.min(volar_io::avl::CHORD_VORTEX_LIMIT);
                    empty_strips.push((mesh.strips.len(), n_chord));
                }
                assert_eq!(sc.deflection.len(), vs.len(), "one DCONTROL row per vortex");
                assert_eq!(th.len(), vs.len(), "one thickness node pair per vortex");
                // ENCALC, with AVL's starting zeros for the variables
                // declared after this surface.
                let mut padded = sc.clone();
                padded.controls.resize(n_controls, StripControl::NONE);
                for d in &mut padded.deflection {
                    d.resize(n_controls, 0.0);
                }
                let axes = if vs.is_empty() {
                    // Filled in once every surface is built.
                    StripAxes {
                        ess: Vec3::ZERO,
                        ensy: 0.0,
                        ensz: 0.0,
                        sref: Vec3::ZERO,
                    }
                } else {
                    strip_axes(vs, saxfr)
                };
                let normals = vortex_normals(st.ainc, &no_design, &axes, vs, sl);
                let derivs = normal_derivatives(&normals, &padded);
                let gderivs = design_derivatives(st.ainc, &no_design, ainc_g, &axes, vs, sl);
                let hinge = |n: usize| {
                    let c = sc.controls.get(n).copied().unwrap_or(StripControl::NONE);
                    StripHinge {
                        axis: c.hinge,
                        point: c.hinge_point,
                        duplicate_sign: c.reflect,
                    }
                };
                mesh.strips.push(Strip {
                    surface: index,
                    first_vortex: mesh.vortices.len(),
                    n_vortices: vs.len(),
                    le: st.le,
                    chord: st.chord,
                    le_left: st.le1,
                    chord_left: st.chord1,
                    le_right: st.le2,
                    chord_right: st.chord2,
                    width: st.width,
                    tan_le: st.tan_le,
                    tan_te: st.tan_te,
                    polar: pol.clcd,
                    spanwise: axes.ess,
                    trefftz_normal_y: axes.ensy,
                    trefftz_normal_z: axes.ensz,
                    reference_point: axes.sref,
                    incidence: st.ainc,
                    incidence_edges: [st.ainc1, st.ainc2],
                    incidence_g: ainc_g.clone(),
                    off: false,
                    viscous: pol.viscous,
                    edge_is_section: [false; 2],
                    hinges: (0..n_controls).map(hinge).collect(),
                });
                for (((((v, [slope_control, slope_vortex]), gains), (n, d)), t), g) in vs
                    .iter()
                    .zip(sl)
                    .zip(&padded.deflection)
                    .zip(normals.iter().zip(&derivs))
                    .zip(th)
                    .zip(&gderivs)
                {
                    mesh.vortices.push(VortexElement {
                        left: v.rv1,
                        right: v.rv2,
                        center: v.rv,
                        control_point: v.rc,
                        source_point: v.rs,
                        dx: v.dxv,
                        strip_chord: v.chordv,
                        slope_vortex: *slope_vortex,
                        slope_control: *slope_control,
                        normal_control: n.enc,
                        normal_vortex: n.env,
                        control_gain: gains.clone(),
                        normal_control_d: d.iter().map(|x| x[0]).collect(),
                        normal_vortex_d: d.iter().map(|x| x[1]).collect(),
                        normal_control_g: g.iter().map(|x| x[0]).collect(),
                        normal_vortex_g: g.iter().map(|x| x[1]).collect(),
                        component,
                        enforce_flow_tangency: avl.wake,
                        sees_freestream: avl.albe,
                        aft_nodes: [
                            AftNode {
                                xy: t.xy1,
                                z_lower: t.z1[0],
                                z_upper: t.z1[1],
                            },
                            AftNode {
                                xy: t.xy2,
                                z_lower: t.z2[0],
                                z_upper: t.z2[1],
                            },
                        ],
                    });
                }
            }
            parts = Some(p);
        }
        for (j, n_chord) in empty_strips {
            let first = mesh.strips[j].first_vortex;
            let axes = empty_strip_axes(&mesh.vortices, first, n_chord, saxfr);
            let strip = &mut mesh.strips[j];
            strip.spanwise = axes.ess;
            strip.trefftz_normal_y = axes.ensy;
            strip.trefftz_normal_z = axes.ensz;
            strip.reference_point = axes.sref;
        }
        let shapes = volar_io::avl::read_body_shapes(file, dir);
        let layout = body_layout(file, &shapes).map_err(|e| {
            // T1311: the loader's words for a body shape AVL stops on.
            let refused = match &e {
                BodyLayoutError::Thread { body, .. } => body_refusal(&shapes[*body]),
                BodyLayoutError::ShapeCount { .. } => None,
            };
            AssembleError(refused.unwrap_or_else(|| e.to_string()))
        })?;
        mesh.bodies = layout.bodies;
        mesh.body_nodes = layout.nodes;
        Ok(mesh)
    }
}

impl Mesh {
    /// Redoes the normals for the design deflections `deldes` (`DELDES`,
    /// one per design variable, in the file's order), as ENCALC does with
    /// `LDES` true: each strip's angle gains `AINC_G * DELDES`
    /// ([`Strip::incidence_g`], added one by one), and the vortices'
    /// normals ([`VortexElement::normal_control`], `normal_vortex`), their
    /// control derivatives (`normal_control_d`, `normal_vortex_d`) and
    /// design sensitivities (`normal_control_g`, `normal_vortex_g`) are
    /// computed again from the mesh's own strips and elements. Zero
    /// deflections give [`Mesh::from_avl`]'s normals bit for bit. Strip
    /// axes, geometry and `AINC_G` stay as they are.
    ///
    /// # Panics
    /// If `deldes` has fewer entries than the mesh has design variables.
    // Ported from AVL 3.52 amake.f: ENCALC (part E: lines 1033-1178 with LDES)
    pub fn set_design_deflections(&mut self, deldes: &[f64]) {
        assert!(
            deldes.len() >= self.n_designs,
            "one DELDES per design variable"
        );
        for strip in &self.strips {
            if strip.n_vortices == 0 {
                continue;
            }
            let range = strip.first_vortex..strip.first_vortex + strip.n_vortices;
            let elements = &mut self.vortices[range];
            let vs: Vec<Vortex> = elements
                .iter()
                .map(|v| Vortex {
                    rv1: v.left,
                    rv2: v.right,
                    rv: v.center,
                    rc: v.control_point,
                    rs: v.source_point,
                    dxv: v.dx,
                    chordv: v.strip_chord,
                })
                .collect();
            let slopes: Vec<[f64; 2]> = elements
                .iter()
                .map(|v| [v.slope_control, v.slope_vortex])
                .collect();
            let axes = StripAxes {
                ess: strip.spanwise,
                ensy: strip.trefftz_normal_y,
                ensz: strip.trefftz_normal_z,
                sref: strip.reference_point,
            };
            let terms = design_terms(&strip.incidence_g, deldes);
            let normals = vortex_normals(strip.incidence, &terms, &axes, &vs, &slopes);
            let controls = StripControls {
                controls: strip
                    .hinges
                    .iter()
                    .map(|h| StripControl {
                        hinge: h.axis,
                        ..StripControl::NONE
                    })
                    .collect(),
                deflection: elements.iter().map(|v| v.control_gain.clone()).collect(),
            };
            let derivs = normal_derivatives(&normals, &controls);
            let gderivs = design_derivatives(
                strip.incidence,
                &terms,
                &strip.incidence_g,
                &axes,
                &vs,
                &slopes,
            );
            for (((v, n), d), g) in elements.iter_mut().zip(&normals).zip(&derivs).zip(&gderivs) {
                v.normal_control = n.enc;
                v.normal_vortex = n.env;
                v.normal_control_d = d.iter().map(|x| x[0]).collect();
                v.normal_vortex_d = d.iter().map(|x| x[1]).collect();
                v.normal_control_g = g.iter().map(|x| x[0]).collect();
                v.normal_vortex_g = g.iter().map(|x| x[1]).collect();
            }
        }
    }
}

/// The axes `ENCALC` gives a strip without vortex elements (a surface with
/// `Nchordwise` 0 or below, T608) whose first element would be `first`
/// (from 0) and whose chordwise count is `n_chord` (AVL's `NVSTRP`:
/// `Nchordwise` cut to `KCMAX`, kept when negative). AVL reads the strip's
/// "first" element at `IJFRST(J)`, the element after it, and its "last" one
/// at `IJFRST(J) + NVSTRP(J) - 1`, at or before it. Indices past `NVOR` but
/// within [`NVMAX`] read zeros (a fresh AVL process); past `NVMAX` they run
/// on through the common block `/VRTX_R/` (`RV1`, `RV2`, `RV`, `RC`), so
/// `RV1(:, NVMAX+1)` is `RV2(:, 1)`, as on `nvmax/b16_zero_chord_ydup.avl`.
/// What lies outside that block is not known; it reads as zeros here.
// Ported from AVL 3.52 amake.f: ENCALC (lines 991-1003, a strip with NVSTRP 0 or less)
fn empty_strip_axes(
    vortices: &[VortexElement],
    first: usize,
    n_chord: i32,
    saxfr: f64,
) -> StripAxes {
    // The flat /VRTX_R/ block: array k (RV1, RV2, RV, RC) at Fortran index i.
    let point = |k: i64, i: i64| -> Vec3 {
        let nvmax = NVMAX as i64;
        let flat = k * nvmax + (i - 1);
        if !(0..4 * nvmax).contains(&flat) {
            return Vec3::ZERO;
        }
        let (array, index) = (flat / nvmax, (flat % nvmax) as usize);
        vortices.get(index).map_or(Vec3::ZERO, |v| match array {
            0 => v.left,
            1 => v.right,
            2 => v.center,
            _ => v.control_point,
        })
    };
    let element = |i: i64| Vortex {
        rv1: point(0, i),
        rv2: point(1, i),
        rv: point(2, i),
        rc: Vec3::ZERO,
        rs: Vec3::ZERO,
        dxv: 0.0,
        chordv: 0.0,
    };
    let i_first = first as i64 + 1;
    let i_last = i_first + i64::from(n_chord) - 1;
    strip_axes(&[element(i_first), element(i_last)], saxfr)
}
