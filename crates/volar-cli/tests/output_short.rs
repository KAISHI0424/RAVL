//! T1521: `-o` is `--output` for every command that writes a listing to
//! a file: `volar solve`, `derivs`, `hinge`, `trim`, `shear` and `run`
//! (as `loads`, `grid`, `stl` and `polars` already had it). Each writes
//! the same file with `-o FILE` as with `--output FILE`, nothing on
//! stdout, and refuses an existing file without `--force` either way.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::runs_dir;

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn short_and_long_output_write_the_same_file() {
    let d = std::env::temp_dir().join(format!("volar-output-short-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in ["vanilla.avl", "vanilla.run"] {
        std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
    }
    for (cmd, file) in [
        ("solve", "vanilla.avl"),
        ("derivs", "vanilla.avl"),
        ("hinge", "vanilla.avl"),
        ("trim", "vanilla.avl"),
        ("shear", "vanilla.avl"),
        ("run", "vanilla.run"),
    ] {
        let (short, long) = (format!("{cmd}-short.txt"), format!("{cmd}-long.txt"));
        let a = volar(&d, &[cmd, file, "-o", &short]);
        assert_eq!(
            a.status.code(),
            Some(0),
            "{cmd}: {}",
            String::from_utf8_lossy(&a.stderr)
        );
        assert!(a.stdout.is_empty(), "{cmd}");
        let b = volar(&d, &[cmd, file, "--output", &long]);
        assert_eq!(b.status.code(), Some(0), "{cmd}");
        let (x, y) = (
            std::fs::read(d.join(&short)).unwrap(),
            std::fs::read(d.join(&long)).unwrap(),
        );
        assert!(!x.is_empty(), "{cmd}");
        assert_eq!(x, y, "{cmd}");
        // The file now exists: refused without --force, as with --output.
        let again = volar(&d, &[cmd, file, "-o", &short]);
        assert_eq!(again.status.code(), Some(1), "{cmd}");
        let forced = volar(&d, &[cmd, file, "-o", &short, "--force"]);
        assert_eq!(forced.status.code(), Some(0), "{cmd}");
    }
    let _ = std::fs::remove_dir_all(&d);
}
