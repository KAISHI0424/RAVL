//! T2011, T2014, T2017, T2019, T2021, T2023, T2025, T2027, T2029: the body-field theory page. Every value in the table under
//! "Checks" in `docs/theory/body-field.md` is recomputed here from fresh
//! solves and must equal the page to the digits it prints.

use std::f64::consts::PI;
use std::fs;

use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_testdata::workspace_root;
use volar_theory::body_field::{
    BodyDerivs, BodyGround, BodyRates, BoundLegSplit, ImageHeight, ImageLift, LiftChange,
    SurfaceGap, body_derivatives, body_ground, body_image_wing, body_mach_derivatives, body_rates,
    bound_leg_split, gaps, image_body_lift, lift_change,
};

fn surface<'a>(g: &'a [SurfaceGap], name: &str) -> &'a SurfaceGap {
    g.iter().find(|s| s.name == name).unwrap()
}

/// π ∫ R² dx (trapezoid over the nodes) over AVL's body volume, minus 1.
fn volume_gap(case: &str) -> f64 {
    let path = volar_testdata::sample_path(&format!("{case}.avl"));
    let text = String::from_utf8_lossy(&fs::read(&path).unwrap()).into_owned();
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, path.parent().unwrap(), false).unwrap();
    let b = &mesh.bodies[0];
    let nodes = &mesh.body_nodes[b.first_node..b.first_node + b.n_nodes];
    let s: f64 = nodes
        .windows(2)
        .map(|w| 0.5 * (w[0].radius.powi(2) + w[1].radius.powi(2)) * (w[1].point.x - w[0].point.x))
        .sum();
    PI * s / b.volume - 1.0
}

/// Fresh results the table draws on.
struct Fresh {
    bd: Vec<SurfaceGap>,
    supra: Vec<SurfaceGap>,
    lift_bd: LiftChange,
    lift_supra: LiftChange,
    split_bd: BoundLegSplit,
    split_supra: BoundLegSplit,
    derivs: [BodyDerivs; 3],
    rates: [BodyRates; 3],
    /// `(Cm_α, CL_α, Cn_β)` at Mach 0, 0.3, 0.5, 0.7 for bd and supra.
    mach_bd: Vec<[f64; 3]>,
    mach_supra: Vec<[f64; 3]>,
    ground: BodyGround,
    image: Vec<ImageHeight>,
    image_lift: Vec<ImageLift>,
}

/// The page's value for `key` (percent, drag counts for `*_counts`, plain
/// ratios for `*_over_*`, coefficients for `sub_ground_*`).
fn compute(key: &str, f: &Fresh) -> f64 {
    let (bd, supra) = (&f.bd, &f.supra);
    let ll = |l: &LiftChange| l.lifting_line / l.d_wing - 1.0;
    let strip = |l: &LiftChange| l.strip / l.d_wing - 1.0;
    match key {
        "bd_lifting_line_gap" => return 100.0 * ll(&f.lift_bd),
        "supra_lifting_line_gap" => return 100.0 * ll(&f.lift_supra),
        "bd_strip_gap" => return 100.0 * strip(&f.lift_bd),
        "supra_strip_gap" => return 100.0 * strip(&f.lift_supra),
        "bd_body_lift_change" => return 100.0 * f.split_bd.d_all / f.split_bd.cl,
        "bd_wv_cd_counts" => return 1e4 * f.split_bd.wv_cd,
        "bd_cm_alpha_gap" => return 100.0 * (f.derivs[0].cm / f.derivs[0].cm_sbt - 1.0),
        "supra_cm_alpha_gap" => return 100.0 * (f.derivs[1].cm / f.derivs[1].cm_sbt - 1.0),
        "sub_cm_alpha_gap" => return 100.0 * (f.derivs[2].cm / f.derivs[2].cm_sbt - 1.0),
        "bd_munk_alone_gap" => return 100.0 * (f.derivs[0].munk / f.derivs[0].cm - 1.0),
        "supra_munk_alone_gap" => return 100.0 * (f.derivs[1].munk / f.derivs[1].cm - 1.0),
        "bd_cm_alpha_growth_m05" => return 100.0 * (f.mach_bd[2][0] / f.mach_bd[0][0] - 1.0),
        "bd_cm_alpha_growth_m07" => return 100.0 * (f.mach_bd[3][0] / f.mach_bd[0][0] - 1.0),
        "supra_cn_beta_growth_m07" => {
            return 100.0 * (f.mach_supra[3][2] / f.mach_supra[0][2] - 1.0);
        }
        "sub_ground_cfz_1d" => return f.ground.theory[0],
        "sub_ground_cfz_2d" => return f.ground.theory[2],
        "sub_ground_cfz_5d" => return f.ground.theory[4],
        "sub_ground_avl_change" => {
            return f
                .ground
                .ground
                .iter()
                .flat_map(|g| g.iter().zip(&f.ground.free).map(|(a, b)| (a - b).abs()))
                .fold(0.0, f64::max);
        }
        "bd_image_cross_far" => {
            return 100.0 * f.image.iter().map(|h| h.far.0).fold(0.0, f64::max);
        }
        "bd_image_disp_far" => {
            return 100.0 * f.image.iter().map(|h| h.far.1).fold(0.0, f64::max);
        }
        "bd_image_cross_near" => {
            return 100.0 * f.image.iter().map(|h| h.near.0).fold(0.0, f64::max);
        }
        "bd_image_root_over_own_05d" => return f.image[0].root_ratio,
        "bd_image_root_over_own_1d" => return f.image[1].root_ratio,
        "bd_image_root_over_own_2d" => return f.image[2].root_ratio,
        "bd_image_root_over_own_3d" => return f.image[3].root_ratio,
        "bd_image_lift_05d" => return f.image_lift[0].d_image,
        "bd_image_lift_3d" => return f.image_lift[3].d_image,
        "bd_image_ll_over_avl_05d" => {
            return f.image_lift[0].lifting_line / f.image_lift[0].d_image;
        }
        "bd_image_ll_over_avl_3d" => return f.image_lift[3].lifting_line / f.image_lift[3].d_image,
        "bd_image_ll_over_scaled_05d" => {
            let h = &f.image_lift[0];
            return h.lifting_line / (h.d_ground / h.k - h.d_free);
        }
        "bd_wing_ground_factor_05d" => return f.image_lift[0].k,
        "bd_wing_ground_factor_ll_05d" => return f.image_lift[0].k_ll,
        "bd_wing_ground_gain_ratio_05d" => {
            let h = &f.image_lift[0];
            return (h.k - 1.0) / (h.k_ll - 1.0);
        }
        "bd_wing_ground_gain_ratio_3d" => {
            let h = &f.image_lift[3];
            return (h.k - 1.0) / (h.k_ll - 1.0);
        }
        "bd_image_ll_ground_over_avl_05d" => {
            return f.image_lift[0].image_ll_ground / f.image_lift[0].d_image;
        }
        "bd_cmq_over_slender" => return f.rates[0].cmq / f.rates[0].cmq_slender,
        "supra_cmq_over_slender" => return f.rates[1].cmq / f.rates[1].cmq_slender,
        "sub_cmq_over_slender" => return f.rates[2].cmq / f.rates[2].cmq_slender,
        "bd_clq_over_slender" => return f.rates[0].clq / f.rates[0].clq_slender,
        "bd_cl_alpha_gap" => return 100.0 * (f.derivs[0].cl / f.derivs[0].cl_sbt - 1.0),
        "supra_wv_cd_counts" => return 1e4 * f.split_supra.wv_cd,
        _ => {}
    }
    100.0
        * match key {
            "bd_wing_near" => surface(bd, "WING").near,
            "bd_wing_far" => surface(bd, "WING").far,
            "supra_inner_near" => surface(supra, "Inner Wing").near,
            "supra_inner_far" => surface(supra, "Inner Wing").far,
            "supra_outer_far" => surface(supra, "Outer Wing").far,
            "supra_stab_near" => surface(supra, "Stab").near,
            "bd_volume_gap" => volume_gap("bd"),
            _ => panic!("unknown key {key}"),
        }
}

/// `(key, printed value)` from the page's table.
fn table() -> Vec<(String, String)> {
    let page = fs::read_to_string(workspace_root().join("docs/theory/body-field.md"))
        .unwrap()
        .replace("\r\n", "\n");
    page.lines()
        .filter_map(|l| {
            let cells: Vec<&str> = l.split('|').map(str::trim).collect();
            let key = cells.get(1)?.strip_prefix('`')?.strip_suffix('`')?;
            Some((key.to_string(), cells.get(2)?.to_string()))
        })
        .collect()
}

#[test]
fn table_matches_fresh_solves() {
    let rows = table();
    assert_eq!(rows.len(), 48, "{rows:?}");
    let fresh = Fresh {
        bd: gaps("bd").0,
        supra: gaps("supra").0,
        lift_bd: lift_change("bd"),
        lift_supra: lift_change("supra"),
        split_bd: bound_leg_split("bd"),
        split_supra: bound_leg_split("supra"),
        derivs: ["bd", "supra", "sub"].map(body_derivatives),
        rates: ["bd", "supra", "sub"].map(body_rates),
        mach_bd: body_mach_derivatives("bd"),
        mach_supra: body_mach_derivatives("supra"),
        ground: body_ground("sub"),
        image: body_image_wing("bd"),
        image_lift: image_body_lift("bd"),
    };
    for (key, printed) in rows {
        let text = printed.trim_end_matches('%');
        let value: f64 = text.parse().unwrap();
        // Half a unit in the last printed digit.
        let decimals = text.split('.').nth(1).map_or(0, str::len) as i32;
        let half = 0.5 * 10f64.powi(-decimals);
        let got = compute(&key, &fresh);
        println!("{key}: page {printed}, fresh {got:.6}");
        assert!(
            (got - value).abs() <= half * (1.0 + 1e-9),
            "{key}: page {printed}, fresh {got}"
        );
    }
}
