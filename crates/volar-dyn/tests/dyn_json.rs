//! T879: the dynamics results as JSON (feature `serde`, on by default):
//! every sample's modes, left modes, infos and shapes, plane's locus and
//! Bode table round-trip bit for bit; keys are snake_case and the enums
//! read as words.

#![cfg(feature = "serde")]

mod common;

use common::inputs_of;
use serde::{Serialize, de::DeserializeOwned};
use volar_dyn::eigen::{Derivative, LeftMode, Mode, eigenmodes, left_modes};
use volar_dyn::hq::{AircraftClass, Category, Level};
use volar_dyn::locus::{LocusRow, root_locus};
use volar_dyn::names::{ModeInfo, ModeName, ModeShape, mode_infos, mode_shape};
use volar_dyn::response::{BodePoint, bode, log_frequencies};
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::{SYS_CASES, sys_dump};

fn round_trip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(v: &T) -> String {
    let text = serde_json::to_string(v).unwrap();
    let back: T = serde_json::from_str(&text).unwrap();
    assert_eq!(&back, v, "{text}");
    text
}

#[test]
fn every_sample_round_trips() {
    let mut systems = 0;
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let vee = inp.parval[ip::VEE];
            let a = sysmat(&inp).unwrap().a;
            let modes: Vec<Mode> = eigenmodes(&a, vee, inp.bref, inp.unitl).unwrap();
            let left: Vec<LeftMode> = left_modes(&a, &modes).unwrap();
            let infos: Vec<ModeInfo> = mode_infos(&modes, vee);
            let shapes: Vec<Option<ModeShape>> = modes
                .iter()
                .zip(&infos)
                .map(|(m, i)| mode_shape(m, i.name, vee))
                .collect();
            round_trip(&modes);
            round_trip(&left);
            round_trip(&infos);
            round_trip(&shapes);
            systems += 1;
        }
    }
    assert_eq!(systems, 39);
}

#[test]
fn plane_locus_and_bode_round_trip() {
    let inp = inputs_of(&sys_dump("plane").unwrap()[0].state);
    let v0 = inp.parval[ip::VEE];
    let rows: Vec<LocusRow> = root_locus(&inp, ip::VEE, &[0.9 * v0, v0, 1.1 * v0]).unwrap();
    round_trip(&rows);
    let ss = sysmat(&inp).unwrap();
    let points: Vec<BodePoint> = bode(&ss.a, &ss.b, 2, 0, &log_frequencies(0.01, 100.0, 9));
    round_trip(&points);
}

#[test]
fn keys_and_words() {
    let info = ModeInfo {
        name: ModeName::DutchRoll,
        natural_frequency: 2.0,
        damping_ratio: 0.1,
        period: Some(3.0),
        time_to_half: None,
        time_to_double: Some(4.0),
        roll_sideslip: Some(1.5),
    };
    assert_eq!(
        round_trip(&info),
        r#"{"name":"dutch_roll","natural_frequency":2.0,"damping_ratio":0.1,"period":3.0,"time_to_half":null,"time_to_double":4.0,"roll_sideslip":1.5}"#
    );
    // One written before the ratio was there (T1612).
    let older = r#"{"name":"roll","natural_frequency":2.0,"damping_ratio":1.0,"period":null,"time_to_half":0.3,"time_to_double":null}"#;
    let read: ModeInfo = serde_json::from_str(older).unwrap();
    assert_eq!(read.roll_sideslip, None);
    assert_eq!(round_trip(&ModeName::ShortPeriod), r#""short_period""#);
    assert_eq!(round_trip(&Level::Worse), r#""worse""#);
    assert_eq!(round_trip(&Category::B), r#""B""#);
    assert_eq!(round_trip(&AircraftClass::IIL), r#""II-L""#);
    assert_eq!(round_trip(&AircraftClass::IV), r#""IV""#);
    let d = Derivative {
        moment: true,
        axis: 1,
        component: 4,
    };
    assert_eq!(round_trip(&d), r#"{"moment":true,"axis":1,"component":4}"#);
}
