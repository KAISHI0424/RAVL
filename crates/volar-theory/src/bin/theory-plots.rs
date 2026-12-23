//! Rewrite the committed plots of the theory pages (`docs/theory/*.svg`).

use std::fs;

use volar_theory::plots::{
    cdcl_svg, cdcl_svg_path, ground_rows, ground_svg, ground_svg_path, induced_rows, induced_svg,
    induced_svg_path, interference_rows, interference_svg, interference_svg_path, sample_polars,
    spacing_rows, spacing_svg, spacing_svg_path, strips_surface, strips_svg, strips_svg_path,
    wall_rows, wall_svg, wall_svg_path,
};

fn main() {
    for (path, svg) in [
        (cdcl_svg_path(), cdcl_svg(&sample_polars())),
        (spacing_svg_path(), spacing_svg(&spacing_rows())),
        (strips_svg_path(), strips_svg(&strips_surface())),
        (ground_svg_path(), ground_svg(&ground_rows())),
        (induced_svg_path(), induced_svg(&induced_rows())),
        (wall_svg_path(), wall_svg(&wall_rows())),
        (
            interference_svg_path(),
            interference_svg(&interference_rows()),
        ),
    ] {
        fs::write(&path, svg).expect("write the plot");
        println!("wrote {}", path.display());
    }
}
