//! T1082: a trimmed run case with the case's section polars. A temp
//! wing-tail case whose run case trims CL 0.5 with alpha and Cm 0 with the
//! elevator: `trim_case_with_polars` equals the pieces by hand bit for
//! bit and meets both constraints to 1e-10; without the side file it is
//! `exec` of the run case bit for bit; a non-ISA density gives its message
//! exactly.

use ravl_aero::exec::{
    AxisOptions, OperatingPoint, Prepared, TRIM_ITERATIONS, TrimOptions, case_constraints,
    constraint_residuals, exec, exec_with_polars, references,
};
use ravl_aero::polar::{
    case_polars, polar_drag, polar_moment, strip_reynolds_for_case, strip_weights,
    trim_case_with_polars,
};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::case::{Case, RunFile, load};

const AVL: &str = "Plane\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.3 0.0 0.0\n0.0\n\
                   SURFACE\nWing\n6 1.0 12 1.0\nYDUPLICATE\n0.0\nANGLE\n2.0\n\
                   SECTION\n0 0 0 1 0\nSECTION\n0.1 4 0 0.8 0\n\
                   SURFACE\nTail\n4 1.0 6 1.0\nYDUPLICATE\n0.0\n\
                   SECTION\n3.5 0 0.2 0.6 0\nCONTROL\nelevator 1.0 0.0 0 0 0 1\n\
                   SECTION\n3.6 1.2 0.2 0.5 0\nCONTROL\nelevator 1.0 0.0 0 0 0 1\n";
const CSV: &str = "re,mach,alpha,cl,cd,cm\n\
                   2e5,0,-4,-0.3,0.016,-0.04\n2e5,0,8,0.9,0.024,-0.07\n\
                   2e6,0,-4,-0.32,0.008,-0.045\n2e6,0,8,0.95,0.012,-0.075\n";
const MASS: &str = "Lunit = 0.5 m\nMunit = 1.0 kg\nTunit = 1.0 s\n\
                    g = 9.81\nrho = 1.225\n\
                    1.0 0.3 0.0 0.0 0.0 0.0 0.0\n";

fn run_file(rho: f64) -> String {
    format!(
        "\n ---------------------------------------------\n Run case  1:  trimmed\n\n\
         alpha        ->  CL          =   0.50000\n beta         ->  beta        =   0.00000\n\
         pb/2V        ->  pb/2V       =   0.00000\n qc/2V        ->  qc/2V       =   0.00000\n\
         rb/2V        ->  rb/2V       =   0.00000\n elevator     ->  Cm pitchmom =   0.00000\n\n\
         velocity  =   40.0000     Lunit/Tunit\n density   =   {rho}     Munit/Lunit^3\n\
         X_cg      =  0.300000     Lunit\n"
    )
}

fn folder(test: &str, rho: f64, side: bool) -> Case {
    let d = std::env::temp_dir().join(format!(
        "ravl-case-polar-trim-{}-{test}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("plane.avl"), AVL).unwrap();
    std::fs::write(d.join("plane.mass"), MASS).unwrap();
    std::fs::write(d.join("plane.run"), run_file(rho)).unwrap();
    std::fs::write(d.join("polar.csv"), CSV).unwrap();
    if side {
        std::fs::write(
            d.join("plane.polars"),
            "Wing, 1, polar.csv\nWing, 2, polar.csv\nTail, 1, polar.csv\nTail, 2, polar.csv\n",
        )
        .unwrap();
    }
    load(&d.join("plane.avl")).unwrap()
}

fn setup(case: &Case) -> (Mesh, Prepared) {
    let dir = case.avl_path.parent().unwrap();
    let mesh = Mesh::from_avl(&case.avl, dir, false).unwrap();
    let x = [0.3, 0.0, 0.0];
    let p = Prepared::new(&case.avl, &mesh, 0.0, x, x).unwrap();
    (mesh, p)
}

fn fresh(mesh: &Mesh) -> OperatingPoint {
    OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0; mesh.n_controls],
        mach: 0.0,
        xyz_ref: [0.3, 0.0, 0.0],
        cdref: 0.0,
    }
}

#[test]
fn one_call_equals_the_pieces() {
    let case = folder("pieces", 1.225, true);
    let (mesh, p) = setup(&case);
    let (axes, opts) = (AxisOptions::default(), TrimOptions::default());
    let got = trim_case_with_polars(&p, &case, &mesh, 0, axes, opts, &[], TRIM_ITERATIONS).unwrap();
    // By hand.
    let run = case_constraints(&case.run, &case.avl.header, 1, 0).unwrap();
    assert_eq!(run.icon[0], 6, "alpha drives CL");
    assert_eq!(run.icon[5], 9, "elevator drives Cm");
    let polars = case_polars(&case).unwrap().unwrap();
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("run file read");
    };
    let re = strip_reynolds_for_case(&mesh, &tables.parval[0], 0.5).unwrap();
    assert!(re.iter().all(|&r| r > 2e5 && r < 2e6), "{re:?}");
    let w = strip_weights(&case.avl).unwrap();
    let drag = polar_drag(&polars, &w, &re, 0.0);
    let moment = polar_moment(&polars, &w, &re, 0.0);
    let want = exec_with_polars(
        &p,
        &case.avl,
        &mesh,
        &run.icon,
        &run.conval,
        &fresh(&mesh),
        &[],
        TRIM_ITERATIONS,
        axes,
        opts,
        &drag,
        &moment,
    )
    .unwrap();
    assert_eq!(got, want);
    let refs = references(&case.avl.header);
    let res = constraint_residuals(
        &run.icon,
        &run.conval,
        &got.point,
        &got.solution.totals.loads,
        &refs,
        axes,
    )
    .unwrap();
    assert!(res.iter().all(|r| r.abs() < 1e-10), "{res:?}");
}

#[test]
fn no_side_file_is_exec() {
    let case = folder("plain", 1.225, false);
    let (mesh, p) = setup(&case);
    let axes = AxisOptions::default();
    let got = trim_case_with_polars(
        &p,
        &case,
        &mesh,
        0,
        axes,
        TrimOptions::default(),
        &[],
        TRIM_ITERATIONS,
    )
    .unwrap();
    let run = case_constraints(&case.run, &case.avl.header, 1, 0).unwrap();
    let want = exec(
        &case.avl,
        &mesh,
        &run.icon,
        &run.conval,
        &fresh(&mesh),
        &[],
        TRIM_ITERATIONS,
        axes,
        [0.3, 0.0, 0.0],
    )
    .unwrap();
    assert_eq!(got, want);
}

#[test]
fn non_isa_density_is_refused() {
    let case = folder("density", 0.05, true);
    let (mesh, p) = setup(&case);
    let err = trim_case_with_polars(
        &p,
        &case,
        &mesh,
        0,
        AxisOptions::default(),
        TrimOptions::default(),
        &[],
        TRIM_ITERATIONS,
    )
    .unwrap_err();
    assert_eq!(
        err.to_string(),
        "density 0.05 kg/m^3 is outside the ISA's 0.08803 to 1.47808 (20 km to -2 km)"
    );
}
