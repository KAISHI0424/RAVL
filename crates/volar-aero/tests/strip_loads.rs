//! T2664: loads summed strip by strip. On a sample with a `CDCL`
//! polar, plane and bd: one entry per strip, surface by surface, whose
//! force and moment about any point are its loads' (1e-12 of the largest);
//! a strip without loads gets exact zeros, a couple adds its moment alone,
//! body loads are left out; the CSV holds the numbers bit for bit.

mod common;

use common::load_case;
use volar_aero::loads::{
    BodyLoad, CoupleLoad, ElementLoad, Load, STRIP_CSV_HEADER, StripLoad, element_loads, resultant,
    strip_loads, viscous_loads, write_strip_csv,
};
use volar_aero::{OperatingPoint, Prepared};
use volar_geom::Vec3;

const ZERO: Vec3 = Vec3::new(0.0, 0.0, 0.0);

fn arr(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

fn close(a: Vec3, b: Vec3, tol: f64, what: &str) {
    for (a, b) in arr(a).iter().zip(arr(b)) {
        assert!((a - b).abs() <= tol, "{what}: {a:e} against {b:e}");
    }
}

/// `s` about `about`.
fn moved(s: &StripLoad, about: [f64; 3]) -> Vec3 {
    let (p, f) = (s.point, s.force);
    let r = Vec3::new(p.x - about[0], p.y - about[1], p.z - about[2]);
    Vec3::new(
        s.moment.x + r.y * f.z - r.z * f.y,
        s.moment.y + r.z * f.x - r.x * f.z,
        s.moment.z + r.x * f.y - r.y * f.x,
    )
}

#[test]
fn each_strip_has_its_loads_force_and_moment() {
    for name in ["testcdcl-section", "plane", "bd"] {
        let (case, mesh) = load_case(name);
        let h = &case.avl.header;
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        let p = OperatingPoint {
            alpha: 4f64.to_radians(),
            beta: 3f64.to_radians(),
            wrot: Vec3::new(0.02, -0.01, 0.015),
            delcon: vec![1.0; mesh.n_controls],
            mach: h.mach,
            xyz_ref: h.xyz_ref,
            cdref: h.cdp_used(),
        };
        let deldes = vec![0.0; mesh.n_designs];
        let forces = prep.vortex_forces(&mesh, &p, &deldes).unwrap();
        let mut each: Vec<ElementLoad> = element_loads(&mesh, &forces);
        let mut loads: Vec<Load> = each.iter().copied().map(Load::Surface).collect();
        let visc = viscous_loads(&mesh, &forces, &p).unwrap();
        assert_eq!(visc.is_empty(), name != "testcdcl-section");
        loads.extend(visc.iter().copied().map(Load::Viscous));
        each.extend(visc.iter().map(|v| ElementLoad::from(*v)));
        let got = strip_loads(&mesh, &loads, 0.25);
        assert_eq!(got.len(), mesh.strips.len(), "{name}");
        let peak = got
            .iter()
            .flat_map(|s| arr(s.force))
            .fold(0.0_f64, |m, x| m.max(x.abs()));
        assert!(peak > 0.0);
        let far = [-3.0, 2.0, 1.0];
        let mut k = 0;
        for surface in 0..mesh.surfaces.len() {
            for strip in mesh.surface_strips(surface) {
                let s = &got[k];
                k += 1;
                assert_eq!((s.surface, s.strip), (surface, strip), "{name}");
                let g = &mesh.strips[strip];
                assert_eq!(arr(s.point), [g.le.x + 0.25 * g.chord, g.le.y, g.le.z]);
                let own: Vec<_> = each.iter().filter(|l| l.strip == strip).copied().collect();
                assert!(!own.is_empty());
                for about in [arr(s.point), h.xyz_ref, far] {
                    let (f, m) = resultant(&own, about);
                    let what = format!("{name} strip {strip}");
                    close(s.force, f, 1e-12 * peak, &what);
                    let arm = about
                        .iter()
                        .zip(arr(s.point))
                        .fold(g.chord, |a, (x, y)| a.max((x - y).abs()));
                    close(moved(s, about), m, 1e-12 * peak * arm, &what);
                }
            }
        }
        // T2666: about another fraction of the chord, the same force and
        // the moment the move makes.
        for at in [-0.5, 0.0, 0.4, 1.0] {
            let there = strip_loads(&mesh, &loads, at);
            assert_eq!(there.len(), got.len());
            let mut most = 0.0_f64;
            for (a, b) in there.iter().zip(&got) {
                let g = &mesh.strips[a.strip];
                assert_eq!((a.surface, a.strip), (b.surface, b.strip));
                assert_eq!(arr(a.point), [g.le.x + at * g.chord, g.le.y, g.le.z]);
                assert_eq!(arr(a.force), arr(b.force));
                // The point moves by d along x: M' = M - d x F.
                let d = a.point.x - b.point.x;
                let want = Vec3::new(
                    b.moment.x,
                    b.moment.y + d * b.force.z,
                    b.moment.z - d * b.force.y,
                );
                close(a.moment, want, 1e-12 * peak * g.chord, name);
                most = most.max((a.moment.y - b.moment.y).abs() / (peak * g.chord));
            }
            assert!(most > 0.1, "{name} {at}: {most}");
        }
    }
}

#[test]
fn couples_bodies_and_empty_strips() {
    let (_, mesh) = load_case("plane");
    let none = strip_loads(&mesh, &[], 0.25);
    assert_eq!(none.len(), mesh.strips.len());
    assert!(none.iter().all(|s| (s.force, s.moment) == (ZERO, ZERO)));
    let couple = Load::Couple(CoupleLoad {
        surface: 0,
        strip: 2,
        point: Vec3::new(9.0, 9.0, 9.0),
        moment: Vec3::new(1.0, -2.0, 0.5),
    });
    // A force of 4 up, half a unit behind strip 2's node.
    let node = none[2].point;
    let lift = Load::Surface(ElementLoad {
        surface: 0,
        strip: 2,
        vortex: 0,
        point: Vec3::new(node.x + 0.5, node.y, node.z),
        force: Vec3::new(0.0, 0.0, 4.0),
    });
    let body = Load::Body(BodyLoad {
        body: 0,
        segment: 2,
        point: Vec3::new(1.0, 0.0, -0.25),
        force: Vec3::new(0.0, 0.1, 7.0),
    });
    let loads = [body, couple, lift, couple];
    let got = strip_loads(&mesh, &loads, 0.25);
    for s in &got {
        if s.strip != 2 {
            assert_eq!((s.force, s.moment), (ZERO, ZERO));
        }
    }
    assert_eq!(arr(got[2].force), [0.0, 0.0, 4.0]);
    let m = 4.0 * ((node.x + 0.5) - node.x);
    assert_eq!(arr(got[2].moment), [2.0, -4.0 - m, 1.0]);

    let csv = write_strip_csv(&got[2..3], &loads);
    let n = node;
    assert_eq!(
        csv,
        format!(
            "{STRIP_CSV_HEADER}\n\
             strip,0,2,{:?},{:?},{:?},0.0,0.0,4.0,2.0,{:?},1.0\n\
             body,0,2,1.0,0.0,-0.25,0.0,0.1,7.0,0.0,0.0,0.0\n",
            n.x,
            n.y,
            n.z,
            -4.0 - m
        )
    );
    // Every number reads back to its bits.
    let csv = write_strip_csv(&got, &[]);
    assert_eq!(csv.lines().count(), got.len() + 1);
    for (l, s) in csv.lines().skip(1).zip(&got) {
        let v: Vec<u64> = l
            .split(',')
            .skip(3)
            .map(|x| x.parse::<f64>().unwrap().to_bits())
            .collect();
        let want = [arr(s.point), arr(s.force), arr(s.moment)].concat();
        assert_eq!(v, want.iter().map(|x| x.to_bits()).collect::<Vec<_>>());
    }
}
