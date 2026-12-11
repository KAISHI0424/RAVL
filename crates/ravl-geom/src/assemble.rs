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

use ravl_io::avl::AvlFile;

use crate::input::{body_layout, control_counts, control_slots, design_counts, design_slots};
use crate::mesh::{AftNode, Mesh, Strip, StripHinge, Surface, VortexElement};
use crate::normals::{SAXFR, design_derivatives, normal_derivatives, strip_axes, vortex_normals};
use crate::section::section_shape;
use crate::strips::{
    self, PanelNodes, StripControl, StripControls, StripPolar, avl_surfaces, image_controls,
    image_strips, image_thickness_nodes, image_vortices, outline_slots, surface_area,
    surface_camber_slopes, surface_controls, surface_design_gradients, surface_strip_polars,
    surface_strips, surface_thickness_nodes, surface_vortices,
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

/// One surface's strips, vortices and camber slopes, in AVL's order.
struct SurfaceParts {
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
    /// as Latin-1 ([`ravl_io::text::decode`]), which sets how image names are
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
        let counts = control_counts(file);
        let n_controls = counts.last().copied().unwrap_or(0);
        let slots = control_slots(file);
        let n_designs = file.design_names().len();
        let dcounts = design_counts(file);
        let dslots = design_slots(file);
        let no_design = vec![0.0; n_designs];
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
                shapes.push(section_shape(sec, dir).map_err(|e| {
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
            let n_chord = p.vortices.first().map_or(0, Vec::len);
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
                    // AVL's ENCALC would read the next strip's vortices.
                    return Err(AssembleError(format!(
                        "surface {}: no chordwise vortices (Nchordwise is 0)",
                        s.name
                    )));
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
                let axes = strip_axes(vs, saxfr);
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
        let shapes = ravl_io::avl::read_body_shapes(file, dir);
        let layout = body_layout(file, &shapes).map_err(|e| AssembleError(e.to_string()))?;
        mesh.bodies = layout.bodies;
        mesh.body_nodes = layout.nodes;
        Ok(mesh)
    }
}
