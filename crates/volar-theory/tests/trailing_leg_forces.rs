//! T471: can AVL's optional trailing-leg forces close the near-field
//! induced-drag gap of swept bound legs (T470)? No.
//!
//! AVL 3.52 has the switch: OPER's option menu `O`, item `T` toggles
//! `LTRFORCE` (`aoper.f` lines 1519 to 1525), off by default (`avl.f`
//! line 697). When on, `SFFORC` adds a Kutta-Joukowski force on the part
//! of each vortex's two trailing legs that lies on the surface, from the
//! leg's end at the bound vortex back to the trailing edge (`aero.f`
//! lines 608 to 690). But that leg segment is taken along x only
//! (`G = (x_leg, 0, 0)`) and the velocity is the free stream plus
//! rotation only ("this ignores the h.v. induced contribution", line
//! 652). With no rotation, `V × G` with `V = (cos α, 0, sin α)` and
//! `G = (g, 0, 0)` is `(0, g sin α, 0)`: a sideways force (the two legs point opposite
//! ways, so it cancels where they are equally long) that adds nothing to
//! lift or drag. The
//! missing near-field drag comes from the induced velocity along the
//! swept bound legs, which this option leaves out by construction.
//!
//! VOLAR has the option too (T991: `volar_aero::sfforc::ForceOptions`), off by
//! default as in AVL; this test pins the AVL code that the conclusion rests on, so a
//! change in a future AVL release shows up here.

use volar_testdata::workspace_root;

fn source(file: &str) -> String {
    std::fs::read_to_string(workspace_root().join("reference/avl-3.52/src").join(file))
        .unwrap()
        .replace("\r\n", "\n")
}

/// The 1-based number of the line holding `needle`, the first after
/// `after`.
fn line_of(src: &str, needle: &str, after: usize) -> usize {
    src.lines()
        .enumerate()
        .skip(after)
        .find(|(_, l)| l.contains(needle))
        .map(|(i, _)| i + 1)
        .unwrap_or_else(|| panic!("{needle} not found"))
}

#[test]
fn trailing_leg_option_is_off_by_default_and_toggled_by_o_t() {
    let avl = source("avl.f");
    assert_eq!(line_of(&avl, "LTRFORCE = .FALSE.", 0), 697);
    let oper = source("aoper.f");
    let t = line_of(&oper, "ELSEIF(ITEMC.EQ.'T   ') THEN", 1400);
    assert_eq!(t, 1519);
    assert_eq!(line_of(&oper, "LTRFORCE = .NOT.LTRFORCE", t), 1520);
}

#[test]
fn trailing_leg_force_uses_free_stream_along_x_only() {
    let aero = source("aero.f");
    let start = line_of(&aero, "IF(.NOT.LTRFORCE) GO TO 80", 0);
    assert_eq!(start, 609);
    let body: Vec<&str> = aero.lines().skip(start).take(80).collect();
    let block = body.join("\n");
    // Both legs: G along x only.
    assert_eq!(block.matches("G(2) = 0.").count(), 2, "{block}");
    assert_eq!(block.matches("G(3) = 0.").count(), 2, "{block}");
    // Velocity: free stream plus rotation, no induced velocity.
    for k in 1..=3 {
        assert!(block.contains(&format!("VEFF({k}) = VINF({k}) + VROT({k})")));
    }
    assert!(block.contains("this ignores the h.v. induced contribution"));
    assert!(block.contains("CALL CROSS (VEFF, G, F)"));
}

#[test]
fn free_stream_force_on_an_x_segment_has_no_lift_or_drag() {
    for k in 0..=40 {
        let alpha = (-20.0 + f64::from(k)).to_radians();
        let v = [alpha.cos(), 0.0, alpha.sin()];
        let g = [0.37, 0.0, 0.0];
        let f = [
            v[1] * g[2] - v[2] * g[1],
            v[2] * g[0] - v[0] * g[2],
            v[0] * g[1] - v[1] * g[0],
        ];
        // Stability-axis drag and lift directions.
        let drag = f[0] * alpha.cos() + f[2] * alpha.sin();
        let lift = -f[0] * alpha.sin() + f[2] * alpha.cos();
        assert_eq!(drag, 0.0, "{alpha}");
        assert_eq!(lift, 0.0, "{alpha}");
        assert!((f[1] - 0.37 * alpha.sin()).abs() < 1e-17);
    }
}
