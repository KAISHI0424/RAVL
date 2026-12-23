//! T938: OPER's `O` menu (`OPTGET`) in `oper_session`: the recorded
//! `tests/data/operoptions` supra session (see its README) through every
//! item, replayed byte for byte from OPER's entry, with the values it
//! leaves; the start values of two files with `CDCL` polars (profile drag
//! on) against AVL's listing.

use volar_aero::oper::{OperContext, oper_session};
use volar_aero::options::{OperOptions, options_listing};
use volar_io::case::{RunFile, load};
use volar_io::run::mass::MassValues;
use volar_io::run::tables::UnitNames;
use volar_testdata::{runs_dir, workspace_root};

#[test]
fn supra_options() {
    let dir = workspace_root().join("tests/data/operoptions");
    let keys = std::fs::read_to_string(dir.join("supra-options.keys")).unwrap();
    let log = std::fs::read(dir.join("supra-options.log")).unwrap();
    let case = load(&runs_dir().join("supra.avl")).unwrap();
    let RunFile::Read { mut tables, report } = case.run.clone() else {
        panic!("supra has a .run file");
    };
    let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
    let mass = MassValues::from_file(case.mass.as_ref());
    let mut lines = keys.lines();
    assert_eq!(lines.next(), Some("oper"));
    let (mut irun, mut irune) = (1, 0);
    let mut options = OperOptions::new(&case.avl);
    let (text, end) = {
        let mut cx = OperContext {
            file: &case.avl,
            tables: &mut tables,
            irun: &mut irun,
            irune: &mut irune,
            units: &units,
            latin1: report.latin1,
            files: None,
            mass: Some(&mass),
            options: Some(&mut options),
            references: None,
            solver: None,
        };
        oper_session(&mut cx, lines.by_ref())
    };
    assert_eq!(end, Ok(()));
    assert_eq!(lines.collect::<Vec<_>>(), ["quit"]);
    let mark = b" AVL   c>  ";
    let start = log.windows(mark.len()).position(|w| w == mark).unwrap() + mark.len();
    let got = &log[start..(start + text.len()).min(log.len())];
    if got != text.as_slice() {
        let k = got
            .iter()
            .zip(&text)
            .position(|(a, b)| a != b)
            .unwrap_or(got.len().min(text.len()));
        panic!(
            "differs at byte {k}:\nAVL:  {:?}\nVOLAR: {:?}",
            String::from_utf8_lossy(&got[k.saturating_sub(300)..(k + 80).min(got.len())]),
            String::from_utf8_lossy(&text[k.saturating_sub(300)..(k + 80).min(text.len())])
        );
    }
    assert!(log[start + text.len()..].starts_with(b"\n AVL   c>  "));
    let o = &options;
    assert_eq!(o.print, [true, false, true, true]);
    assert!((o.print_hinges, o.print_derivatives) == (true, true));
    assert!(o.viscous && !o.body_forces && o.near_field_body_velocity && o.trailing_leg_forces);
    assert!(!o.axes.standard_axes && !o.axes.stability_axis_rates);
    assert_eq!((o.izsym, o.zsym), (-1, -0.3));
    assert_eq!(o.span_axis, 1.0);
    assert_eq!(o.cores, [5.0, 3.0, -5.0]);
    let text = String::from_utf8(text).unwrap();
    for msg in [
        " Item not recognized\n",
        " Enter print flags T/F (total,surf,strip,elem): \n",
        " Z Symmetry: Ground plane at Zsym =    0.5000\n",
        " Enter Z for symmetry plane: \n",
        "\n Enter core vortex radius/strip width:   2.00000\n",
        "Rates,moments about Body Axes, X along geometric X\n",
    ] {
        assert!(text.contains(msg), "{msg}");
    }
}

#[test]
fn cdcl_files_start_with_profile_drag() {
    for name in ["testcdcl-section", "testcdcl_surface"] {
        let case = load(&runs_dir().join(format!("{name}.avl"))).unwrap();
        let log = std::fs::read_to_string(
            workspace_root().join(format!("tests/data/operoptions/{name}-entry.log")),
        )
        .unwrap();
        let o = OperOptions::new(&case.avl);
        assert!(o.viscous, "{name}");
        let listing = options_listing(&o);
        assert!(log.contains(&listing), "{name}:\n{listing}");
    }
    let supra = load(&runs_dir().join("supra.avl")).unwrap();
    assert!(!OperOptions::new(&supra.avl).viscous);
}
