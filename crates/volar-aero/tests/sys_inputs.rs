//! T981: `sys_inputs` fills SYSMAT's inputs from a trimmed run case: on
//! plane's run case 1 each field equals the value written out by hand
//! from the trim, the mass file and the apparent mass, bit for bit.

mod common;

use common::load_case;
use volar_aero::{AxisOptions, Session, TRIM_ITERATIONS, case_constraints, references, sys_inputs};
use volar_geom::apparent::apparent_mass;
use volar_io::case::RunFile;
use volar_io::mass::read_mass_file;
use volar_testdata::runs_dir;

#[test]
fn fields_from_trim_mass_and_references() {
    for name in ["plane", "b737"] {
        let (case, mesh) = load_case(name);
        let RunFile::Read { tables, .. } = &case.run else {
            panic!("{name} has a .run file");
        };
        let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
        let deldes = vec![0.0; mesh.n_designs];
        let trim = Session::new()
            .exec(
                &case.avl,
                &mesh,
                &run,
                &deldes,
                TRIM_ITERATIONS,
                AxisOptions::default(),
            )
            .unwrap();
        let mass = read_mass_file(&runs_dir().join(format!("{name}.mass"))).unwrap();
        let unitl = mass.length_unit.value;
        let inp = sys_inputs(&case.avl, &mesh, tables.parval[0], unitl, &trim.solution);

        let b = |x: f64| x.to_bits();
        let v = |x: volar_geom::Vec3| [x.x, x.y, x.z].map(f64::to_bits);
        let refs = references(&case.avl.header);
        let app = apparent_mass(&mesh, unitl);
        let t = &trim.solution.totals;
        let f = &trim.solution.flow;
        assert_eq!(inp.parval.map(b), tables.parval[0].map(b), "{name}");
        assert_eq!(b(inp.unitl), b(unitl), "{name}");
        assert_eq!(
            [inp.sref, inp.cref, inp.bref].map(b),
            [refs.sref, refs.cref, refs.bref].map(b),
            "{name}"
        );
        assert_eq!(
            format!("{:?}", inp.amass),
            format!("{:?}", app.mass),
            "{name}"
        );
        assert_eq!(
            format!("{:?}", inp.ainer),
            format!("{:?}", app.inertia),
            "{name}"
        );
        assert_eq!(inp.vinf.map(b), v(f.vinf), "{name}");
        assert_eq!(inp.wrot.map(b), v(f.wrot), "{name}");
        assert_eq!(inp.cftot.map(b), v(t.loads.cf), "{name}");
        assert_eq!(inp.cmtot.map(b), v(t.loads.cm), "{name}");
        for k in 0..6 {
            assert_eq!(inp.cftot_u[k].map(b), v(t.derivs.u[k].cf), "{name} u{k}");
            assert_eq!(inp.cmtot_u[k].map(b), v(t.derivs.u[k].cm), "{name} u{k}");
        }
        assert_eq!(inp.cftot_d.len(), mesh.n_controls, "{name}");
        assert_eq!(inp.cmtot_d.len(), mesh.n_controls, "{name}");
        for (k, d) in t.derivs.d.iter().enumerate() {
            assert_eq!(inp.cftot_d[k].map(b), v(d.cf), "{name} d{k}");
            assert_eq!(inp.cmtot_d[k].map(b), v(d.cm), "{name} d{k}");
        }
        // The apparent mass is not zero on these samples, so the field is
        // the mesh's and not a default.
        assert!(
            format!("{:?}", inp.amass)
                .chars()
                .any(|c| ('1'..='9').contains(&c)),
            "{name}"
        );
    }
}

/// T982: the tests build SYSMAT's inputs with `sys_inputs`, not with a
/// struct literal of their own.
#[test]
fn no_hand_written_inputs_in_tests() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        seen += 1;
        let text = std::fs::read_to_string(&path)
            .unwrap()
            .replace("\r\n", "\n");
        let lines: Vec<&str> = text.lines().collect();
        for w in lines.windows(2) {
            let literal =
                w[0].trim_end().ends_with("SysInputs {") && w[1].trim_start().starts_with("parval");
            assert!(!literal, "{}: a SysInputs literal", path.display());
        }
    }
    assert!(seen > 100, "{seen} test files");
}
