//! T1029 (plan P4): the ISA atmosphere and per-strip Reynolds numbers.
//! Temperature, pressure, density and viscosity at 0, 5 and 11 km equal
//! the standard table (U.S. Standard Atmosphere 1976 / ISA, as printed
//! to 4 significant digits); b737's strip Reynolds numbers at its run
//! case's speed equal `V c Lunit / nu` computed by hand to 1e-12.

mod common;

use common::load_case;
use volar_aero::polar::{isa, strip_reynolds};
use volar_dyn::sysmat::ip;
use volar_io::case::RunFile;
use volar_io::mass::read_mass_file;
use volar_testdata::runs_dir;

/// 4 significant digits.
fn digits4(got: f64, table: f64) {
    assert!(
        (got - table).abs() <= 0.5e-3 * table.abs(),
        "{got} vs table {table}"
    );
}

#[test]
fn isa_against_the_standard_table() {
    // altitude, T (K), p (Pa), rho (kg/m^3), mu (Pa s), nu (m^2/s)
    let table = [
        (0.0, 288.15, 1.013e5, 1.225, 1.789e-5, 1.461e-5),
        (5000.0, 255.65, 5.402e4, 0.7361, 1.628e-5, 2.212e-5),
        (11_000.0, 216.65, 2.263e4, 0.3639, 1.422e-5, 3.906e-5),
    ];
    for (h, t, p, rho, mu, nu) in table {
        let a = isa(h).unwrap();
        digits4(a.temperature, t);
        digits4(a.pressure, p);
        digits4(a.density, rho);
        digits4(a.viscosity, mu);
        digits4(a.kinematic_viscosity(), nu);
    }
    // Sea level exactly as defined.
    let a = isa(0.0).unwrap();
    assert_eq!((a.temperature, a.pressure), (288.15, 101_325.0));
    // Continuous at 11 km, isothermal above.
    let (below, above) = (isa(11_000.0).unwrap(), isa(11_000.000_001).unwrap());
    // dp/dh is -rho g, about -3.6 Pa/m here: 1e-6 m moves p by 3.6e-6 Pa.
    assert!((below.pressure - above.pressure).abs() <= 1e-5);
    assert_eq!(
        isa(15_000.0).unwrap().temperature,
        isa(11_000.0).unwrap().temperature
    );
    // 20 km geopotential: 5475 Pa in the table.
    digits4(isa(20_000.0).unwrap().pressure, 5475.0);
    assert_eq!(isa(-2000.1), None);
    assert_eq!(isa(20_000.1), None);
    assert_eq!(isa(f64::NAN), None);
}

#[test]
fn b737_strip_reynolds_by_hand() {
    let (case, mesh) = load_case("b737");
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("b737 has a .run file");
    };
    let speed = tables.parval[0][ip::VEE];
    assert!(speed > 0.0, "b737's run case has a speed");
    let unitl = read_mass_file(&runs_dir().join("b737.mass"))
        .unwrap()
        .length_unit
        .value;
    for h in [0.0, 5000.0, 11_000.0] {
        let a = isa(h).unwrap();
        let re = strip_reynolds(&mesh, speed, unitl, &a);
        assert_eq!(re.len(), mesh.strips.len());
        let nu = a.viscosity / a.density;
        for (r, s) in re.iter().zip(&mesh.strips) {
            let want = speed * s.chord * unitl / nu;
            assert!((r - want).abs() <= 1e-12 * want, "{r} vs {want}");
        }
        // Higher means thinner air and fewer Reynolds.
        if h > 0.0 {
            let sea = strip_reynolds(&mesh, speed, unitl, &isa(0.0).unwrap());
            assert!(re.iter().zip(&sea).all(|(x, y)| x < y));
        }
    }
}

#[test]
fn density_gives_the_altitude_back() {
    use volar_aero::polar::isa_altitude;
    for h in [-2000.0, -500.0, 0.0, 5000.0, 11_000.0, 15_000.0, 20_000.0] {
        let rho = isa(h).unwrap().density;
        let back = isa_altitude(rho).unwrap();
        assert!((back - h).abs() <= 1e-9, "{h}: {back}");
    }
    assert_eq!(
        isa_altitude(2.0).unwrap_err().to_string(),
        "density 2 kg/m^3 is outside the ISA's 0.08803 to 1.47808 (20 km to -2 km)"
    );
    assert!(isa_altitude(0.05).is_err());
    assert!(isa_altitude(f64::NAN).is_err());
}

#[test]
fn b737_run_case_density_sets_the_viscosity() {
    use volar_aero::polar::{isa_altitude, strip_reynolds_for_case};
    let (case, mesh) = load_case("b737");
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("b737 has a .run file");
    };
    let pv = tables.parval[0];
    let unitl = read_mass_file(&runs_dir().join("b737.mass"))
        .unwrap()
        .length_unit
        .value;
    let h = isa_altitude(pv[ip::RHO]).unwrap();
    let want = strip_reynolds(&mesh, pv[ip::VEE], unitl, &isa(h).unwrap());
    let got = strip_reynolds_for_case(&mesh, &pv, unitl).unwrap();
    for (g, w) in got.iter().zip(&want) {
        assert!((g - w).abs() <= 1e-12 * w, "{g} vs {w}");
    }
    eprintln!(
        "b737 run case: rho {} -> ISA altitude {h:.1} m",
        pv[ip::RHO]
    );
}

/// T1074: a run case's strip conditions: Reynolds numbers as
/// `strip_reynolds_for_case`, every strip at the run case's Mach number
/// bit for bit; the struct round trips through JSON exactly.
#[test]
fn b737_strip_conditions() {
    use volar_aero::polar::{StripConditions, strip_conditions_for_case, strip_reynolds_for_case};
    let (case, mesh) = load_case("b737");
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("b737 has a .run file");
    };
    let unitl = read_mass_file(&runs_dir().join("b737.mass"))
        .unwrap()
        .length_unit
        .value;
    let mut checked = 0;
    for (ir, &run_pv) in tables.parval.iter().enumerate() {
        let mut pv = run_pv;
        pv[volar_io::run::tables::Parameter::Mach as usize] = 0.1 * ir as f64 + 0.05;
        let Ok(re) = strip_reynolds_for_case(&mesh, &pv, unitl) else {
            // A run case without an ISA density refuses both ways.
            assert!(strip_conditions_for_case(&mesh, &pv, unitl).is_err());
            continue;
        };
        checked += 1;
        let c = strip_conditions_for_case(&mesh, &pv, unitl).unwrap();
        assert_eq!(c.reynolds, re);
        assert_eq!(c.mach.len(), mesh.strips.len());
        assert!(c.mach.iter().all(|&m| m == 0.1 * ir as f64 + 0.05));
        let json = serde_json::to_string(&c).unwrap();
        let back: StripConditions = serde_json::from_str(&json).unwrap();
        assert_eq!(back, c);
    }
    assert!(checked >= 1, "{checked} run cases with an ISA density");
    let mut bad = tables.parval[0];
    bad[ip::RHO] = 3.0;
    assert_eq!(
        strip_conditions_for_case(&mesh, &bad, unitl)
            .unwrap_err()
            .to_string(),
        "density 3 kg/m^3 is outside the ISA's 0.08803 to 1.47808 (20 km to -2 km)"
    );
}

/// T1096: sweep-corrected strip Mach numbers. An unswept wing keeps the
/// run case's Mach on every strip bit for bit; a wing swept 30 degrees at
/// its quarter chord (constant chord) has every strip, the YDUPLICATE
/// image included, at M cos 30 to 1e-12; the plain conditions are
/// unchanged.
#[test]
fn swept_strip_mach() {
    use volar_aero::polar::{
        quarter_chord_sweep_cos, strip_conditions_for_case, strip_conditions_swept,
    };
    let (case, _) = load_case("b737");
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("b737 has a .run file");
    };
    let mut pv = tables.parval[0];
    pv[ip::RHO] = 1.0;
    pv[ip::VEE] = 50.0;
    pv[volar_io::run::tables::Parameter::Mach as usize] = 0.6;
    let tan30 = 30f64.to_radians().tan();
    for (sweep, want_cos) in [(0.0, 1.0), (tan30 * 4.0, 30f64.to_radians().cos())] {
        let avl = volar_io::avl::parse_avl(&format!(
            "Wing\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
             SURFACE\nWing\n4 1.0 10 1.0\nYDUPLICATE\n0.0\n\
             SECTION\n0 0 0 1 0\nSECTION\n{sweep} 4 0 1 0\n"
        ))
        .unwrap();
        let mesh = volar_geom::mesh::Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
        assert_eq!(mesh.strips.len(), 20);
        let plain = strip_conditions_for_case(&mesh, &pv, 1.0).unwrap();
        let swept = strip_conditions_swept(&mesh, &pv, 1.0).unwrap();
        assert_eq!(swept.reynolds, plain.reynolds);
        assert!(plain.mach.iter().all(|&m| m == 0.6));
        for (j, (&m, s)) in swept.mach.iter().zip(&mesh.strips).enumerate() {
            if sweep == 0.0 {
                assert_eq!(m, 0.6, "strip {j}");
                assert_eq!(quarter_chord_sweep_cos(s), 1.0);
            } else {
                assert!((m - 0.6 * want_cos).abs() <= 1e-12, "strip {j}: {m}");
            }
        }
    }
}

/// T1124: run cases in the case's own units. plane's mass file gives
/// Lunit 1 ft, Munit 1 slug, Tunit 1 s; its run case (64.54 ft/s,
/// 0.0005846 slug/ft^3) turned into SI gives the same strip conditions as
/// `strip_conditions_for_case` of the SI values bit for bit, at an ISA
/// altitude near 12.2 km (0.301 kg/m^3); unknown unit names are refused exactly; no mass
/// file means SI.
#[test]
fn plane_run_case_in_imperial_units() {
    use volar_aero::polar::{
        UnitScales, isa_altitude, strip_conditions_for_case, strip_conditions_in_units, unit_scales,
    };
    let (case, mesh) = load_case("plane");
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("plane has a .run file");
    };
    let mass = read_mass_file(&runs_dir().join("plane.mass")).unwrap();
    let s = unit_scales(Some(&mass)).unwrap();
    let slug_ft3 = 14.593_902_937_206_364 / (0.3048 * 0.3048 * 0.3048);
    assert_eq!(
        (s.length, s.velocity, s.density),
        (0.3048, 0.3048, slug_ft3)
    );
    let pv = tables.parval[0];
    let mut si = pv;
    si[ip::VEE] = pv[ip::VEE] * 0.3048;
    si[ip::RHO] = pv[ip::RHO] * slug_ft3;
    assert!((si[ip::VEE] - 19.672).abs() < 1e-3, "{}", si[ip::VEE]);
    let h = isa_altitude(si[ip::RHO]).unwrap();
    assert!((11_500.0..13_000.0).contains(&h), "{h} m");
    assert_eq!(
        strip_conditions_in_units(&mesh, &pv, s).unwrap(),
        strip_conditions_for_case(&mesh, &si, 0.3048).unwrap()
    );
    // Units VOLAR does not know, and the placeholder names.
    let mut odd = mass.clone();
    odd.length_unit.unit = "furlong".to_string();
    assert_eq!(
        unit_scales(Some(&odd)).unwrap_err().to_string(),
        "Lunit unit \"furlong\" is not one VOLAR knows (use m, cm, mm, km, ft, in for lengths, \
         kg, g, slug, lbm for masses, s, ms, min for times)"
    );
    assert_eq!(unit_scales(None).unwrap(), UnitScales::SI);
    assert_eq!(
        unit_scales(Some(&volar_io::mass::MassFile::default())).unwrap(),
        UnitScales::SI
    );
}

/// T1139: AVL keeps a run case's velocity and density in the mass file's
/// named units, the geometry in `Lunit`. b737's `Lunit = 0.3048 m`,
/// `Munit = 0.4535 kg` leave its run case 1 (250 m/s, 0.38 kg/m^3, as
/// its `.run` file prints them) in SI, the chords scaled by 0.3048; the
/// conditions equal `strip_conditions_for_case` of the run case's own
/// numbers with that length unit bit for bit (ISA altitude near 10.7 km).
#[test]
fn b737_run_case_units_are_the_named_ones() {
    use volar_aero::polar::{
        isa_altitude, strip_conditions_for_case, strip_conditions_in_units, unit_scales,
    };
    let (case, mesh) = load_case("b737");
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("b737 has a .run file");
    };
    let mass = read_mass_file(&runs_dir().join("b737.mass")).unwrap();
    let s = unit_scales(Some(&mass)).unwrap();
    assert_eq!((s.length, s.velocity, s.density), (0.3048, 1.0, 1.0));
    let pv = tables.parval[0];
    assert_eq!((pv[ip::VEE], pv[ip::RHO]), (250.0, 0.38));
    let h = isa_altitude(pv[ip::RHO]).unwrap();
    assert!((10_500.0..10_800.0).contains(&h), "{h} m");
    let got = strip_conditions_in_units(&mesh, &pv, s).unwrap();
    assert_eq!(got, strip_conditions_for_case(&mesh, &pv, 0.3048).unwrap());
    // Chords of about 1 to 38 m at 250 m/s near 10.7 km: Reynolds numbers
    // of 7.1e6 to 2.5e8 (in Lunit, feet, they would be 3.3 times less).
    let (lo, hi) = got
        .reynolds
        .iter()
        .fold((f64::INFINITY, 0.0f64), |(l, h), &r| (l.min(r), h.max(r)));
    assert!(lo > 7e6 && hi < 2.6e8, "{lo:e} to {hi:e}");
    // supra: `Lunit = 0.0254 m`, `Munit = 0.001 kg`: geometry in inches,
    // velocity and density still in m/s and kg/m^3.
    let supra = read_mass_file(&runs_dir().join("supra.mass")).unwrap();
    let s = unit_scales(Some(&supra)).unwrap();
    assert_eq!((s.length, s.velocity, s.density), (0.0254, 1.0, 1.0));
}
