//! T2826: the peak memory of one `exec::solve`, which holds no velocity
//! matrices. In a file of its own, since Linux counts the whole program and
//! memory freed before would hide the peak.

use volar_aero::OperatingPoint;
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_testdata::runs_dir;

/// The bytes in memory now and the most there were (`VmRSS`, `VmHWM`), or
/// `None` where there is no /proc.
fn in_memory() -> Option<[usize; 2]> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    let kb = |key: &str| {
        let line = text.lines().find_map(|l| l.strip_prefix(key))?;
        line.trim().strip_suffix(" kB")?.parse::<usize>().ok()
    };
    Some([kb("VmRSS:")? * 1024, kb("VmHWM:")? * 1024])
}

/// The bytes still held after `f`, the most held during it beyond those
/// before it (where Linux gives them), and its value.
fn measured<T>(f: impl FnOnce() -> T) -> (Option<[usize; 2]>, T) {
    // Starts the peak again from what is held now.
    let _ = std::fs::write("/proc/self/clear_refs", "5");
    let before = in_memory();
    let out = f();
    let held = before.zip(in_memory()).map(|([before, _], [now, peak])| {
        [now.saturating_sub(before), peak.saturating_sub(before)]
    });
    (held, out)
}

#[test]
fn one_solve_holds_no_velocity_matrices() {
    let path = runs_dir().join("b737.avl");
    let case = volar_io::case::load(&path).unwrap();
    let mesh = Mesh::from_avl(&case.avl, &runs_dir(), false).unwrap();
    let pairs = mesh.vortices.len().pow(2);
    let point = OperatingPoint {
        alpha: 0.05,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0; mesh.n_controls],
        mach: 0.0,
        xyz_ref: case.avl.header.xyz_ref,
        cdref: 0.0,
    };
    let deldes = vec![0.0; mesh.n_designs];
    let (held, one) = measured(|| volar_aero::exec::solve(&case.avl, &mesh, &point, &deldes));
    assert!(one.is_ok());
    eprintln!("one solve: {held:?}");
    // The AIC matrix (8 bytes per pair of vortices), its factors (16) and
    // the copy they are made in (8); the velocity matrices alone are 48.
    assert!(held.is_none_or(|[_, peak]| peak < 40 * pairs), "{held:?}");
}
