//! T891: response CSVs with angles and angular rates in degrees: the
//! header, the converted columns bit for bit, round trips of both forms,
//! CRLF files, and refusals with their exact messages.

use proptest::prelude::*;
use volar_dyn::response::{
    ANGLE_STATES, AngleUnit, CSV_HEADER, CSV_HEADER_DEG, CsvError, read_response_csv,
    read_response_csv_any, response_csv, response_csv_degrees,
};
use volar_dyn::sysmat::{NSYS, je};

#[test]
fn degree_header_marks_exactly_the_angle_columns() {
    assert_eq!(
        CSV_HEADER_DEG.join(","),
        "t,u,w,q_deg,theta_deg,v,p_deg,r_deg,phi_deg,x,y,z,psi_deg"
    );
    for i in 0..NSYS {
        let angle = ANGLE_STATES.contains(&i);
        let want = if angle {
            format!("{}_deg", CSV_HEADER[i + 1])
        } else {
            CSV_HEADER[i + 1].to_string()
        };
        assert_eq!(CSV_HEADER_DEG[i + 1], want, "state {i}");
    }
    assert_eq!(ANGLE_STATES, [je::Q, je::TH, je::P, je::R, je::PH, je::PS]);
}

fn states() -> impl Strategy<Value = (Vec<f64>, Vec<[f64; NSYS]>)> {
    (1usize..8).prop_flat_map(|n| {
        (
            proptest::collection::vec(-1e3f64..1e3, n),
            proptest::collection::vec(proptest::array::uniform12(-1e6f64..1e6), n),
        )
    })
}

proptest! {
    #[test]
    fn both_forms_round_trip((times, xs) in states()) {
        let rad = response_csv(&times, &xs);
        let (unit, t, x) = read_response_csv_any(&rad).unwrap();
        prop_assert_eq!(unit, AngleUnit::Radians);
        prop_assert_eq!(&t, &times);
        prop_assert_eq!(&x, &xs);

        let deg = response_csv_degrees(&times, &xs);
        let (unit, t, x) = read_response_csv_any(&deg).unwrap();
        prop_assert_eq!(unit, AngleUnit::Degrees);
        prop_assert_eq!(&t, &times);
        for (got, orig) in x.iter().zip(&xs) {
            for i in 0..NSYS {
                let want = if ANGLE_STATES.contains(&i) { orig[i].to_degrees() } else { orig[i] };
                prop_assert_eq!(got[i].to_bits(), want.to_bits(), "state {}", i);
            }
        }
        // Same number of lines; the non-angle fields are the same text.
        let r: Vec<&str> = rad.lines().collect();
        let d: Vec<&str> = deg.lines().collect();
        prop_assert_eq!(r.len(), d.len());
        for (a, b) in r.iter().zip(&d).skip(1) {
            let (fa, fb): (Vec<&str>, Vec<&str>) = (a.split(',').collect(), b.split(',').collect());
            for c in 0..=NSYS {
                if c == 0 || !ANGLE_STATES.contains(&(c - 1)) {
                    prop_assert_eq!(fa[c], fb[c]);
                }
            }
        }
        // CRLF reads the same.
        let crlf = deg.replace('\n', "\r\n");
        prop_assert_eq!(read_response_csv_any(&crlf).unwrap(), (AngleUnit::Degrees, t, x));
        // The radian reader refuses the degree file by its header.
        prop_assert!(matches!(read_response_csv(&deg), Err(CsvError::Header(_))));
    }
}

#[test]
fn a_known_value_in_degrees() {
    let mut x = [0.0; NSYS];
    x[je::TH] = std::f64::consts::FRAC_PI_2;
    x[je::U] = 1.5;
    let text = response_csv_degrees(&[0.0], &[x]);
    assert_eq!(
        text,
        "t,u,w,q_deg,theta_deg,v,p_deg,r_deg,phi_deg,x,y,z,psi_deg\n0,1.5,0,0,90,0,0,0,0,0,0,0,0\n"
    );
}

#[test]
fn refusals_name_the_line() {
    let bad_unit = "t,u,w,q_deg,theta_grad,v,p_deg,r_deg,phi_deg,x,y,z,psi_deg\n";
    let e = read_response_csv_any(bad_unit).unwrap_err();
    assert_eq!(
        e.to_string(),
        "line 1: expected the header \"t,u,w,q,theta,v,p,r,phi,x,y,z,psi\", found \
         \"t,u,w,q_deg,theta_grad,v,p_deg,r_deg,phi_deg,x,y,z,psi_deg\""
    );
    let deg = response_csv_degrees(&[0.0, 1.0], &[[0.0; NSYS]; 2]);
    let broken = deg.replacen("\n1,0,", "\n1,zz,", 1);
    let e = read_response_csv_any(&broken).unwrap_err();
    assert_eq!(
        e,
        CsvError::Number {
            line: 3,
            column: 2,
            text: "zz".into()
        }
    );
    let cut: String = deg.lines().take(2).collect::<Vec<_>>().join("\n") + "\n1,2\n";
    assert_eq!(
        read_response_csv_any(&cut).unwrap_err(),
        CsvError::Fields { line: 3, found: 2 }
    );
}
