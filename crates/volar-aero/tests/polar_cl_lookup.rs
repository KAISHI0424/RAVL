//! T1028 (plan P3): cd and cm at a given cl, Reynolds and Mach number
//! from polar tables. At table points the lookup returns the table
//! exactly; between points it equals the hand-computed interpolation (in
//! cl, log(Re) and Mach) to 1e-14; outside the table it clamps and says
//! which step clamped.

use volar_aero::polar::{Clamped, lookup, set_at_cl};
use volar_io::polar::{PolarSet, read_polar_csv};

/// Two Reynolds numbers at Mach 0 and one at Mach 0.6; the 1e6 set
/// stalls (cl falls after alpha 12).
const CSV: &str = "re,mach,alpha,cl,cd,cm\n\
                   1e5,0,-4,-0.3,0.016,-0.01\n\
                   1e5,0,0,0.1,0.012,-0.02\n\
                   1e5,0,4,0.5,0.015,-0.03\n\
                   1e5,0,8,0.8,0.024,-0.035\n\
                   1e6,0,-4,-0.32,0.009,-0.012\n\
                   1e6,0,0,0.12,0.006,-0.022\n\
                   1e6,0,4,0.56,0.007,-0.031\n\
                   1e6,0,12,1.3,0.019,-0.04\n\
                   1e6,0,16,1.1,0.05,-0.06\n\
                   1e6,0.6,-2,-0.1,0.01,-0.015\n\
                   1e6,0.6,2,0.4,0.011,-0.03\n\
                   1e6,0.6,6,0.9,0.016,-0.04\n";

fn table() -> Vec<PolarSet> {
    read_polar_csv(CSV).unwrap()
}

fn close(got: f64, want: f64) {
    assert!(
        (got - want).abs() <= 1e-14 * want.abs().max(1e-3),
        "{got} vs {want}"
    );
}

#[test]
fn table_points_are_returned_exactly() {
    let t = table();
    for s in &t {
        for k in 0..s.cl.len() {
            let got = lookup(&t, s.cl[k], s.reynolds, s.mach);
            assert_eq!((got.cd, got.cm), (s.cd[k], s.cm[k]), "{s:?} row {k}");
            assert_eq!(got.clamped, Clamped::default());
        }
    }
}

#[test]
fn between_points_equals_hand_interpolation() {
    let t = table();
    // In cl: 1e5 set between cl 0.1 and 0.5, a quarter of the way.
    let got = lookup(&t, 0.2, 1e5, 0.0);
    close(got.cd, 0.012 + 0.25 * (0.015 - 0.012));
    close(got.cm, -0.02 + 0.25 * (-0.03 + 0.02));
    // In log(Re): halfway between 1e5 and 1e6 at a cl both sets hold
    // as interpolations.
    let re = (1e5f64 * 1e6).sqrt();
    let (a, b) = (set_at_cl(&t[0], 0.3), set_at_cl(&t[1], 0.3));
    let got = lookup(&t, 0.3, re, 0.0);
    close(got.cd, 0.5 * (a.cd + b.cd));
    close(got.cm, 0.5 * (a.cm + b.cm));
    // By hand: 1e5 at cl 0.3 is halfway 0.1..0.5; 1e6 at cl 0.3 is
    // (0.3 - 0.12) / 0.44 of the way 0.12..0.56.
    let w = (0.3 - 0.12) / 0.44;
    let cd5 = 0.012 + 0.5 * 0.003;
    let cd6 = 0.006 + w * 0.001;
    close(got.cd, 0.5 * (cd5 + cd6));
    // In Mach: Mach 0.3 at Re 1e6 is halfway between the Mach 0 and 0.6
    // sets.
    let got = lookup(&t, 0.4, 1e6, 0.3);
    let m0 = set_at_cl(&t[1], 0.4);
    let m6 = set_at_cl(&t[2], 0.4);
    close(got.cd, 0.5 * (m0.cd + m6.cd));
    close(m6.cd, 0.011);
    assert_eq!(got.clamped, Clamped::default());
}

#[test]
fn stalled_set_takes_the_first_segment_in_alpha_order() {
    let t = table();
    // cl 1.2 lies on 4..12 (rising) and on 12..16 (falling); the rising
    // one comes first.
    let got = set_at_cl(&t[1], 1.2);
    let w = (1.2 - 0.56) / (1.3 - 0.56);
    close(got.cd, 0.007 + w * (0.019 - 0.007));
    assert!(!got.clamped.cl);
}

#[test]
fn outside_the_table_clamps_and_says_so() {
    let t = table();
    // cl above the 1e6 set's largest (1.3 at alpha 12, not the last row).
    let got = lookup(&t, 1.5, 1e6, 0.0);
    assert_eq!((got.cd, got.cm), (0.019, -0.04));
    assert_eq!(
        got.clamped,
        Clamped {
            cl: true,
            reynolds: false,
            mach: false
        }
    );
    // cl below every row.
    let got = set_at_cl(&t[0], -1.0);
    assert_eq!((got.cd, got.cm, got.clamped.cl), (0.016, -0.01, true));
    // Reynolds number below and above the Mach 0 sets.
    let got = lookup(&t, 0.1, 1e4, 0.0);
    assert_eq!((got.cd, got.cm), (0.012, -0.02));
    assert!(got.clamped.reynolds && !got.clamped.cl && !got.clamped.mach);
    let got = lookup(&t, 0.12, 5e6, 0.0);
    assert_eq!((got.cd, got.cm), (0.006, -0.022));
    assert!(got.clamped.reynolds);
    // Mach above the table: the Mach 0.6 set; any() sees it.
    let got = lookup(&t, 0.4, 1e6, 0.8);
    assert_eq!((got.cd, got.cm), (0.011, -0.03));
    assert!(got.clamped.mach && got.clamped.any());
    // Mach 0.3 at Re 2e6: the Mach 0.6 group has one set, clamped in Re
    // there, and the Mach 0 group clamps too.
    assert!(lookup(&t, 0.4, 2e6, 0.3).clamped.reynolds);
    // NaN is clamped, never interpolated.
    assert!(lookup(&t, 0.4, f64::NAN, 0.0).clamped.reynolds);
}

#[test]
fn slopes_are_the_segments() {
    let t = table();
    let s = &t[0];
    let seg = |k: usize| (s.cd[k + 1] - s.cd[k]) / (s.cl[k + 1] - s.cl[k]);
    // Inside a segment, at an inner row (the mean of its two segments'
    // slopes, T1158), at the first and last rows (their one segment),
    // clamped (0).
    assert_eq!(set_at_cl(s, 0.2).dcd_dcl, seg(1));
    assert_eq!(set_at_cl(s, 0.1).dcd_dcl, 0.5 * (seg(0) + seg(1)));
    assert_ne!(seg(0), seg(1));
    assert_eq!(set_at_cl(s, -0.3).dcd_dcl, seg(0));
    assert_eq!(set_at_cl(s, 0.8).dcd_dcl, seg(2));
    assert_eq!(set_at_cl(s, 2.0).dcd_dcl, 0.0);
    let mseg = |k: usize| (s.cm[k + 1] - s.cm[k]) / (s.cl[k + 1] - s.cl[k]);
    assert_eq!(set_at_cl(s, 0.2).dcm_dcl, mseg(1));
    assert_eq!(set_at_cl(s, 0.1).dcm_dcl, 0.5 * (mseg(0) + mseg(1)));
    // Within round-off of the inner row (ROW_SLOPE_BAND) its mean slope,
    // the values still the segment's; farther off the segment's slope.
    for d in [1e-16, -1e-16, 5e-13, -5e-13] {
        let got = set_at_cl(s, 0.1 + d);
        assert_eq!(got.dcd_dcl, 0.5 * (seg(0) + seg(1)), "{d}");
        assert_eq!(got.dcm_dcl, 0.5 * (mseg(0) + mseg(1)), "{d}");
        let k = if d > 0.0 { 1 } else { 0 };
        let t = (0.1 + d - s.cl[k]) / (s.cl[k + 1] - s.cl[k]);
        assert_eq!(got.cd, s.cd[k] + t * (s.cd[k + 1] - s.cd[k]), "{d}");
    }
    const { assert!(volar_aero::polar::ROW_SLOPE_BAND == 1e-12) };
    for d in [1e-9, -1e-9] {
        let k = if d > 0.0 { 1 } else { 0 };
        assert_eq!(set_at_cl(s, 0.1 + d).dcd_dcl, seg(k), "{d}");
    }
    assert_eq!(set_at_cl(s, 0.8).dcm_dcl, mseg(2));
    assert_eq!(set_at_cl(s, -2.0).dcm_dcl, 0.0);
    // Blended in log(Re) like cd.
    let re = (1e5f64 * 1e6).sqrt();
    let got = lookup(&t, 0.3, re, 0.0);
    let (a, b) = (set_at_cl(&t[0], 0.3), set_at_cl(&t[1], 0.3));
    close(got.dcd_dcl, 0.5 * (a.dcd_dcl + b.dcd_dcl));
}
