//! Rewrite the committed plots of the theory pages (`docs/theory/*.svg`).

use std::fs;

use ravl_theory::plots::{cdcl_svg, cdcl_svg_path, sample_polars};

fn main() {
    let path = cdcl_svg_path();
    fs::write(&path, cdcl_svg(&sample_polars())).expect("write the plot");
    println!("wrote {}", path.display());
}
