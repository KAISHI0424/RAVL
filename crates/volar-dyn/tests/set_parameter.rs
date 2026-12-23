//! T894: PARMOD's value checks as a structured setter: every check's
//! boundary on both sides, NaN passing as in AVL, AVL's message texts,
//! and `set_parameter` for one case or all cases (T854's recorded
//! sessions, which now go through the same checks, still match: see
//! `parmod.rs`).

use volar_dyn::parmod::{ParameterError, check_parameter, set_parameter};
use volar_io::case::{RunFile, load};
use volar_io::run::tables::Parameter;
use volar_testdata::runs_dir;

#[test]
fn boundaries_of_every_check() {
    let nan = f64::NAN;
    for p in [Parameter::Bank, Parameter::Elevation] {
        for (v, ok) in [
            (-90.0, false),
            (-89.999_999, true),
            (0.0, true),
            (89.999_999, true),
            (90.0, false),
            (nan, true),
        ] {
            assert_eq!(check_parameter(p, v).is_ok(), ok, "{p:?} {v}");
        }
    }
    for (v, ok) in [
        (-1e-300, false),
        (-0.0, true),
        (0.0, true),
        (0.999, true),
        (0.999_000_000_1, false),
        (nan, true),
    ] {
        assert_eq!(check_parameter(Parameter::Mach, v).is_ok(), ok, "Mach {v}");
    }
    for p in [
        Parameter::Velocity,
        Parameter::Mass,
        Parameter::Ixx,
        Parameter::Iyy,
        Parameter::Izz,
        Parameter::Density,
        Parameter::Gravity,
    ] {
        for (v, ok) in [
            (-1.0, false),
            (-0.0, false),
            (0.0, false),
            (1e-300, true),
            (nan, true),
        ] {
            assert_eq!(check_parameter(p, v).is_ok(), ok, "{p:?} {v}");
        }
    }
    for p in [
        Parameter::Ixy,
        Parameter::Iyz,
        Parameter::Izx,
        Parameter::XCg,
        Parameter::YCg,
        Parameter::ZCg,
        Parameter::Cd0,
        Parameter::ViscClA,
        Parameter::ViscClU,
        Parameter::ViscCmA,
        Parameter::ViscCmU,
    ] {
        for v in [-1e9, -0.0, 0.0, 1e9, nan] {
            assert!(check_parameter(p, v).is_ok(), "{p:?} {v}");
        }
    }
}

#[test]
fn messages_are_avls() {
    let m = |p, v| check_parameter(p, v).unwrap_err().to_string();
    assert_eq!(m(Parameter::Bank, 95.0), "* Must have  -90 < bank < +90");
    assert_eq!(
        m(Parameter::Elevation, -95.0),
        "* Must have  -90 < elevation < +90"
    );
    assert_eq!(m(Parameter::Mach, 1.2), "* Must have 0 < Mach < 0.999");
    assert_eq!(m(Parameter::Velocity, 0.0), "* Must have  V > 0");
    assert_eq!(m(Parameter::Mass, 0.0), "* Must have  m > 0");
    assert_eq!(m(Parameter::Ixx, 0.0), "* Must have  Ixx > 0");
    assert_eq!(m(Parameter::Iyy, 0.0), "* Must have  Iyy > 0");
    assert_eq!(m(Parameter::Izz, 0.0), "* Must have  Izz > 0");
    assert_eq!(m(Parameter::Density, 0.0), "* Must have  rho > 0");
    assert_eq!(m(Parameter::Gravity, 0.0), "* Must have  g > 0");
    assert_eq!(
        check_parameter(Parameter::Velocity, -2.0),
        Err(ParameterError::NotPositive(Parameter::Velocity, -2.0))
    );
}

#[test]
fn one_case_or_all_cases() {
    let case = load(&runs_dir().join("supra.avl")).unwrap();
    let RunFile::Read { mut tables, .. } = case.run else {
        panic!("supra has a .run file");
    };
    assert_eq!(tables.nrun, 5);
    let before = tables.parval.clone();
    let v = Parameter::Velocity as usize;
    set_parameter(&mut tables, 3, Parameter::Velocity, 7.0, false).unwrap();
    for (k, row) in tables.parval.iter().enumerate() {
        let want = if k == 2 { 7.0 } else { before[k][v] };
        assert_eq!(row[v], want, "case {}", k + 1);
    }
    set_parameter(&mut tables, 3, Parameter::Velocity, 8.0, true).unwrap();
    for (k, row) in tables.parval.iter().enumerate() {
        let want = if k < 5 { 8.0 } else { before[k][v] };
        assert_eq!(row[v], want, "case {}", k + 1);
    }
    // A refused value changes nothing.
    let now = tables.parval.clone();
    assert!(set_parameter(&mut tables, 1, Parameter::Velocity, -1.0, true).is_err());
    assert_eq!(tables.parval, now);
}
