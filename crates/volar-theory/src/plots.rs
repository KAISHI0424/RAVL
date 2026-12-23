//! Plots for the theory pages, written as SVG text so they can be committed
//! and checked: `cargo run -p volar-theory --bin theory-plots` rewrites them,
//! and a test fails if a committed plot is out of date.

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use volar_aero::cdcl;
use volar_io::avl::parse_avl;

/// One `CDCL` polar found in a sample file.
#[derive(Debug, Clone, PartialEq)]
pub struct SamplePolar {
    /// Where it was found, for example `testcdcl-section.avl, section 2`.
    pub label: String,
    /// `[CLneg, CDneg, CLmin, CDmin, CLpos, CDpos]`, as AVL stores it.
    pub polar: [f64; 6],
}

/// Every `CDCL` polar in AVL's sample files, in file order: surface
/// defaults first, then each section's own.
pub fn sample_polars() -> Vec<SamplePolar> {
    let mut out = Vec::new();
    for case in volar_testdata::sample_cases() {
        let path = volar_testdata::sample_path(&format!("{case}.avl"));
        let Ok(bytes) = fs::read(&path) else { continue };
        let text = String::from_utf8_lossy(&bytes);
        let Ok(file) = parse_avl(&text) else { continue };
        for surf in &file.surfaces {
            let mut push = |where_: String, c: &volar_io::avl::CdCl| {
                let o = c.ordered();
                out.push(SamplePolar {
                    label: format!("{case}.avl, {} {where_}", surf.name),
                    polar: [o[0][0], o[0][1], o[1][0], o[1][1], o[2][0], o[2][1]],
                });
            };
            if let Some(c) = &surf.cdcl {
                push("(surface default)".into(), c);
            }
            for (i, sec) in surf.sections.iter().enumerate() {
                if let Some(c) = &sec.cdcl {
                    push(format!("section {}", i + 1), c);
                }
            }
        }
    }
    out
}

/// Number of points drawn along each polar.
pub const POLAR_POINTS: usize = 241;

/// The (CD, CL) points drawn for a polar: CL from 0.3 below CLneg to 0.3
/// above CLpos, evaluated with VOLAR's port of AVL's `CDCL`.
pub fn polar_curve(polar: &[f64; 6]) -> Vec<(f64, f64)> {
    let (lo, hi) = (polar[0] - 0.3, polar[4] + 0.3);
    (0..POLAR_POINTS)
        .map(|i| {
            let cl = lo + (hi - lo) * i as f64 / (POLAR_POINTS - 1) as f64;
            let (cd, _) = cdcl(polar, cl).expect("sample polars are ordered");
            (cd, cl)
        })
        .collect()
}

const COLORS: [&str; 4] = ["#2a6fb0", "#c2571a", "#3a8a3a", "#8a3a8a"];

/// SVG of every polar in `polars`: CD across, CL up, as in AVL's diagram in
/// `cdcl.f`, with the three defining points marked.
pub fn cdcl_svg(polars: &[SamplePolar]) -> String {
    let (w, h) = (640.0, 420.0);
    let (left, right, top, bottom) = (70.0, 20.0, 20.0, 60.0);
    let curves: Vec<Vec<(f64, f64)>> = polars.iter().map(|p| polar_curve(&p.polar)).collect();
    let cd_max = 0.12;
    let (cl_min, cl_max) = (-1.0, 2.0);
    let sx = |cd: f64| left + (w - left - right) * cd / cd_max;
    let sy = |cl: f64| top + (h - top - bottom) * (cl_max - cl) / (cl_max - cl_min);

    let mut s = String::new();
    let _ = writeln!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"sans-serif\" font-size=\"12\">"
    );
    let _ = writeln!(s, "<rect width=\"{w}\" height=\"{h}\" fill=\"white\"/>");
    // Axes and grid.
    for i in 0..=6 {
        let cd = cd_max * f64::from(i) / 6.0;
        let x = sx(cd);
        let _ = writeln!(
            s,
            "<line x1=\"{x:.2}\" y1=\"{:.2}\" x2=\"{x:.2}\" y2=\"{:.2}\" stroke=\"#ddd\"/><text x=\"{x:.2}\" y=\"{:.2}\" text-anchor=\"middle\">{cd:.2}</text>",
            sy(cl_max),
            sy(cl_min),
            sy(cl_min) + 16.0
        );
    }
    for i in 0..=6 {
        let cl = cl_min + (cl_max - cl_min) * f64::from(i) / 6.0;
        let y = sy(cl);
        let _ = writeln!(
            s,
            "<line x1=\"{:.2}\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke=\"#ddd\"/><text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\">{cl:.1}</text>",
            sx(0.0),
            sx(cd_max),
            sx(0.0) - 6.0,
            y + 4.0
        );
    }
    let _ = writeln!(
        s,
        "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\">CD (profile drag)</text>",
        sx(cd_max / 2.0),
        h - 12.0
    );
    let _ = writeln!(
        s,
        "<text x=\"16\" y=\"{:.2}\" text-anchor=\"middle\" transform=\"rotate(-90 16 {:.2})\">CL (section lift)</text>",
        sy(0.5),
        sy(0.5)
    );
    for (k, (p, c)) in polars.iter().zip(&curves).enumerate() {
        let color = COLORS[k % COLORS.len()];
        let pts: Vec<String> = c
            .iter()
            .filter(|(cd, cl)| *cd <= cd_max && (cl_min..=cl_max).contains(cl))
            .map(|&(cd, cl)| format!("{:.3},{:.3}", sx(cd), sy(cl)))
            .collect();
        // Dashed after the first, so identical polars stay visible.
        let dash = if k == 0 {
            ""
        } else {
            " stroke-dasharray=\"8 5\""
        };
        let _ = writeln!(
            s,
            "<polyline data-polar=\"{k}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"2\"{dash} points=\"{}\"/>",
            pts.join(" ")
        );
        for j in 0..3 {
            let (cl, cd) = (p.polar[2 * j], p.polar[2 * j + 1]);
            let _ = writeln!(
                s,
                "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"4\" fill=\"{color}\"/>",
                sx(cd),
                sy(cl)
            );
        }
        // Legend in the empty area right of the curves' nose.
        let ly = sy(0.85) + 18.0 * k as f64;
        let _ = writeln!(
            s,
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"14\" height=\"4\" fill=\"{color}\"/><text x=\"{:.2}\" y=\"{:.2}\">{}</text>",
            sx(0.052),
            ly - 4.0,
            sx(0.052) + 20.0,
            ly + 1.0,
            p.label
        );
    }
    s.push_str("</svg>\n");
    s
}

/// Where the CDCL plot is committed.
pub fn cdcl_svg_path() -> PathBuf {
    volar_testdata::workspace_root()
        .join("docs")
        .join("theory")
        .join("cdcl-polars.svg")
}

/// One row of the spacing plot: a spanwise law (`SPACER`) or a chordwise
/// one (`CSPACER`).
#[derive(Debug, Clone, PartialEq)]
pub struct SpacingRow {
    /// Label drawn left of the row, for example `cosine (1.0)`.
    pub label: String,
    /// Strip or panel-edge fractions from 0 to 1.
    pub nodes: Vec<f64>,
    /// Chordwise rows only: bound-vortex fractions (`XVR`).
    pub vortices: Vec<f64>,
    /// Control-point fractions: `XCP` chordwise; spanwise, the even
    /// `SPACER` nodes MAKESURF uses for `YCP`.
    pub controls: Vec<f64>,
}

/// Spanwise strips per row of the spacing plot. MAKESURF calls `SPACER`
/// with `2 n + 1` points: the odd ones (1-based) are strip edges, the even
/// ones control points (`amake.f` lines 139 to 145).
pub const SPAN_STRIPS: usize = 6;
/// Chordwise panels per row of the spacing plot.
pub const SPACING_PANELS: usize = 8;
/// Spanwise parameters drawn, with their names (AVL's documentation, lines
/// 1086 to 1105).
pub const SPAN_LAWS: [(f64, &str); 5] = [
    (0.0, "equal"),
    (1.0, "cosine"),
    (2.0, "sine"),
    (-2.0, "minus sine"),
    (1.5, "half cosine, half sine"),
];
/// Chordwise parameters drawn.
pub const CHORD_LAWS: [(f64, &str); 2] = [(0.0, "equal"), (1.0, "cosine")];

/// The rows of the spacing plot, computed with VOLAR's ports of `SPACER` and
/// `CSPACER` (`CLAF` = 1).
pub fn spacing_rows() -> Vec<SpacingRow> {
    let mut rows: Vec<SpacingRow> = SPAN_LAWS
        .iter()
        .map(|&(p, name)| {
            let f = volar_geom::spacing::spacer(2 * SPAN_STRIPS + 1, p);
            SpacingRow {
                label: format!("SPACER {p:.1}: {name}"),
                nodes: f.iter().step_by(2).copied().collect(),
                vortices: Vec::new(),
                controls: f.iter().skip(1).step_by(2).copied().collect(),
            }
        })
        .collect();
    for &(c, name) in &CHORD_LAWS {
        let cs = volar_geom::spacing::cspacer(SPACING_PANELS, c, 1.0);
        rows.push(SpacingRow {
            label: format!("CSPACER {c:.1}: {name}"),
            nodes: cs.edges,
            vortices: cs.vortex,
            controls: cs.control,
        });
    }
    rows
}

/// SVG of the spacing rows: a tick per strip or panel edge, a dot per bound
/// vortex and a ring per control point. Each mark carries its exact value in
/// `data-x` (Rust's shortest round-trip form), so a test can read it back.
pub fn spacing_svg(rows: &[SpacingRow]) -> String {
    let (w, row_h, top) = (720.0, 56.0, 30.0);
    let h = top + row_h * rows.len() as f64 + 30.0;
    let (x0, x1) = (250.0, 700.0);
    let sx = |f: f64| x0 + (x1 - x0) * f;
    let mut s = String::new();
    let _ = writeln!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"sans-serif\" font-size=\"12\">"
    );
    let _ = writeln!(s, "<rect width=\"{w}\" height=\"{h}\" fill=\"white\"/>");
    let _ = writeln!(
        s,
        "<text x=\"{:.2}\" y=\"18\" text-anchor=\"middle\">0 = first section or leading edge, 1 = last section or trailing edge</text>",
        sx(0.5)
    );
    for (r, row) in rows.iter().enumerate() {
        let y = top + row_h * (r as f64 + 0.5);
        let chord = !row.vortices.is_empty();
        let color = if chord { COLORS[1] } else { COLORS[0] };
        // Spanwise rows have no separate vortex mark (the bound vortex spans
        // the strip), so their control points sit just below the line.
        let _ = writeln!(
            s,
            "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\">{}</text>",
            x0 - 14.0,
            y + 4.0,
            row.label
        );
        let _ = writeln!(
            s,
            "<line x1=\"{x0:.2}\" y1=\"{y:.2}\" x2=\"{x1:.2}\" y2=\"{y:.2}\" stroke=\"#999\"/>"
        );
        for &f in &row.nodes {
            let _ = writeln!(
                s,
                "<line data-row=\"{r}\" data-kind=\"node\" data-x=\"{f:e}\" x1=\"{x:.3}\" y1=\"{:.2}\" x2=\"{x:.3}\" y2=\"{:.2}\" stroke=\"{color}\" stroke-width=\"2\"/>",
                y - 10.0,
                y + 10.0,
                x = sx(f)
            );
        }
        for &f in &row.vortices {
            let _ = writeln!(
                s,
                "<circle data-row=\"{r}\" data-kind=\"vortex\" data-x=\"{f:e}\" cx=\"{:.3}\" cy=\"{:.2}\" r=\"3.5\" fill=\"{color}\"/>",
                sx(f),
                y - 16.0
            );
        }
        for &f in &row.controls {
            let _ = writeln!(
                s,
                "<circle data-row=\"{r}\" data-kind=\"control\" data-x=\"{f:e}\" cx=\"{:.3}\" cy=\"{:.2}\" r=\"3.5\" fill=\"none\" stroke=\"{color}\" stroke-width=\"1.5\"/>",
                sx(f),
                y + 16.0
            );
        }
    }
    let ly = h - 12.0;
    let _ = writeln!(
        s,
        "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"3.5\" fill=\"{}\"/><text x=\"{:.2}\" y=\"{:.2}\">bound vortex</text><circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"3.5\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.5\"/><text x=\"{:.2}\" y=\"{:.2}\">control point</text>",
        x0,
        ly - 4.0,
        COLORS[1],
        x0 + 10.0,
        ly,
        x0 + 120.0,
        ly - 4.0,
        COLORS[1],
        x0 + 130.0,
        ly
    );
    s.push_str("</svg>\n");
    s
}

/// Where the spacing plot is committed.
pub fn spacing_svg_path() -> PathBuf {
    volar_testdata::workspace_root()
        .join("docs")
        .join("theory")
        .join("vortex-spacing.svg")
}

/// The sample and surface drawn on the strips page.
pub const STRIPS_SAMPLE: (&str, &str) = ("b737", "Wing");

/// The surface drawn on the strips page, parsed from its sample file.
pub fn strips_surface() -> volar_io::avl::Surface {
    let (case, name) = STRIPS_SAMPLE;
    let path = volar_testdata::sample_path(&format!("{case}.avl"));
    let bytes = fs::read(&path).expect("sample file is readable");
    let file = parse_avl(&String::from_utf8_lossy(&bytes)).expect("sample parses");
    file.surfaces
        .into_iter()
        .find(|s| s.name.trim() == name)
        .expect("sample has the surface")
}

/// Plan view (y across, x down: aft) of a surface's strips, built with
/// VOLAR's port of `MAKESURF` (`volar_geom::strips::surface_strips`): a line
/// per strip edge from leading to trailing edge, drawn bold where a section
/// sits, and a dot at each strip's control-point station, at mid-chord.
/// Strip edges carry their exact leading-edge y in `data-y`.
pub fn strips_svg(surface: &volar_io::avl::Surface) -> String {
    let strips = volar_geom::strips::surface_strips(surface).expect("sample surface builds");
    let sections: Vec<f64> = volar_geom::placement::surface_intervals(surface)
        .iter()
        .flat_map(|iv| [iv.left.le.y, iv.right.le.y])
        .collect();
    // Edges: each strip's first edge, then the last strip's second edge.
    let mut edges: Vec<(volar_geom::Vec3, f64)> =
        strips.iter().map(|s| (s.le1, s.chord1)).collect();
    if let Some(last) = strips.last() {
        edges.push((last.le2, last.chord2));
    }
    let (ymin, ymax) = edges
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), (le, _)| {
            (a.min(le.y), b.max(le.y))
        });
    let (xmin, xmax) = edges
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), (le, c)| {
            (a.min(le.x), b.max(le.x + c))
        });
    let (w, left, top) = (720.0, 40.0, 40.0);
    let scale = (w - 2.0 * left) / (ymax - ymin);
    let h = top + scale * (xmax - xmin) + 50.0;
    let px = |y: f64| left + scale * (y - ymin);
    let py = |x: f64| top + scale * (x - xmin);
    let mut s = String::new();
    let _ = writeln!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h:.0}\" viewBox=\"0 0 {w} {h:.0}\" font-family=\"sans-serif\" font-size=\"12\">"
    );
    let _ = writeln!(s, "<rect width=\"{w}\" height=\"{h:.0}\" fill=\"white\"/>");
    let (case, name) = STRIPS_SAMPLE;
    let _ = writeln!(
        s,
        "<text x=\"{left}\" y=\"20\">{case}.avl, surface {name}: {} strips, plan view (y across, x aft down)</text>",
        strips.len()
    );
    for (le, c) in &edges {
        let at_section = sections.contains(&le.y);
        let (color, width) = if at_section {
            (COLORS[1], 2.5)
        } else {
            (COLORS[0], 1.0)
        };
        let _ = writeln!(
            s,
            "<line data-kind=\"{}\" data-y=\"{:e}\" x1=\"{x:.3}\" y1=\"{:.3}\" x2=\"{x:.3}\" y2=\"{:.3}\" stroke=\"{color}\" stroke-width=\"{width}\"/>",
            if at_section { "section" } else { "edge" },
            le.y,
            py(le.x),
            py(le.x + c),
            x = px(le.y)
        );
    }
    // Leading and trailing edges.
    for te in [false, true] {
        let pts: Vec<String> = edges
            .iter()
            .map(|(le, c)| {
                let x = if te { le.x + c } else { le.x };
                format!("{:.3},{:.3}", px(le.y), py(x))
            })
            .collect();
        let _ = writeln!(
            s,
            "<polyline fill=\"none\" stroke=\"#444\" stroke-width=\"1.5\" points=\"{}\"/>",
            pts.join(" ")
        );
    }
    for st in &strips {
        let _ = writeln!(
            s,
            "<circle data-kind=\"control\" data-y=\"{:e}\" cx=\"{:.3}\" cy=\"{:.3}\" r=\"2\" fill=\"{}\"/>",
            st.le.y,
            px(st.le.y),
            py(st.le.x + 0.5 * st.chord),
            COLORS[0]
        );
    }
    let ly = h - 16.0;
    let _ = writeln!(
        s,
        "<line x1=\"{left}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"2.5\"/><text x=\"{:.1}\" y=\"{ly:.1}\">section (a strip edge falls on it)</text><line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\"/><text x=\"{:.1}\" y=\"{ly:.1}\">strip edge</text><circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"2\" fill=\"{}\"/><text x=\"{:.1}\" y=\"{ly:.1}\">strip control point</text>",
        ly - 10.0,
        left,
        ly + 4.0,
        COLORS[1],
        left + 8.0,
        left + 230.0,
        ly - 10.0,
        left + 230.0,
        ly + 4.0,
        COLORS[0],
        left + 238.0,
        left + 330.0,
        ly - 4.0,
        COLORS[0],
        left + 338.0
    );
    s.push_str("</svg>\n");
    s
}

/// Where the strips plot is committed.
pub fn strips_svg_path() -> PathBuf {
    volar_testdata::workspace_root()
        .join("docs")
        .join("theory")
        .join("strips.svg")
}

/// One height of the ground-effect plot: the T417 wing (flat rectangle,
/// AR 6, span 2, incidence 2°, 8 × 16 vortices per half) at `h/b` above
/// AVL's `IZsym = 1` plane, as ratios to the same wing in free air.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundRow {
    /// Height of the wing over its span.
    pub hb: f64,
    /// Lattice `CL` over free air.
    pub lift: f64,
    /// Lattice Trefftz-plane `CDi/CL²` over free air.
    pub drag: f64,
}

/// Heights drawn on the ground-effect plot.
pub const GROUND_HEIGHTS: [f64; 9] = [0.1, 0.15, 0.2, 0.3, 0.4, 0.5, 0.75, 1.0, 1.5];

/// The T417 wing's `(CL, CDi/CL²)` at `hb` above the ground (`None`: free air).
pub fn ground_wing(hb: Option<f64>) -> (f64, f64) {
    use volar_aero::{OperatingPoint, solve};
    use volar_geom::Vec3;
    use volar_geom::mesh::Mesh;
    let (iz, zsym) = hb.map_or((0, 0.0), |g| (1, -2.0 * g));
    let c = 2.0 / 6.0;
    let text = format!(
        "W\n0.0\n1 {iz} {zsym}\n{} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n8 1.0 16 -2.0\n\
         COMPONENT\n1\nSECTION\n0.0 0.0 0.0 {c} 2.0\nSECTION\n0.0 1.0 0.0 {c} 2.0\n",
        2.0 * c
    );
    let f = parse_avl(&text).expect("the generated wing parses");
    let mesh = Mesh::from_avl(&f, std::path::Path::new("."), false).expect("and meshes");
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).expect("and solves");
    let cl = s.totals.loads.cl;
    (cl, s.far_field.value.cd / (cl * cl))
}

/// The plotted rows, one fresh solve per height.
pub fn ground_rows() -> Vec<GroundRow> {
    let (cl0, k0) = ground_wing(None);
    GROUND_HEIGHTS
        .iter()
        .map(|&hb| {
            let (cl, k) = ground_wing(Some(hb));
            GroundRow {
                hb,
                lift: cl / cl0,
                drag: k / k0,
            }
        })
        .collect()
}

/// Wieselsberger's induced-drag factor `1 − σ`,
/// `σ = (1 − 1.32 h/b)/(1.05 + 7.4 h/b)` (McCormick, *Aerodynamics,
/// Aeronautics and Flight Mechanics*, 2nd ed., chapter 9).
pub fn wieselsberger_factor(hb: f64) -> f64 {
    1.0 - (1.0 - 1.32 * hb) / (1.05 + 7.4 * hb)
}

/// The plot's axes: h/b 0..1.6 across, ratio 0.2..1.4 up.
pub const GROUND_AXES: (f64, f64, f64, f64) = (0.0, 1.6, 0.2, 1.4);

/// SVG of the lattice's lift and induced-drag ratios against height, with
/// Wieselsberger's factor dashed.
pub fn ground_svg(rows: &[GroundRow]) -> String {
    let (w, h) = (640.0, 420.0);
    let (left, right, top, bottom) = (70.0, 20.0, 20.0, 60.0);
    let (x0, x1, y0, y1) = GROUND_AXES;
    let sx = |v: f64| left + (w - left - right) * (v - x0) / (x1 - x0);
    let sy = |v: f64| top + (h - top - bottom) * (y1 - v) / (y1 - y0);
    let mut s = String::new();
    let _ = writeln!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"sans-serif\" font-size=\"12\">"
    );
    let _ = writeln!(s, "<rect width=\"{w}\" height=\"{h}\" fill=\"white\"/>");
    for i in 0..=8 {
        let v = x0 + (x1 - x0) * f64::from(i) / 8.0;
        let x = sx(v);
        let _ = writeln!(
            s,
            "<line x1=\"{x:.2}\" y1=\"{:.2}\" x2=\"{x:.2}\" y2=\"{:.2}\" stroke=\"#ddd\"/><text x=\"{x:.2}\" y=\"{:.2}\" text-anchor=\"middle\">{v:.1}</text>",
            sy(y1),
            sy(y0),
            sy(y0) + 16.0
        );
    }
    for i in 0..=6 {
        let v = y0 + (y1 - y0) * f64::from(i) / 6.0;
        let y = sy(v);
        let _ = writeln!(
            s,
            "<line x1=\"{:.2}\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke=\"#ddd\"/><text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\">{v:.1}</text>",
            sx(x0),
            sx(x1),
            sx(x0) - 6.0,
            y + 4.0
        );
    }
    let _ = writeln!(
        s,
        "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\">h/b (wing height over span)</text>",
        sx((x0 + x1) / 2.0),
        h - 12.0
    );
    let _ = writeln!(
        s,
        "<text x=\"16\" y=\"{:.2}\" text-anchor=\"middle\" transform=\"rotate(-90 16 {:.2})\">ratio to free air</text>",
        sy(0.8),
        sy(0.8)
    );
    // Wieselsberger, dashed, from h/b 0.05 to 1.5.
    let pts: Vec<String> = (0..=145)
        .map(|i| {
            let hb = 0.05 + 0.01 * f64::from(i);
            format!("{:.3},{:.3}", sx(hb), sy(wieselsberger_factor(hb)))
        })
        .collect();
    let _ = writeln!(
        s,
        "<polyline data-series=\"wieselsberger\" fill=\"none\" stroke=\"#888\" stroke-width=\"1.5\" stroke-dasharray=\"6 4\" points=\"{}\"/>",
        pts.join(" ")
    );
    for (name, color, pick) in [
        (
            "drag",
            COLORS[0],
            (|r: &GroundRow| r.drag) as fn(&GroundRow) -> f64,
        ),
        ("lift", COLORS[1], |r: &GroundRow| r.lift),
    ] {
        let pts: Vec<String> = rows
            .iter()
            .map(|r| format!("{:.3},{:.3}", sx(r.hb), sy(pick(r))))
            .collect();
        let _ = writeln!(
            s,
            "<polyline data-series=\"{name}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"2\" points=\"{}\"/>",
            pts.join(" ")
        );
        for r in rows {
            let _ = writeln!(
                s,
                "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"3\" fill=\"{color}\"/>",
                sx(r.hb),
                sy(pick(r))
            );
        }
    }
    // Legend.
    for (k, (label, color, dash)) in [
        ("lattice CL / CL free air", COLORS[1], ""),
        ("lattice CDi/CL² / free air", COLORS[0], ""),
        ("Wieselsberger 1 − σ", "#888", " stroke-dasharray=\"6 4\""),
    ]
    .iter()
    .enumerate()
    {
        let y = top + 20.0 + 18.0 * k as f64;
        let x = left + 330.0;
        let _ = writeln!(
            s,
            "<line x1=\"{x:.2}\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke=\"{color}\" stroke-width=\"2\"{dash}/><text x=\"{:.2}\" y=\"{:.2}\">{label}</text>",
            x + 30.0,
            x + 36.0,
            y + 4.0
        );
    }
    s.push_str("</svg>\n");
    s
}

/// Where the ground-effect plot is committed.
pub fn ground_svg_path() -> PathBuf {
    volar_testdata::workspace_root()
        .join("docs")
        .join("theory")
        .join("ground-effect.svg")
}

/// One mesh of the induced-drag plot: the AR 8 elliptic wing
/// ([`crate::wings::EllipticWing`], one strip per section interval, 4
/// chordwise vortices) at α = 0.05 rad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InducedRow {
    /// Section intervals per half wing.
    pub intervals: usize,
    /// Trefftz-plane span efficiency `CL²/(π AR CDi)` (AVL's `e`).
    pub far: f64,
    /// The same from the near-field (vortex-force) drag and lift.
    pub near: f64,
}

/// Meshes drawn on the induced-drag plot.
pub const INDUCED_INTERVALS: [usize; 6] = [4, 8, 16, 32, 64, 128];

/// The elliptic wing's `(far, near)` span efficiencies with `intervals`
/// sections and `n_chord` chordwise vortices at `alpha`.
pub fn elliptic_efficiencies(intervals: usize, n_chord: u32, alpha: f64) -> (f64, f64) {
    use volar_aero::{OperatingPoint, solve};
    use volar_geom::Vec3;
    use volar_geom::mesh::Mesh;
    let w = crate::wings::EllipticWing {
        intervals,
        n_span: 1,
        n_chord,
        ..Default::default()
    };
    let f = parse_avl(&w.avl_text().expect("a valid wing")).expect("parses");
    let mesh = Mesh::from_avl(&f, std::path::Path::new("."), false).expect("meshes");
    let op = OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).expect("solves");
    let ar = f.header.bref * f.header.bref / f.header.sref;
    let (t, ff) = (&s.totals.loads, &s.far_field.value);
    let pi_ar = std::f64::consts::PI * ar;
    (
        ff.cl * ff.cl / (pi_ar * ff.cd),
        t.cl * t.cl / (pi_ar * t.cd),
    )
}

/// The plotted rows, one fresh solve per mesh.
pub fn induced_rows() -> Vec<InducedRow> {
    INDUCED_INTERVALS
        .iter()
        .map(|&intervals| {
            let (far, near) = elliptic_efficiencies(intervals, 4, 0.05);
            InducedRow {
                intervals,
                far,
                near,
            }
        })
        .collect()
}

/// The induced-drag plot's axes: log2(intervals) 2..7 across, e 0.98..1.18 up.
pub const INDUCED_AXES: (f64, f64, f64, f64) = (2.0, 7.0, 0.98, 1.18);

/// SVG of the far- and near-field span efficiencies against the mesh, with
/// Munk's bound `e = 1`.
pub fn induced_svg(rows: &[InducedRow]) -> String {
    let (w, h) = (640.0, 420.0);
    let (left, right, top, bottom) = (70.0, 20.0, 20.0, 60.0);
    let (x0, x1, y0, y1) = INDUCED_AXES;
    let sx = |v: f64| left + (w - left - right) * (v - x0) / (x1 - x0);
    let sy = |v: f64| top + (h - top - bottom) * (y1 - v) / (y1 - y0);
    let mut s = String::new();
    let _ = writeln!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"sans-serif\" font-size=\"12\">"
    );
    let _ = writeln!(s, "<rect width=\"{w}\" height=\"{h}\" fill=\"white\"/>");
    for i in 2..=7 {
        let x = sx(f64::from(i));
        let _ = writeln!(
            s,
            "<line x1=\"{x:.2}\" y1=\"{:.2}\" x2=\"{x:.2}\" y2=\"{:.2}\" stroke=\"#ddd\"/><text x=\"{x:.2}\" y=\"{:.2}\" text-anchor=\"middle\">{}</text>",
            sy(y1),
            sy(y0),
            sy(y0) + 16.0,
            1u32 << i
        );
    }
    for i in 0..=10 {
        let v = y0 + (y1 - y0) * f64::from(i) / 10.0;
        let y = sy(v);
        let _ = writeln!(
            s,
            "<line x1=\"{:.2}\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke=\"#ddd\"/><text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\">{v:.2}</text>",
            sx(x0),
            sx(x1),
            sx(x0) - 6.0,
            y + 4.0
        );
    }
    let _ = writeln!(
        s,
        "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\">section intervals per half wing (one strip each, 4 chordwise vortices)</text>",
        sx((x0 + x1) / 2.0),
        h - 12.0
    );
    let _ = writeln!(
        s,
        "<text x=\"16\" y=\"{:.2}\" text-anchor=\"middle\" transform=\"rotate(-90 16 {:.2})\">span efficiency e</text>",
        sy(1.08),
        sy(1.08)
    );
    let _ = writeln!(
        s,
        "<line data-series=\"munk\" x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#888\" stroke-width=\"1.5\" stroke-dasharray=\"6 4\"/>",
        sx(x0),
        sy(1.0),
        sx(x1),
        sy(1.0)
    );
    for (name, color, pick) in [
        (
            "far",
            COLORS[0],
            (|r: &InducedRow| r.far) as fn(&InducedRow) -> f64,
        ),
        ("near", COLORS[1], |r: &InducedRow| r.near),
    ] {
        let pts: Vec<(f64, f64)> = rows
            .iter()
            .map(|r| (sx((r.intervals as f64).log2()), sy(pick(r))))
            .collect();
        let text: Vec<String> = pts.iter().map(|(x, y)| format!("{x:.3},{y:.3}")).collect();
        let _ = writeln!(
            s,
            "<polyline data-series=\"{name}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"2\" points=\"{}\"/>",
            text.join(" ")
        );
        for (x, y) in pts {
            let _ = writeln!(
                s,
                "<circle cx=\"{x:.3}\" cy=\"{y:.3}\" r=\"3\" fill=\"{color}\"/>"
            );
        }
    }
    for (k, (label, color, dash)) in [
        ("Trefftz plane (AVL's e)", COLORS[0], ""),
        ("near field (vortex forces)", COLORS[1], ""),
        ("Munk's bound e = 1", "#888", " stroke-dasharray=\"6 4\""),
    ]
    .iter()
    .enumerate()
    {
        let y = top + 20.0 + 18.0 * k as f64;
        let x = left + 330.0;
        let _ = writeln!(
            s,
            "<line x1=\"{x:.2}\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke=\"{color}\" stroke-width=\"2\"{dash}/><text x=\"{:.2}\" y=\"{:.2}\">{label}</text>",
            x + 30.0,
            x + 36.0,
            y + 4.0
        );
    }
    s.push_str("</svg>\n");
    s
}

/// Where the induced-drag plot is committed.
pub fn induced_svg_path() -> PathBuf {
    volar_testdata::workspace_root()
        .join("docs")
        .join("theory")
        .join("induced-drag.svg")
}

/// The three wall setups of the tunnel-corrections plot, each the T460
/// plate (chord 1, from AVL's `IYsym = 1` plane to a side wall at y = 1,
/// N image pairs of the far wall to y = 1 + 2N, 4 chordwise vortices).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallCase {
    /// Side walls only: tends to thin-airfoil theory, `cl_α = 2π` (T460).
    SideWalls,
    /// A closed tunnel of `c/H = 0.3`: floor as AVL's `IZsym = 1` plane,
    /// ceiling as 3 explicit image rows (T464).
    ClosedTunnel,
    /// A free surface one chord above the plate, AVL's `IZsym = −1`
    /// plane (T465).
    FreeSurface,
}

/// Wall setups in plot order.
pub const WALL_CASES: [WallCase; 3] = [
    WallCase::SideWalls,
    WallCase::ClosedTunnel,
    WallCase::FreeSurface,
];

/// Image-pair counts drawn on the tunnel-corrections plot.
pub const WALL_PAIRS: [u32; 5] = [1, 2, 4, 8, 16];

/// Tunnel height over chord of [`WallCase::ClosedTunnel`].
pub const CLOSED_TUNNEL_H: f64 = 1.0 / 0.3;

/// The plate's lattice `cl_α/2π` in `case` with `n` image pairs:
/// incidence ±0.5° at α = 0.
pub fn wall_plate(case: WallCase, n: u32) -> f64 {
    use volar_aero::{OperatingPoint, solve};
    use volar_geom::Vec3;
    use volar_geom::mesh::Mesh;
    let h = CLOSED_TUNNEL_H;
    let (header, rows): (String, Vec<(f64, f64)>) = match case {
        WallCase::SideWalls => ("1 0 0.0".into(), vec![(0.0, 1.0)]),
        WallCase::ClosedTunnel => (
            format!("1 1 {}", -h / 2.0),
            (0..=3)
                .map(|k| (f64::from(k) * h, if k % 2 == 0 { 1.0 } else { -1.0 }))
                .collect(),
        ),
        WallCase::FreeSurface => ("1 -1 1.0".into(), vec![(0.0, 1.0)]),
    };
    let at = |theta: f64| {
        let mut s = format!("T\n0.0\n{header}\n1.0 1.0 2.0\n0.25 0.0 0.0\n");
        for (k, &(z, sign)) in rows.iter().enumerate() {
            let a = sign * theta;
            let sec = |y: f64, m: u32| format!("SECTION\n0.0 {y} {z} 1.0 {a} {m} 0.0\n");
            s += &format!(
                "SURFACE\nTest{k}\n4 1.0\nCOMPONENT\n1\n{}{}SURFACE\nImages{k}\n4 1.0\nCOMPONENT\n1\n{}{}",
                sec(0.0, 1),
                sec(1.0, 1),
                sec(1.0, 2 * n),
                sec(1.0 + 2.0 * f64::from(n), 2 * n)
            );
        }
        let f = parse_avl(&s).expect("the generated tunnel parses");
        let mesh = Mesh::from_avl(&f, std::path::Path::new("."), false).expect("and meshes");
        let op = OperatingPoint {
            alpha: 0.0,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        solve(&f, &mesh, &op, &[]).expect("and solves").surfaces[0].cl
    };
    (at(0.5) - at(-0.5)) / 1f64.to_radians() / (2.0 * std::f64::consts::PI)
}

/// The 2D reference `cl_α/2π` of `case` (the plate with the full image
/// row, [`crate::analytic`]).
pub fn wall_reference(case: WallCase) -> f64 {
    let two_pi = 2.0 * std::f64::consts::PI;
    match case {
        WallCase::SideWalls => 1.0,
        WallCase::ClosedTunnel => {
            crate::analytic::channel_flat_plate_2d(CLOSED_TUNNEL_H, 200, 1000).0 / two_pi
        }
        WallCase::FreeSurface => crate::analytic::free_surface_flat_plate_2d(1.0, 200).0 / two_pi,
    }
}

/// The plotted values, `[case][pair count]`, one fresh pair of solves each.
pub fn wall_rows() -> Vec<Vec<f64>> {
    WALL_CASES
        .iter()
        .map(|&c| WALL_PAIRS.iter().map(|&n| wall_plate(c, n)).collect())
        .collect()
}

/// The plot's axes: 1/N 0..1 across, `cl_α/2π` 0.6..1.1 up.
pub const WALL_AXES: (f64, f64, f64, f64) = (0.0, 1.0, 0.6, 1.1);

/// SVG of `cl_α/2π` against `1/N` for the three wall setups, with each
/// setup's 2D reference as a dashed line.
pub fn wall_svg(rows: &[Vec<f64>]) -> String {
    let (w, h) = (640.0, 420.0);
    let (left, right, top, bottom) = (70.0, 20.0, 20.0, 60.0);
    let (x0, x1, y0, y1) = WALL_AXES;
    let sx = |v: f64| left + (w - left - right) * (v - x0) / (x1 - x0);
    let sy = |v: f64| top + (h - top - bottom) * (y1 - v) / (y1 - y0);
    let mut s = String::new();
    let _ = writeln!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"sans-serif\" font-size=\"12\">"
    );
    let _ = writeln!(s, "<rect width=\"{w}\" height=\"{h}\" fill=\"white\"/>");
    for i in 0..=4 {
        let v = x0 + (x1 - x0) * f64::from(i) / 4.0;
        let x = sx(v);
        let _ = writeln!(
            s,
            "<line x1=\"{x:.2}\" y1=\"{:.2}\" x2=\"{x:.2}\" y2=\"{:.2}\" stroke=\"#ddd\"/><text x=\"{x:.2}\" y=\"{:.2}\" text-anchor=\"middle\">{v:.2}</text>",
            sy(y1),
            sy(y0),
            sy(y0) + 16.0
        );
    }
    for i in 0..=5 {
        let v = y0 + (y1 - y0) * f64::from(i) / 5.0;
        let y = sy(v);
        let _ = writeln!(
            s,
            "<line x1=\"{:.2}\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke=\"#ddd\"/><text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\">{v:.1}</text>",
            sx(x0),
            sx(x1),
            sx(x0) - 6.0,
            y + 4.0
        );
    }
    let _ = writeln!(
        s,
        "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\">1/N (N = image pairs of the far side wall)</text>",
        sx((x0 + x1) / 2.0),
        h - 12.0
    );
    let _ = writeln!(
        s,
        "<text x=\"16\" y=\"{:.2}\" text-anchor=\"middle\" transform=\"rotate(-90 16 {:.2})\">cl_α / 2π</text>",
        sy(0.85),
        sy(0.85)
    );
    let names = ["side-walls", "closed-tunnel", "free-surface"];
    let labels = [
        "side walls only",
        "closed tunnel, c/H 0.3",
        "free surface 1 c above",
    ];
    for (k, (case, row)) in WALL_CASES.iter().zip(rows).enumerate() {
        let color = COLORS[k];
        let r = wall_reference(*case);
        let _ = writeln!(
            s,
            "<polyline data-series=\"{}-reference\" fill=\"none\" stroke=\"{color}\" stroke-width=\"1.5\" stroke-dasharray=\"6 4\" points=\"{:.3},{:.3} {:.3},{:.3}\"/>",
            names[k],
            sx(x0),
            sy(r),
            sx(x1),
            sy(r)
        );
        let pts: Vec<String> = WALL_PAIRS
            .iter()
            .zip(row)
            .map(|(&n, &v)| format!("{:.3},{:.3}", sx(1.0 / f64::from(n)), sy(v)))
            .collect();
        let _ = writeln!(
            s,
            "<polyline data-series=\"{}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"2\" points=\"{}\"/>",
            names[k],
            pts.join(" ")
        );
        for (&n, &v) in WALL_PAIRS.iter().zip(row) {
            let _ = writeln!(
                s,
                "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"3\" fill=\"{color}\"/>",
                sx(1.0 / f64::from(n)),
                sy(v)
            );
        }
        let y = top + 270.0 + 18.0 * k as f64;
        let x = left + 300.0;
        let _ = writeln!(
            s,
            "<line x1=\"{x:.2}\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke=\"{color}\" stroke-width=\"2\"/><text x=\"{:.2}\" y=\"{:.2}\">{}</text>",
            x + 30.0,
            x + 36.0,
            y + 4.0,
            labels[k]
        );
    }
    let y = top + 270.0 + 18.0 * 3.0;
    let x = left + 300.0;
    let _ = writeln!(
        s,
        "<line x1=\"{x:.2}\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke=\"#888\" stroke-width=\"1.5\" stroke-dasharray=\"6 4\"/><text x=\"{:.2}\" y=\"{:.2}\">2D image reference</text>",
        x + 30.0,
        x + 36.0,
        y + 4.0
    );
    s.push_str("</svg>\n");
    s
}

/// Where the tunnel-corrections plot is committed.
pub fn wall_svg_path() -> PathBuf {
    volar_testdata::workspace_root()
        .join("docs")
        .join("theory")
        .join("tunnel-corrections.svg")
}

/// The two plates' lattice `cl_α` per radian: the T474 setup (chord 1,
/// upper plate's leading edge at the origin, lower plate's at
/// `(stagger, −gap)`, each from AVL's `IYsym = 1` plane to a side wall at
/// y = 1 with `n` image pairs to y = 1 + 2n, 4 chordwise vortices),
/// incidence ±0.5° at α = 0, free air.
pub fn two_plate_lattice(stagger: f64, gap: f64, n: u32) -> [f64; 2] {
    use volar_aero::{OperatingPoint, solve};
    use volar_geom::Vec3;
    use volar_geom::mesh::Mesh;
    let at = |theta: f64| {
        let mut s = "T\n0.0\n1 0 0.0\n1.0 1.0 2.0\n0.25 0.0 0.0\n".to_string();
        for (k, (x, z)) in [(0.0, 0.0), (stagger, -gap)].into_iter().enumerate() {
            let sec = |y: f64, m: u32| format!("SECTION\n{x} {y} {z} 1.0 {theta} {m} 0.0\n");
            s += &format!(
                "SURFACE\nTest{k}\n4 1.0\nCOMPONENT\n1\n{}{}SURFACE\nImages{k}\n4 1.0\nCOMPONENT\n1\n{}{}",
                sec(0.0, 1),
                sec(1.0, 1),
                sec(1.0, 2 * n),
                sec(1.0 + 2.0 * f64::from(n), 2 * n)
            );
        }
        let f = parse_avl(&s).expect("the generated plates parse");
        let mesh = Mesh::from_avl(&f, std::path::Path::new("."), false).expect("and mesh");
        let op = OperatingPoint {
            alpha: 0.0,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let sol = solve(&f, &mesh, &op, &[]).expect("and solve");
        [sol.surfaces[0].cl, sol.surfaces[2].cl]
    };
    let (p, m) = (at(0.5), at(-0.5));
    let step = 1f64.to_radians();
    [(p[0] - m[0]) / step, (p[1] - m[1]) / step]
}

/// Gaps (over chord) drawn on the plate-interference plot.
pub const INTERFERENCE_GAPS: [f64; 2] = [0.5, 1.0];

/// Staggers with lattice points on the plate-interference plot.
pub const INTERFERENCE_STAGGERS: [f64; 5] = [-0.5, -0.25, 0.0, 0.25, 0.5];

/// The upper plate's share `cl_α,1/(cl_α,1 + cl_α,2)` of the lumped-vortex
/// reference ([`crate::analytic::plates_flat_2d`], 50 panels per plate).
pub fn interference_share(stagger: f64, gap: f64) -> f64 {
    let r = crate::analytic::plates_flat_2d(&[(0.0, 0.0), (stagger, -gap)], None, 50);
    r[0].0 / (r[0].0 + r[1].0)
}

/// The lattice shares at N 32, `[gap][stagger]`, one fresh pair of solves
/// each.
pub fn interference_rows() -> Vec<Vec<f64>> {
    INTERFERENCE_GAPS
        .iter()
        .map(|&g| {
            INTERFERENCE_STAGGERS
                .iter()
                .map(|&st| {
                    let l = two_plate_lattice(st, g, 32);
                    l[0] / (l[0] + l[1])
                })
                .collect()
        })
        .collect()
}

/// The plot's axes: stagger −1..1 across, share 0.3..0.7 up.
pub const INTERFERENCE_AXES: (f64, f64, f64, f64) = (-1.0, 1.0, 0.3, 0.7);

/// SVG of the upper plate's share against stagger: the reference curve
/// for each gap and the lattice points.
pub fn interference_svg(rows: &[Vec<f64>]) -> String {
    let (w, h) = (640.0, 420.0);
    let (left, right, top, bottom) = (70.0, 20.0, 20.0, 60.0);
    let (x0, x1, y0, y1) = INTERFERENCE_AXES;
    let sx = |v: f64| left + (w - left - right) * (v - x0) / (x1 - x0);
    let sy = |v: f64| top + (h - top - bottom) * (y1 - v) / (y1 - y0);
    let mut s = String::new();
    let _ = writeln!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"sans-serif\" font-size=\"12\">"
    );
    let _ = writeln!(s, "<rect width=\"{w}\" height=\"{h}\" fill=\"white\"/>");
    for i in 0..=8 {
        let v = x0 + (x1 - x0) * f64::from(i) / 8.0;
        let x = sx(v);
        let _ = writeln!(
            s,
            "<line x1=\"{x:.2}\" y1=\"{:.2}\" x2=\"{x:.2}\" y2=\"{:.2}\" stroke=\"#ddd\"/><text x=\"{x:.2}\" y=\"{:.2}\" text-anchor=\"middle\">{v:.2}</text>",
            sy(y1),
            sy(y0),
            sy(y0) + 16.0
        );
    }
    for i in 0..=8 {
        let v = y0 + (y1 - y0) * f64::from(i) / 8.0;
        let y = sy(v);
        let _ = writeln!(
            s,
            "<line x1=\"{:.2}\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke=\"#ddd\"/><text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\">{v:.2}</text>",
            sx(x0),
            sx(x1),
            sx(x0) - 6.0,
            y + 4.0
        );
    }
    let _ = writeln!(
        s,
        "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\">stagger / chord (upper plate ahead positive)</text>",
        sx(0.0),
        h - 12.0
    );
    let _ = writeln!(
        s,
        "<text x=\"16\" y=\"{:.2}\" text-anchor=\"middle\" transform=\"rotate(-90 16 {:.2})\">upper plate's share of cl_α</text>",
        sy(0.5),
        sy(0.5)
    );
    for (k, (&g, row)) in INTERFERENCE_GAPS.iter().zip(rows).enumerate() {
        let color = COLORS[k];
        let pts: Vec<String> = (0..=40)
            .map(|i| {
                let st = x0 + (x1 - x0) * f64::from(i) / 40.0;
                format!("{:.3},{:.3}", sx(st), sy(interference_share(st, g)))
            })
            .collect();
        let _ = writeln!(
            s,
            "<polyline data-series=\"reference-gap-{g}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"2\" points=\"{}\"/>",
            pts.join(" ")
        );
        let pts: Vec<String> = INTERFERENCE_STAGGERS
            .iter()
            .zip(row)
            .map(|(&st, &v)| format!("{:.3},{:.3}", sx(st), sy(v)))
            .collect();
        let _ = writeln!(
            s,
            "<polyline data-series=\"lattice-gap-{g}\" fill=\"none\" stroke=\"none\" points=\"{}\"/>",
            pts.join(" ")
        );
        for (&st, &v) in INTERFERENCE_STAGGERS.iter().zip(row) {
            let _ = writeln!(
                s,
                "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"4\" fill=\"white\" stroke=\"{color}\" stroke-width=\"2\"/>",
                sx(st),
                sy(v)
            );
        }
        let y = top + 20.0 + 18.0 * k as f64;
        let x = left + 30.0;
        let _ = writeln!(
            s,
            "<line x1=\"{x:.2}\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke=\"{color}\" stroke-width=\"2\"/><text x=\"{:.2}\" y=\"{:.2}\">gap {g} c: lumped vortices; circles VOLAR, N 32</text>",
            x + 30.0,
            x + 36.0,
            y + 4.0
        );
    }
    s.push_str("</svg>\n");
    s
}

/// Where the plate-interference plot is committed.
pub fn interference_svg_path() -> PathBuf {
    volar_testdata::workspace_root()
        .join("docs")
        .join("theory")
        .join("plate-interference.svg")
}
