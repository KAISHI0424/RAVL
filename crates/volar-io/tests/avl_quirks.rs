//! T170: control and design variable lists of a test file, against what the
//! reference AVL itself lists for it.
//!
//! `tests/data/avl-quirks/controls.avl` declares controls with names of 15,
//! 16 and 20 characters twice each, a design name that is a prefix of an
//! earlier one, and a `CONTROL` line whose numbers run past column 120.
//! `controls.log` is AVL's screen output for it, made in that folder with
//!
//! ```text
//! printf 'LOAD controls.avl\nOPER\nX\nFT\n\n\nQUIT\n' | reference/build/avl-3.52/bin/avl > controls.log
//! ```
//!
//! (with the path to the AVL binary adjusted). The `FT` listing names every
//! control and design variable in full, in AVL's order.

use volar_io::avl::parse_avl;
use volar_testdata::workspace_root;

fn read(name: &str) -> String {
    std::fs::read_to_string(workspace_root().join("tests/data/avl-quirks").join(name))
        .unwrap()
        .replace("\r\n", "\n")
}

/// The control and design names of AVL's `FT` listing: the two blocks of
/// `   name            =   value` lines after the Trefftz-plane lines.
fn avl_variables(log: &str) -> (Vec<String>, Vec<String>) {
    let lines: Vec<&str> = log.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.trim_end().ends_with("| Plane"))
        .unwrap()
        + 2;
    let mut blocks = vec![Vec::new(), Vec::new()];
    let mut b = 0;
    for l in &lines[start..] {
        if l.trim().is_empty() {
            b += 1;
            continue;
        }
        if l.starts_with(" ---") {
            break;
        }
        blocks[b].push(l[3..19].trim_end().to_string());
    }
    let designs = blocks.pop().unwrap();
    (blocks.pop().unwrap(), designs)
}

#[test]
fn control_and_design_lists_match_avl() {
    let log = read("controls.log");
    let (controls, designs) = avl_variables(&log);
    assert!(log.contains("    7 Control variables\n    3 Design parameters"));
    assert_eq!(controls.len(), 7);
    assert_eq!(designs.len(), 3);

    let f = parse_avl(&read("controls.avl")).unwrap();
    assert_eq!(f.control_names(), controls);
    assert_eq!(f.design_names(), designs);
}

#[test]
fn numbers_past_column_120_of_a_control_line_are_not_read() {
    let f = parse_avl(&read("controls.avl")).unwrap();
    let c = &f.surfaces[0].sections[2].controls[0];
    assert_eq!(c.name, "aileron");
    // "2.0 0.6" end before column 120; "0 1 0 -1" are past it.
    assert_eq!(
        (c.gain, c.x_hinge, c.hinge_axis, c.sgn_dup),
        (2.0, 0.6, [0.0; 3], 1.0)
    );
}
