//! T370: the TRMSET probe's committed output parses: 60 states, each with
//! the run case's 7 variables, 12 constraints and 30 parameters, tagged as
//! a trim case not yet converged, and TRMSET's messages.

use volar_testdata::trim_setup_states;

#[test]
fn the_committed_output_parses() {
    let states = trim_setup_states().unwrap();
    assert_eq!(states.len(), 60);
    let mut velocity = 0;
    let mut cl = 0;
    let mut from_constraint = 0;
    for s in &states {
        assert_eq!(
            (s.icon.len(), s.conval.len(), s.parval.len()),
            (7, 12, 30),
            "{}",
            s.k
        );
        assert_eq!(s.itrim, -1, "{}", s.k);
        let count = |m: &str| s.messages.iter().filter(|l| l.contains(m)).count();
        assert_eq!(count("setting new turn radius"), 1, "{}", s.k);
        assert_eq!(count("setting new load factor"), 1, "{}", s.k);
        velocity += count("setting new velocity");
        cl += count("setting new CL");
        from_constraint += count("Setting trim CL from current CL constraint");
    }
    assert_eq!((velocity, cl, from_constraint), (29, 10, 10));
}
