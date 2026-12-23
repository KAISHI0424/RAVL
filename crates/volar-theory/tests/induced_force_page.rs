//! T2003: the induced-force theory page. Every value in the table under
//! "Checks" in `docs/theory/induced-force.md` is recomputed here from
//! fresh solves and must equal the page to the digits it prints.

use std::fs;
use std::path::Path;

use volar_aero::{
    Flow, OperatingPoint, core_size, gamsum, image_planes, normalwash_aic, solve, unit_solutions,
    velocity_matrices, velsum, vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_testdata::workspace_root;

const ALPHA: f64 = 0.1;

/// `(CL, CD, CL_ff)` of `text` at α 0.1 (or `alpha`) and `beta`.
fn loads(text: &str, alpha: f64, beta: f64) -> (f64, f64, f64) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha,
        beta,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    (s.totals.loads.cl, s.totals.loads.cd, s.far_field.value.cl)
}

/// A `YDUPLICATE` wing of span 2 with sections at `(x, y, z)`, chord `c`,
/// `nc` chordwise vortices and `ns` strips per side (`ss` spacing).
fn wing(sections: &[(f64, f64, f64)], c: f64, nc: u32, ns: u32, ss: f64) -> String {
    let mut t = format!(
        "W\n0.0\n0 0 0.0\n{} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n\
         {nc} 1.0 {ns} {ss}\nYDUPLICATE\n0.0\n",
        2.0 * c
    );
    for (x, y, z) in sections {
        t += &format!("SECTION\n{x} {y} {z} {c} 0.0\n");
    }
    t
}

fn tan(deg: f64) -> f64 {
    deg.to_radians().tan()
}

/// `(CL + CD tan α − cos β CL_ff)` at α 0.1.
fn extra(text: &str, beta: f64) -> f64 {
    let (cl, cd, clff) = loads(text, ALPHA, beta);
    cl + cd * ALPHA.tan() - beta.cos() * clff
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

/// Body-z force of the induced u on the bound legs (T496's split).
fn fz_u(text: &str, beta: f64) -> f64 {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let r = f.header.xyz_ref;
    let flow = Flow {
        vinf: vinfab(ALPHA, beta).v,
        wrot: Vec3::ZERO,
    };
    let planes = image_planes(&f.header);
    let core = core_size(&f.header);
    let aic = normalwash_aic(&mesh, 1.0, &planes, &core);
    let g0 = unit_solutions(&mesh, &aic, r, None).unwrap();
    let circ = gamsum(&g0, &[], &[], &[], &[], &flow);
    let vel = velsum(
        &velocity_matrices(&mesh, 1.0, &planes, &core),
        &circ,
        None,
        &flow,
    );
    let k = 2.0 / f.header.sref_used();
    mesh.vortices
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let l = Vec3::new(
                v.right.x - v.left.x,
                v.right.y - v.left.y,
                v.right.z - v.left.z,
            );
            let u = Vec3::new(vel.horseshoes.bound[i].x, 0.0, 0.0);
            k * circ.gam[i] * cross(u, l).z
        })
        .sum()
}

/// The page's value for `key`, recomputed.
fn compute(key: &str) -> f64 {
    let third = 1.0 / 3.0;
    let flat = |z: f64| wing(&[(0.0, 0.0, 0.0), (0.0, 1.0, z)], third, 4, 32, 0.0);
    match key {
        "a_flat" => {
            // T491's wing: y symmetry plane, Sref 0.6667.
            let t = "W\n0.0\n1 0 0.0\n0.6667 0.3333 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n\
                     4 1.0 24 1.0\nSECTION\n0.0 0.0 0.0 0.3333333333333333 0.0\n\
                     SECTION\n0.0 1.0 0.0 0.3333333333333333 0.0\n";
            let (_, _, clff) = loads(t, 0.05, 0.0);
            clff / 0.05f64.sin()
        }
        "trefftz_excess_beta_0.2" => {
            // T494's wing: `YDUPLICATE`, Sref 0.6667.
            let t = "W\n0.0\n0 0 0.0\n0.6667 0.3333 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n\
                     4 1.0 24 1.0\nYDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 0.3333333333333333 0.0\n\
                     SECTION\n0.0 1.0 0.0 0.3333333333333333 0.0\n";
            let (cl, cd, clff) = loads(t, ALPHA, 0.2);
            100.0 * (clff / (cl + cd * ALPHA.tan()) - 1.0)
        }
        "extra_lift_dihedral_10" => extra(&flat(tan(10.0)), 0.0),
        "k_nc4_dihedral_10" => {
            let t = flat(tan(10.0));
            let (_, _, clff) = loads(&t, ALPHA, 0.0);
            extra(&t, 0.0) * ALPHA.cos() / (clff * clff) / 10f64.to_radians()
        }
        "gull_fz" => {
            let z = 0.3 * tan(10.0);
            let t = wing(
                &[
                    (0.0, 0.0, 0.0),
                    (0.0, 0.3, z),
                    (0.0, 1.0, z - 0.7 * tan(5.0)),
                ],
                third,
                4,
                32,
                0.0,
            );
            extra(&t, 0.0) * ALPHA.cos()
        }
        "tee_net" => {
            let t = "T\n0.0\n0 0 0.0\n0.3 0.3 1.0\n0.0 0.0 0.0\n\
                     SURFACE\nPlate\n4 1.0 16 0.0\nYDUPLICATE\n0.0\n\
                     SECTION\n0.0 0.0 0.5 0.3 0.0\nSECTION\n0.0 0.5 0.5 0.3 0.0\n\
                     SURFACE\nFin\n4 1.0 16 0.0\n\
                     SECTION\n0.0 0.0 0.0 0.3 0.0\nSECTION\n0.0 0.0 0.5 0.3 0.0\n";
            fz_u(t, 0.1)
        }
        _ => panic!("unknown key {key}"),
    }
}

/// `(key, printed value)` from the page's table.
fn table() -> Vec<(String, String)> {
    let page = fs::read_to_string(workspace_root().join("docs/theory/induced-force.md"))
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
    assert_eq!(rows.len(), 6, "{rows:?}");
    for (key, printed) in rows {
        let text = printed.trim_end_matches('%');
        let value: f64 = text.parse().unwrap();
        // Half a unit in the last printed digit.
        let mantissa = text.split(['e', 'E']).next().unwrap();
        let decimals = mantissa.split('.').nth(1).map_or(0, str::len) as i32;
        let exponent: i32 = text
            .split(['e', 'E'])
            .nth(1)
            .map_or(0, |e| e.parse().unwrap());
        let half = 0.5 * 10f64.powi(exponent - decimals);
        let got = compute(&key);
        println!("{key}: page {printed}, fresh {got:.6e}");
        assert!(
            (got - value).abs() <= half * (1.0 + 1e-9),
            "{key}: page {printed}, fresh {got}"
        );
    }
}
