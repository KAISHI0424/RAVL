//! AVL's machine-readable (MRF) listings (aoutmrf.f and the `USEMRF`
//! branches of aoutput.f): every number in `ES23.15`, each line labelled
//! after a `|`, so VOLAR's files diff directly against AVL's.

use volar_io::fortran_fmt::{fortran_es, fortran_i};

use crate::dermatb::{BodyAxisDeriv, BodyAxisDerivatives};
use crate::dermats::{ForceDerivatives, MomentDerivatives, StabilityDeriv, StabilitySummary};
use crate::exec::AxisOptions;
use crate::getvm::{ShearHeader, SurfaceShear};
use crate::influence::ImagePlanes;
use crate::outbody::BodyForceRow;
use crate::outele::ElementSurface;
use crate::outhinge::HingeRow;
use crate::outst::VariableColumn;
use crate::outsurf::{SpanloadRow, SurfaceForceRow, SurfaceStrips};
use crate::outtot::{TotalForceHeader, TotalForceValues, axis_type, byte_field};
use crate::sfforc::References;

/// `ES23.15`.
fn es(x: f64) -> String {
    fortran_es(x, 23, 15)
}

/// Numbers in `ES23.15`, then `gap` blanks and the label.
fn line(values: &[f64], gap: usize, label: &str) -> String {
    let mut out: String = values.iter().map(|x| es(*x)).collect();
    out += &" ".repeat(gap);
    out += label;
    out += "\n";
    out
}

/// `I6` and `|` labels as MRFTOT writes its counts.
fn count(n: usize, label: &str) -> String {
    format!("{}      {label}\n", fortran_i(n as i64, 6))
}

/// MRFTOT's listing, the head of every MRF force and derivative file:
/// `fileid` is its first line (`FT` writes `MRFTOT`'s own callers' ids,
/// `DERMATS` and so on for the derivative listings). The symmetry lines
/// appear only for an image plane (`IYSYM`, `IZSYM` nonzero). `v` holds
/// OUTTOT's numbers, which MRFTOT writes in full.
// Ported from AVL 3.52 aoutmrf.f: MRFTOT
#[must_use]
pub fn total_forces_mrf(
    fileid: &str,
    head: &TotalForceHeader,
    planes: ImagePlanes,
    v: &TotalForceValues,
    controls: &[(&str, f64)],
    designs: &[(&str, f64)],
) -> String {
    let mut out = format!("{fileid}\nVERSION 1.0\nVortex Lattice Output -- Total Forces\n");
    out += &byte_field(head.title, 60);
    out += "\n";
    out += &count(head.n_surfaces, "| # surfaces");
    out += &count(head.n_strips, "| # strips");
    out += &count(head.n_vortices, "| # vortices");
    if planes.iysym > 0 {
        out += &line(&[planes.ysym], 6, "| Y Symmetry: Wall plane");
    }
    if planes.iysym < 0 {
        out += &line(&[planes.ysym], 6, "| Y Symmetry: Free surface");
    }
    if planes.izsym > 0 {
        out += &line(&[planes.zsym], 6, "| Z Symmetry: Ground plane");
    }
    if planes.izsym < 0 {
        out += &line(&[planes.zsym], 6, "| Z Symmetry: Free surface");
    }
    let r = head.refs;
    out += &line(&[r.sref, r.cref, r.bref], 6, "| Sref, Cref, Bref");
    out += &line(&head.xyz_ref, 6, "| Xref, Yref, Zref");
    out += &axis_type(head.axes);
    out += "\n";
    out += &byte_field(head.run_title, 40);
    out += "\n";
    out += &line(&[v.alpha, v.pb2v, v.pb2v_s], 6, "| Alpha, pb/2V, p'b/2V");
    out += &line(&[v.beta, v.qc2v], 6, "| Beta, qc/2V");
    out += &line(&[v.mach, v.rb2v, v.rb2v_s], 6, "| Mach, rb/2V, r'b/2V");
    out += &line(&[v.cx, v.cl_roll, v.cl_roll_s], 6, "| CXtot, Cltot, Cl'tot");
    out += &line(&[v.cy, v.cm], 6, "| CYtot, Cmtot");
    out += &line(&[v.cz, v.cn, v.cn_s], 6, "| CZtot, Cntot, Cn'tot");
    out += &line(&[v.cl], 6, "| CLtot");
    out += &line(&[v.cd], 6, "| CDtot");
    out += &line(&[v.cdv, v.cdi], 6, "| CDvis, CDind");
    out += &line(
        &[v.clff, v.cdff, v.cyff, v.e],
        6,
        "| Trefftz Plane: CLff, CDff, CYff, e",
    );
    for (head, list) in [("CONTROL", controls), ("DESIGN", designs)] {
        out += &format!("{head}\n{}\n", fortran_i(list.len() as i64, 6));
        for (name, value) in list {
            out += &format!("{}  {}\n", es(*value), byte_field(name, 16));
        }
    }
    out
}

/// A row of per-variable values as AVL writes it: `40(ES23.15)` without
/// advancing, then `(2X,A)`; past 40 values the format starts a new line.
fn per_variable(values: &[f64], label: &str) -> String {
    let mut out = String::new();
    for (n, chunk) in values.chunks(40).enumerate() {
        if n > 0 {
            out += "\n";
        }
        out += &chunk.iter().map(|x| es(*x)).collect::<String>();
    }
    out += "  ";
    out += label;
    out += "\n";
    out
}

/// A per-variable row: its label (before the `d*` or `g*`) and its value.
type VariableRow = (&'static str, fn(&VariableColumn) -> f64);

/// DERMATS's eight per-variable rows.
const ST_VARIABLE_ROWS: [VariableRow; 8] = [
    ("| z' force CL  : CL", |c| c.derivs.cl),
    ("| y force CY   : CY", |c| c.derivs.cy),
    ("| x force CD   : CD", |c| c.derivs.cd),
    ("| x' mom.  Cl' : Cl", |c| c.derivs.roll),
    ("| y mom.  Cm   : Cm", |c| c.derivs.pitch),
    ("| z' mom.  Cn  : Cn", |c| c.derivs.yaw),
    ("| Trefftz drag : CDff", |c| c.far_field.cd),
    ("| span eff.    : e", |c| c.far_field.spanef),
];

/// DERMATM's per-variable rows; the design block leaves the drag row out.
const SM_VARIABLE_ROWS: [VariableRow; 8] = [
    ("| z force      : CL", |c| c.derivs.cl),
    ("| y force      : CY", |c| c.derivs.cy),
    ("| x force      : CD", |c| c.derivs.cd),
    ("| roll  x mom. : Cl", |c| c.derivs.roll),
    ("| pitch y mom. : Cm", |c| c.derivs.pitch),
    ("| yaw   z mom. : Cn", |c| c.derivs.yaw),
    ("| Trefftz drag : CDff", |c| c.far_field.cd),
    ("| span eff.    : e", |c| c.far_field.spanef),
];

/// The control or design block: the count, the names, then `rows`.
fn variable_block(
    columns: &[VariableColumn],
    letter: char,
    count_label: &str,
    rows: &[VariableRow],
) -> String {
    let mut out = format!("{}  {count_label}\n", fortran_i(columns.len() as i64, 4));
    if columns.is_empty() {
        return out;
    }
    for c in columns {
        out += &byte_field(c.name, 16);
        out += "\n";
    }
    for (label, pick) in rows {
        let values: Vec<f64> = columns.iter().map(pick).collect();
        out += &per_variable(&values, &format!("{label}{letter}*"));
    }
    out
}

/// The neutral point and spiral-parameter lines that end DERMATS's and
/// DERMATM's listings (`-1.0E30` where AVL has none).
fn summary_lines(summary: &StabilitySummary) -> String {
    let missing = StabilitySummary::MISSING;
    line(
        &[summary.neutral_point.unwrap_or(missing)],
        2,
        "| Neutral point  Xnp",
    ) + &line(
        &[summary.spiral.unwrap_or(missing)],
        2,
        "| Clb Cnr / Clr Cnb ( > 1 if spirally stable )",
    )
}

/// DERMATS's machine-readable listing after MRFTOT's
/// ([`total_forces_mrf`] with `fileid` `DERMATS`): the stability-axis
/// derivatives, the control and design blocks, the neutral point and the
/// spiral parameter (`-1.0E30` where AVL has none).
// Ported from AVL 3.52 aoutput.f: DERMATS (the MRF output)
#[must_use]
pub fn stability_derivatives_mrf(
    force: &ForceDerivatives,
    moment: &MomentDerivatives,
    controls: &[VariableColumn],
    designs: &[VariableColumn],
    summary: &StabilitySummary,
) -> String {
    let six: [(&StabilityDeriv, &str, &str); 6] = [
        (&force.cl, "| z' force CL  : ", "CL"),
        (&force.cy, "| y force CY   : ", "CY"),
        (&force.cd, "| x' force CD  : ", "CD"),
        (&moment.cl, "| x' mom.  Cl' : ", "Cl"),
        (&moment.cm, "| y  mom.  Cm  : ", "Cm"),
        (&moment.cn, "| z' mom.  Cn' : ", "Cn"),
    ];
    let mut out = String::from("\nStability-axis derivatives...\nalpha, beta\n");
    for (d, label, q) in &six {
        out += &line(&[d.alpha, d.beta], 2, &format!("{label}{q}a, {q}b"));
    }
    out += "roll rate  p', pitch rate  q', yaw rate  r'\n";
    for (d, label, q) in &six {
        out += &line(&[d.p, d.q, d.r], 2, &format!("{label}{q}p, {q}q, {q}r"));
    }
    out += &variable_block(controls, 'd', "| # control vars", &ST_VARIABLE_ROWS);
    out += &variable_block(designs, 'g', "| # design vars", &ST_VARIABLE_ROWS);
    out += &summary_lines(summary);
    out
}

/// DERMATM's machine-readable listing after MRFTOT's
/// ([`total_forces_mrf`] with `fileid` `DERMATM`): the forces in
/// stability axes and the moments about the body axes by alpha, beta and
/// the body rates, the control and design blocks (the design block has no
/// `CDg*` row, which the text listing prints), the neutral point and the
/// spiral parameter.
// Ported from AVL 3.52 aoutput.f: DERMATM (the MRF output)
#[must_use]
pub fn body_moment_derivatives_mrf(
    force: &ForceDerivatives,
    moment: &MomentDerivatives,
    controls: &[VariableColumn],
    designs: &[VariableColumn],
    summary: &StabilitySummary,
) -> String {
    let six: [(&StabilityDeriv, &str, &str, &str); 6] = [
        (&force.cl, "| z force CL   : ", "| z force      : ", "CL"),
        (&force.cy, "| y force CY   : ", "| y force      : ", "CY"),
        (&force.cd, "| x force CD   : ", "| x force      : ", "CD"),
        (&moment.cl, "| roll  x mom. : ", "| roll  x mom. : ", "Cl"),
        (&moment.cm, "| pitch y mom. : ", "| pitch y mom. : ", "Cm"),
        (&moment.cn, "| yaw   z mom. : ", "| yaw   z mom. : ", "Cn"),
    ];
    let mut out = String::from("\nDerivatives...\nalpha, beta\n");
    for (d, label, _, q) in &six {
        out += &line(&[d.alpha, d.beta], 2, &format!("{label}{q}a, {q}b"));
    }
    out += "roll rate  p, pitch rate  q, yaw rate  r\n";
    for (d, _, label, q) in &six {
        out += &line(&[d.p, d.q, d.r], 2, &format!("{label}{q}p, {q}q, {q}r"));
    }
    let no_drag: Vec<VariableRow> = SM_VARIABLE_ROWS
        .iter()
        .copied()
        .filter(|(label, _)| !label.ends_with(": CD"))
        .collect();
    out += &variable_block(controls, 'd', "| # control vars", &SM_VARIABLE_ROWS);
    out += &variable_block(designs, 'g', "| # design vars", &no_drag);
    out += &summary_lines(summary);
    out
}

/// The body-axis rows' labels: the quantity and its coefficient name.
const BODY_ROWS: [(&str, &str); 6] = [
    ("| x force CX : ", "CX"),
    ("| y force CY : ", "CY"),
    ("| z force CZ : ", "CZ"),
    ("| x mom.  Cl : ", "Cl"),
    ("| y mom.  Cm : ", "Cm"),
    ("| z mom.  Cn : ", "Cn"),
];

/// DERMATB's control or design block: the count, the names in `A`
/// (16 bytes), the six rows.
fn body_variable_block(
    names: &[&str],
    columns: &[BodyAxisDeriv],
    letter: char,
    count_label: &str,
) -> String {
    let mut out = format!(
        "{}  {count_label}
",
        fortran_i(columns.len() as i64, 4)
    );
    if columns.is_empty() {
        return out;
    }
    for n in names {
        out += &byte_field(n, 16);
        out += "\n";
    }
    for (row, (label, q)) in BODY_ROWS.iter().enumerate() {
        let values: Vec<f64> = columns.iter().map(|c| c.rows()[row]).collect();
        out += &per_variable(&values, &format!("{label}{q}{letter}*"));
    }
    out
}

/// DERMATB's machine-readable listing after MRFTOT's
/// ([`total_forces_mrf`] with `fileid` `DERMATB`): the body-axis
/// derivatives by u, v, w and by the rates, then the control and design
/// blocks. AVL's label of the `CX` rate row reads `CXp, CXq ,CXr`.
// Ported from AVL 3.52 aoutput.f: DERMATB (the MRF output)
#[must_use]
pub fn body_axis_derivatives_mrf(
    m: &BodyAxisDerivatives,
    control_names: &[&str],
    design_names: &[&str],
) -> String {
    assert_eq!(control_names.len(), m.controls.len(), "control names");
    assert_eq!(design_names.len(), m.designs.len(), "design names");
    let mut out = String::from(
        "\nGeometry-axis derivatives...\naxial   vel. u, sideslip vel. v, normal  vel. w\n",
    );
    for (row, (label, q)) in BODY_ROWS.iter().enumerate() {
        let values = m.velocity.map(|c| c.rows()[row]);
        out += &line(&values, 2, &format!("{label}{q}u, {q}v, {q}w"));
    }
    out += "roll rate  p, pitch rate  q, yaw rate  r\n";
    for (row, (label, q)) in BODY_ROWS.iter().enumerate() {
        let values = m.rate.map(|c| c.rows()[row]);
        let names = if row == 0 {
            "CXp, CXq ,CXr".to_string()
        } else {
            format!("{q}p, {q}q, {q}r")
        };
        out += &line(&values, 2, &format!("{label}{names}"));
    }
    out += &body_variable_block(control_names, &m.controls, 'd', "| # control vars");
    out += &body_variable_block(design_names, &m.designs, 'g', "| # design vars");
    out
}

/// The head of the surface and strip files: id, version, axes,
/// references.
fn reference_head(id: &str, refs: References, xyz_ref: [f64; 3], axes: AxisOptions) -> String {
    let mut out = format!("{id}\nVERSION 1.0\n{}\n", axis_type(axes));
    out += &line(&[refs.sref, refs.cref, refs.bref], 6, "| Sref, Cref, Bref");
    out += &line(&xyz_ref, 6, "| Xref, Yref, Zref");
    out
}

/// A name as AVL's `STRIP` leaves a `CHARACTER*40` title.
fn stripped(name: &str) -> String {
    byte_field(name, 40).trim_matches(' ').to_string()
}

/// MRFSURF's listing (the `FN` command's MRF file): per surface its name
/// (stripped), its loads with the stability-axis side force `CYSURF`, and
/// its loads referred to its own area and chord.
// Ported from AVL 3.52 aoutmrf.f: MRFSURF
#[must_use]
pub fn surface_forces_mrf(
    refs: References,
    xyz_ref: [f64; 3],
    axes: AxisOptions,
    rows: &[SurfaceForceRow],
) -> String {
    let mut out = reference_head("SURF", refs, xyz_ref, axes);
    out += &count(rows.len(), "| # surfaces");
    for (n, r) in rows.iter().enumerate() {
        let num = fortran_i(n as i64 + 1, 3);
        out += &format!("SURFACE\n{}\n", stripped(r.name));
        let values = [
            r.area,
            r.cl,
            r.cd,
            r.cm,
            r.cy_stability,
            r.cn,
            r.cl_roll,
            r.cd - r.cdv,
            r.cdv,
        ];
        out += &format!(
            "{num} {} | Surface Forces (referred to Sref,Cref,Bref, moments in body axes about Xref,Yref,Zref) : n Area CL CD Cm CY Cn Cl CDi CDv\n",
            values.iter().map(|x| es(*x)).collect::<String>()
        );
        let local = [
            r.area,
            r.mean_chord,
            r.cl_local,
            r.cd_local,
            r.cdv * refs.sref / r.area,
        ];
        out += &format!(
            "{num} {} | Surface Forces (referred to Ssurf, Cave about root LE on hinge axis) : n Ssurf Cave cl cd cdv\n",
            local.iter().map(|x| es(*x)).collect::<String>()
        );
    }
    out
}

/// MRFSTRP's listing (the `FS` command's MRF file): per surface its name
/// (in 40 bytes), counts, size and loads, then every strip's line with
/// the centre of pressure unbounded ([`crate::StripForceRow::xcp_raw`]).
///
/// # Panics
/// If a block's `strips` do not number `n_span`.
// Ported from AVL 3.52 aoutmrf.f: MRFSTRP
#[must_use]
pub fn strip_forces_mrf(
    refs: References,
    xyz_ref: [f64; 3],
    axes: AxisOptions,
    blocks: &[SurfaceStrips],
) -> String {
    let i = |k: usize, w: usize| fortran_i(k as i64, w);
    let mut out = reference_head("STRP", refs, xyz_ref, axes);
    out +=
        "Surface and Strip Forces by surface (referred to Sref,Cref,Bref about Xref,Yref,Zref)\n";
    out += &count(blocks.len(), "| surfaces");
    for (n, b) in blocks.iter().enumerate() {
        assert_eq!(b.strips.len(), b.n_span, "one line per strip");
        let r = &b.surface;
        out += &format!("SURFACE\n{}\n", byte_field(r.name, 40));
        out += &format!(
            "{} {} {} {}    | Surface #, # Chordwise, # Spanwise, First strip\n",
            i(n + 1, 4),
            i(b.n_chord, 4),
            i(b.n_span, 4),
            i(b.first_strip, 4)
        );
        out += &line(
            &[r.area, r.mean_chord],
            3,
            "| Surface area Ssurf, Ave. chord Cave",
        );
        out += &line(
            &[
                r.cl,
                r.cl_roll,
                r.cy_stability,
                r.cm,
                r.cd,
                r.cn,
                r.cd - r.cdv,
                r.cdv,
            ],
            3,
            "| CLsurf, Clsurf, CYsurf, Cmsurf, CDsurf, Cnsurf, CDisurf, CDvsurf; Forces referred to Sref, Cref, Bref about Xref, Yref, Zref",
        );
        out += &line(
            &[r.cl_local, r.cd_local],
            3,
            "| CL_srf CD_srf; Forces referred to Ssurf, Cave",
        );
        out += "Strip Forces referred to Strip Area, Chord\n";
        out += "j, Xle, Yle, Zle, Chord, Area, c_cl, ai, cl_perp, cl, cd, cdv, cm_c/4, cm_LE, C.P.x/c\n";
        for (jj, s) in b.strips.iter().enumerate() {
            out += &i(b.first_strip + jj, 4);
            for x in [
                s.le[0],
                s.le[1],
                s.le[2],
                s.chord,
                s.area,
                s.cnc,
                s.dwwake,
                s.cl_perp,
                s.cl,
                s.cd,
                s.cdv,
                s.cm_c4,
                s.cm_le,
                s.xcp_raw(),
            ] {
                out += &es(x);
            }
            out += "\n";
        }
    }
    out
}

/// MRFBODY's listing (the `FB` command's MRF file): per body its name
/// and one line of its size and loads (moments in body axes about
/// `XYZREF`, the roll and yaw moments times `DIR`).
///
/// AVL's own file has 40 NUL bytes where the name should be: MRFBODY
/// strips and writes `BTITLE(N)` with `N` never set in that routine, so
/// it reads memory outside the title array. VOLAR writes the body's name
/// there instead, stripped as AVL's `STRIP` leaves it.
// Ported from AVL 3.52 aoutmrf.f: MRFBODY
#[must_use]
pub fn body_forces_mrf(
    refs: References,
    xyz_ref: [f64; 3],
    axes: AxisOptions,
    rows: &[BodyForceRow],
) -> String {
    let mut out = reference_head("BODY", refs, xyz_ref, axes);
    out += &format!("{} | # bodies\n", fortran_i(rows.len() as i64, 4));
    for (n, r) in rows.iter().enumerate() {
        out += &format!("BODY\n{}\n", stripped(r.name));
        out += &fortran_i(n as i64 + 1, 4);
        out += " ";
        for x in [
            r.length,
            r.surface_area,
            r.volume,
            r.cl,
            r.cd,
            r.cm,
            r.cy,
            r.cn,
            r.cl_roll,
        ] {
            out += &es(x);
        }
        out += " | Body Forces (referred to Sref,Cref,Bref about Xref,Yref,Zref) : Ibdy Length Asurf Vol CL CD Cm CY Cn Cl\n";
    }
    out
}

/// MRFELE's listing (the `FE` command's MRF file): per surface its name
/// (all 40 bytes), counts, loads and loads referred to its own area; per
/// strip its geometry and loads; per vortex its midpoint, `DXV`, camber
/// slope and loading `dCp`.
// Ported from AVL 3.52 aoutmrf.f: MRFELE
#[must_use]
pub fn element_forces_mrf(
    refs: References,
    xyz_ref: [f64; 3],
    axes: AxisOptions,
    blocks: &[ElementSurface],
) -> String {
    let i = |k: usize, w: usize| fortran_i(k as i64, w);
    let mut out = reference_head("ELE", refs, xyz_ref, axes);
    out += "Vortex Strengths (by surface, by strip)\n";
    out += &count(blocks.len(), "| # surfaces");
    let mut vortex = 1;
    for (n, b) in blocks.iter().enumerate() {
        assert_eq!(b.strips.len(), b.n_span, "one block per strip");
        let r = &b.surface;
        out += &format!("SURFACE\n{}\n", byte_field(r.name, 40));
        out += &format!(
            "{} {} {} {}    | Surface #, # Chordwise, # Spanwise, First strip\n",
            i(n + 1, 4),
            i(b.n_chord, 4),
            i(b.n_span, 4),
            i(b.first_strip, 4)
        );
        out += &line(&[r.area, r.mean_chord], 3, "| Surface area, Ave. chord");
        out += &line(
            &[
                r.cl,
                r.cl_roll,
                r.cy_stability,
                r.cm,
                r.cd,
                r.cn,
                r.cd - r.cdv,
                r.cdv,
            ],
            3,
            "| CLsurf, Clsurf, CYsurf, Cmsurf, CDsurf, Cnsurf, CDisurf, CDvsurf",
        );
        out += &line(
            &[r.cl_local, r.cd_local],
            3,
            "| CL_srf CD_srf; Forces referred to Ssurf, Cave about hinge axis thru LE",
        );
        for (jj, s) in b.strips.iter().enumerate() {
            assert_eq!(s.elements.len(), b.n_chord, "one line per vortex");
            out += "STRIP\n";
            out += &format!(
                "{}{}{}  | Strip #, # Chordwise, First Vortex\n",
                i(b.first_strip + jj, 4),
                i(b.n_chord, 4),
                i(vortex, 4)
            );
            out += &line(
                &[
                    s.le[0],
                    s.chord,
                    s.incidence,
                    s.le[1],
                    s.width,
                    s.area,
                    s.le[2],
                    s.dihedral,
                ],
                2,
                "| Xle, Ave. Chord, Incidence (deg), Yle, Strip Width, Strip Area, Zle, Strip Dihed (deg)",
            );
            out += &line(
                &[
                    s.cl, s.cd, s.cdv, s.cn, s.ca, s.cnc, s.dwwake, s.cm_le, s.cm_c4,
                ],
                2,
                "| cl, cd, cdv, cn, ca, cnc, wake dnwsh, cmLE, cm c/4",
            );
            for e in &s.elements {
                out += &i(vortex, 4);
                out += &line(
                    &[e.mid[0], e.mid[1], e.mid[2], e.dx, e.slope, e.dcp],
                    2,
                    "| I, X, Y, Z, DX, Slope, dCp",
                );
                vortex += 1;
            }
        }
    }
    out
}

/// MRFHINGE's listing (the `HM` command's MRF file): the references and
/// one line per control, its `CHINGE` and its name in 16 bytes (the
/// deflection is not written).
// Ported from AVL 3.52 aoutmrf.f: MRFHINGE
#[must_use]
pub fn hinge_moments_mrf(refs: References, axes: AxisOptions, rows: &[HingeRow]) -> String {
    let mut out = format!("HINGE\nVERSION 1.0\n{}\n", axis_type(axes));
    out += &line(&[refs.sref, refs.cref], 6, "| Sref, Cref");
    out += &format!("{}  | # controls\n", fortran_i(rows.len() as i64, 4));
    for r in rows {
        out += &format!(
            "{}  {}  | Control Hinge Moments (referred to Sref, Cref) : Chinge, Control\n",
            es(r.chinge),
            byte_field(r.name, 16)
        );
    }
    out
}

/// MRFCNC's listing (the `CN` command's MRF file): per strip its first
/// vortex's bound-leg midpoint, `CNC`, the local `cl`, the chord, the
/// width and the area, all in ES23.15.
// Ported from AVL 3.52 aoutmrf.f: MRFCNC
#[must_use]
pub fn spanload_mrf(rows: &[SpanloadRow]) -> String {
    let mut out =
        String::from("CNC\nVERSION 1.0\nStrip Loadings:  XM, YM, ZM, CNCM, CLM, CHM, DYM, ASM\n");
    out += &format!("{}   | # strips\n", fortran_i(rows.len() as i64, 4));
    for r in rows {
        out += &line(&r.values(), 0, "");
    }
    out
}

/// MRFVM's listing (the `VM` command's MRF file): the state, then per
/// surface its name (all 40 bytes), number and strip count, y range and
/// curve (root, one station per strip, tip), all in ES23.15.
// Ported from AVL 3.52 aoutmrf.f: MRFVM
#[must_use]
pub fn shear_bending_mrf(head: &ShearHeader, surfaces: &[(&str, &SurfaceShear)]) -> String {
    let mut out = String::from("VM\nVERSION 1.0\nShear/q and Bending Moment/q vs Y\n");
    out += &byte_field(head.title, 60);
    out += "\n";
    out += &line(
        &[
            head.mach,
            head.alpha,
            head.cl,
            head.beta,
            head.refs.sref,
            head.refs.bref,
        ],
        2,
        "| Mach, alpha, CLtot, beta, Sref, Bref",
    );
    out += &count(surfaces.len(), "| # surfaces");
    let curve = "| 2Y/Bref, Vz/(q*Sref), Mx/(q*Bref*Sref)";
    for (n, (name, s)) in surfaces.iter().enumerate() {
        out += "SURFACE\n";
        out += &byte_field(name, 40);
        out += "\n";
        out += &format!(
            "{} {}    | Surface #, # strips\n",
            fortran_i(n as i64 + 1, 4),
            fortran_i(s.strips.len() as i64, 4)
        );
        out += &line(&[s.y_min, s.y_max], 2, "| 2Ymin/Bref, 2Ymax/Bref");
        let p = |p: &crate::getvm::ShearStation| [p.y, p.shear, p.moment];
        out += &line(&p(&s.root), 2, &format!("{curve} : root"));
        for station in &s.strips {
            out += &line(&p(station), 2, curve);
        }
        out += &line(&p(&s.tip), 2, &format!("{curve} : tip"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dermats::VariableDerivative;
    use crate::exec::AxisOptions;
    use crate::sfforc::References;
    use crate::tpforc::FarFieldValues;

    fn head<'a>(title: &'a str, run: &'a str) -> TotalForceHeader<'a> {
        TotalForceHeader {
            title,
            n_surfaces: 5,
            n_strips: 41,
            n_vortices: 1234567,
            refs: References {
                sref: 9.0,
                cref: 0.9,
                bref: 10.0,
            },
            xyz_ref: [0.65, 0.0, -0.0],
            axes: AxisOptions::default(),
            run_title: run,
        }
    }

    const NO_PLANES: ImagePlanes = ImagePlanes {
        iysym: 0,
        ysym: 0.0,
        izsym: 0,
        zsym: 0.0,
    };

    #[test]
    fn the_head_of_every_mrf_file() {
        let v = TotalForceValues {
            alpha: 2.5,
            cl: 0.5,
            e: 0.875,
            ..TotalForceValues::default()
        };
        let text = total_forces_mrf(
            "FT",
            &head("Vanilla", "cruise"),
            NO_PLANES,
            &v,
            &[("flap", 0.25)],
            &[],
        );
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            &lines[..3],
            ["FT", "VERSION 1.0", "Vortex Lattice Output -- Total Forces"]
        );
        assert_eq!(lines[3], format!("Vanilla{}", " ".repeat(53)));
        assert_eq!(lines[4], "     5      | # surfaces");
        // I6 has no room for a seventh digit.
        assert_eq!(lines[6], "******      | # vortices");
        assert_eq!(
            lines[7],
            "  9.000000000000000E+00  9.000000000000000E-01  1.000000000000000E+01      | Sref, Cref, Bref"
        );
        assert_eq!(
            lines[8],
            "  6.500000000000000E-01  0.000000000000000E+00 -0.000000000000000E+00      | Xref, Yref, Zref"
        );
        assert_eq!(
            lines[9],
            "Standard axis orientation,  X fwd, Z down         "
        );
        assert_eq!(lines[10], format!("cruise{}", " ".repeat(34)));
        assert!(lines[11].starts_with("  2.500000000000000E+00  0.000000000000000E+00"));
        assert!(lines[11].ends_with("      | Alpha, pb/2V, p'b/2V"));
        assert_eq!(lines[17], "  5.000000000000000E-01      | CLtot");
        assert_eq!(
            lines[20],
            "  0.000000000000000E+00  0.000000000000000E+00  0.000000000000000E+00  8.750000000000000E-01      | Trefftz Plane: CLff, CDff, CYff, e"
        );
        assert_eq!(
            &lines[21..],
            [
                "CONTROL",
                "     1",
                "  2.500000000000000E-01  flap            ",
                "DESIGN",
                "     0",
            ]
        );
    }

    #[test]
    fn symmetry_lines_only_for_image_planes() {
        let v = TotalForceValues::default();
        let planes = ImagePlanes {
            iysym: 1,
            ysym: 0.0,
            izsym: -1,
            zsym: -0.5,
        };
        let text = total_forces_mrf("ST", &head("x", "y"), planes, &v, &[], &[]);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            &lines[7..9],
            [
                "  0.000000000000000E+00      | Y Symmetry: Wall plane",
                " -5.000000000000000E-01      | Z Symmetry: Free surface",
            ]
        );
        let other = ImagePlanes {
            iysym: -1,
            izsym: 1,
            ..planes
        };
        let text = total_forces_mrf("ST", &head("x", "y"), other, &v, &[], &[]);
        assert!(text.contains("| Y Symmetry: Free surface\n"));
        assert!(text.contains("| Z Symmetry: Ground plane\n"));
    }

    fn d(x: f64) -> StabilityDeriv {
        StabilityDeriv {
            alpha: x,
            beta: -x,
            p: 2.0 * x,
            q: 0.5,
            r: -0.25,
        }
    }

    fn column(name: &str, x: f64) -> VariableColumn<'_> {
        VariableColumn {
            name,
            derivs: VariableDerivative {
                cl: x,
                cy: 0.0,
                cd: 0.0,
                roll: 0.0,
                pitch: 0.0,
                yaw: 0.0,
            },
            far_field: FarFieldValues {
                cl: 0.0,
                cy: 0.0,
                cd: 0.0,
                spanef: -x,
            },
        }
    }

    #[test]
    fn the_derivative_listing() {
        let force = ForceDerivatives {
            cl: d(1.0),
            cy: d(0.5),
            cd: d(0.25),
        };
        let moment = MomentDerivatives {
            cl: d(-1.0),
            cm: d(0.125),
            cn: d(2.0),
        };
        let summary = StabilitySummary {
            neutral_point: Some(0.5),
            spiral: None,
        };
        let names: Vec<String> = (0..41).map(|k| format!("c{k}")).collect();
        let controls: Vec<VariableColumn> = names.iter().map(|n| column(n, 1.0)).collect();
        let text = stability_derivatives_mrf(&force, &moment, &controls, &[], &summary);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            &lines[..3],
            ["", "Stability-axis derivatives...", "alpha, beta"]
        );
        assert_eq!(
            lines[3],
            "  1.000000000000000E+00 -1.000000000000000E+00  | z' force CL  : CLa, CLb"
        );
        assert_eq!(lines[9], "roll rate  p', pitch rate  q', yaw rate  r'");
        assert!(lines[13].ends_with("  | x' mom.  Cl' : Clp, Clq, Clr"));
        assert_eq!(lines[16], "  41  | # control vars");
        assert_eq!(lines[17], format!("c0{}", " ".repeat(14)));
        // 41 values: 40 on a line, the last on the next with the label.
        let cl_rows = 17 + 41;
        assert_eq!(lines[cl_rows].len(), 40 * 23);
        assert_eq!(
            lines[cl_rows + 1],
            "  1.000000000000000E+00  | z' force CL  : CLd*"
        );
        assert_eq!(
            *lines.last().unwrap(),
            " -1.000000000000000E+30  | Clb Cnr / Clr Cnb ( > 1 if spirally stable )"
        );
        assert_eq!(
            lines[lines.len() - 2],
            "  5.000000000000000E-01  | Neutral point  Xnp"
        );
        assert_eq!(lines[lines.len() - 3], "   0  | # design vars");
    }
}
