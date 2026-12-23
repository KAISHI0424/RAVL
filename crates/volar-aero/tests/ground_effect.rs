//! T1287: a ground-effect check of the image method. The Hershey wing of
//! hers-zsym05.avl above a `Z` image plane at three heights (`Zsym`
//! -0.25, -0.5 and -1.0, the wing's span is 2) and in free air, each
//! recorded from AVL 3.52 by tools/run_avl_ground.sh
//! (`tests/data/ground-effect/<variant>/`: the `.avl` file, the keys, and
//! FT, FS and VM as text and MRF). VOLAR's solve at the state AVL printed
//! gives AVL's CLtot and CDind to 1e-10 and every strip's cl to 1e-10 of
//! the largest; the heights' ratios to free air are pinned in
//! docs/ground-effect.md, which this test reads.

use volar_aero::exec::{AxisOptions, OperatingPoint};
use volar_aero::outsurf::strip_force_blocks;
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_testdata::{parse_mrf, workspace_root};

const VARIANTS: [&str; 4] = ["z025", "z050", "z100", "free"];

fn dir(v: &str) -> std::path::PathBuf {
    workspace_root().join("tests/data/ground-effect").join(v)
}

fn read(v: &str, f: &str) -> String {
    std::fs::read_to_string(dir(v).join(f))
        .unwrap()
        .replace("\r\n", "\n")
}

/// The cl column of every strip line of an MRF FS file, in file order.
fn mrf_strip_cl(text: &str) -> Vec<f64> {
    text.lines()
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            (w.len() == 15 && w[0].parse::<usize>().is_ok()).then(|| w[9].parse().unwrap())
        })
        .collect()
}

/// (CLtot, CDind, VOLAR's CLtot, VOLAR's CDind) of one variant, after the
/// strip check.
fn check(v: &str) -> [f64; 4] {
    let d = dir(v);
    let bytes = std::fs::read(d.join(format!("{v}.avl"))).unwrap();
    let file = volar_geom::input::load_avl_bytes(&bytes, &d).unwrap();
    let mesh = Mesh::from_avl(&file, &d, false).unwrap();
    let ft = parse_mrf(&read(v, "mrf-ft.txt")).unwrap();
    let s = |k: &str| ft.scalar(k).unwrap_or_else(|| panic!("{v}: no {k}"));
    for k in ["Beta", "pb/2V", "qc/2V", "rb/2V", "Mach"] {
        assert_eq!(s(k), 0.0, "{v}: {k}");
    }
    let z = if v == "free" {
        None
    } else {
        Some(file.header.zsym)
    };
    let want_z = match v {
        "z025" => Some(-0.25),
        "z050" => Some(-0.5),
        "z100" => Some(-1.0),
        _ => None,
    };
    assert_eq!(z, want_z, "{v}");
    assert_eq!(file.header.izsym, i32::from(v != "free"), "{v}");
    let p = OperatingPoint {
        alpha: s("Alpha").to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: ft.controls.iter().map(|c| c.1).collect(),
        mach: 0.0,
        xyz_ref: [s("Xref"), s("Yref"), s("Zref")],
        cdref: 0.0,
    };
    let sol = volar_aero::solve(&file, &mesh, &p, &[]).unwrap();
    let (cl, cdi) = (sol.totals.loads.cl, sol.totals.loads.cd - sol.totals.cdv);
    let (acl, acdi) = (s("CLtot"), s("CDind"));
    assert!(
        (cl - acl).abs() <= 1e-10 * acl.abs(),
        "{v}: CL {cl} vs {acl}"
    );
    assert!(
        (cdi - acdi).abs() <= 1e-10 * acdi.abs(),
        "{v}: CDind {cdi} vs {acdi}"
    );
    // Every strip's cl.
    let want = mrf_strip_cl(&read(v, "mrf-fs.txt"));
    let blocks = strip_force_blocks(&mesh, &sol, p.xyz_ref, AxisOptions::default().dir());
    let got: Vec<f64> = blocks
        .iter()
        .flat_map(|b| b.strips.iter().map(|t| t.cl))
        .collect();
    assert_eq!(got.len(), want.len(), "{v}");
    assert_eq!(got.len(), 50, "{v}");
    let peak = want.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    for (j, (g, w)) in got.iter().zip(&want).enumerate() {
        assert!(
            (g - w).abs() <= 1e-10 * peak,
            "{v}: strip {}: {g} vs {w}",
            j + 1
        );
    }
    // The text and VM files are there and AVL's.
    for f in ["text-ft.txt", "text-fs.txt", "text-vm.txt", "mrf-vm.txt"] {
        assert!(!read(v, f).is_empty(), "{v}: {f}");
    }
    [acl, acdi, cl, cdi]
}

/// (Zsym, CL ratio, CDind ratio) rows of docs/ground-effect.md's table.
fn doc_rows() -> Vec<[f64; 3]> {
    let text = std::fs::read_to_string(workspace_root().join("docs/ground-effect.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let head = "| Zsym | height / span | CLtot | CDind | CL / CL free | CDind / CDind free |";
    let at = text.find(head).expect("the table");
    text[at..]
        .lines()
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .map(|l| {
            let c: Vec<&str> = l
                .split('|')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .collect();
            [
                c[0].parse().unwrap(),
                c[4].parse().unwrap(),
                c[5].parse().unwrap(),
            ]
        })
        .collect()
}

#[test]
fn ground_heights_match_avl_and_the_ratio_table() {
    let free = check("free");
    let rows = doc_rows();
    assert_eq!(rows.len(), 3);
    let mut last = (f64::INFINITY, 0.0);
    for (v, row) in VARIANTS[..3].iter().zip(rows) {
        let r = check(v);
        let (cl_ratio, cd_ratio) = (r[2] / free[2], r[3] / free[3]);
        eprintln!("{v}: CL ratio {cl_ratio:.6}, CDind ratio {cd_ratio:.6}");
        assert!((cl_ratio - row[1]).abs() <= 6e-7, "{v}: {cl_ratio}");
        assert!((cd_ratio - row[2]).abs() <= 6e-7, "{v}: {cd_ratio}");
        // Nearer the ground: more lift, less induced drag.
        assert!(cl_ratio > 1.0 && cd_ratio < 1.0, "{v}");
        assert!(
            cl_ratio < last.0 && cd_ratio > last.1,
            "{v}: monotonic in height"
        );
        last = (cl_ratio, cd_ratio);
    }
}

/// The variants differ from hers-zsym05.avl in the third line only, and
/// z025 is that file itself (its FT text equals T724's recording after the
/// header lines).
#[test]
fn variants_are_the_sample_with_another_ground_line() {
    let sample =
        std::fs::read_to_string(workspace_root().join("reference/avl-3.52/runs/hers-zsym05.avl"))
            .unwrap()
            .replace("\r\n", "\n");
    for v in VARIANTS {
        let text = read(v, &format!("{v}.avl"));
        let (a, b): (Vec<&str>, Vec<&str>) = (sample.lines().collect(), text.lines().collect());
        assert_eq!(a.len(), b.len(), "{v}");
        for (i, (x, y)) in a.iter().zip(&b).enumerate() {
            if i != 2 {
                assert_eq!(x, y, "{v}: line {}", i + 1);
            }
        }
    }
    let ours = read("z025", "text-ft.txt");
    let t724 = std::fs::read_to_string(
        workspace_root().join("reference/outputs/hers-zsym05/text/ft-1.txt"),
    )
    .unwrap()
    .replace("\r\n", "\n");
    let tail = |t: &str| t.lines().skip(4).collect::<Vec<_>>().join("\n");
    assert_eq!(tail(&ours), tail(&t724));
}
