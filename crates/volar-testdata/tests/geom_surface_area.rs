//! T819: the surface rows of the geometry dumps (T303's `SS` rows) agree
//! with their strips, as MAKESURF computes them (amake.f, label 200): a
//! surface's area `SSURF` is the sum of its strips' `WSTRIP * CHORD` in
//! strip order, and its mean chord `CAVESURF` that sum over the sum of the
//! widths (0 when the widths sum to 0). An image surface (SDUPL) copies its
//! parent's numbers, which its mirrored strips give again. The arithmetic
//! has no library call, so the check is bit for bit on every platform,
//! stricter than the 1e-12 the task asks for.

use volar_testdata::{outputs_dir, parse_geom, reference_geom};

/// MAKESURF's sums for the strips `first..first + count` (1-based first).
fn sums(d: &volar_testdata::GeomDump, first: usize, count: usize) -> (f64, f64) {
    let (mut sum, mut wtot) = (0.0, 0.0);
    for s in &d.strips[first - 1..first - 1 + count] {
        sum += s.width * s.chord;
        wtot += s.width;
    }
    (sum, if wtot == 0.0 { 0.0 } else { sum / wtot })
}

#[test]
fn surface_areas_and_mean_chords_follow_the_strips() {
    let mut cases: Vec<String> = std::fs::read_dir(outputs_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("geom.txt").is_file())
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    cases.sort();
    let (mut surfaces, mut images) = (0, 0);
    for case in &cases {
        let d = reference_geom(case).unwrap();
        for (n, s) in d.surfaces.iter().enumerate() {
            let (area, chord) = sums(&d, s.first_strip, s.strips);
            let what = format!("{case}: surface {}", n + 1);
            assert_eq!(
                s.area.to_bits(),
                area.to_bits(),
                "{what}: SSURF {:e} vs {area:e}",
                s.area
            );
            assert_eq!(
                s.mean_chord.to_bits(),
                chord.to_bits(),
                "{what}: CAVESURF {:e} vs {chord:e}",
                s.mean_chord
            );
            surfaces += 1;
            images += usize::from(s.imags == -1);
        }
    }
    assert_eq!((cases.len(), surfaces, images), (55, 203, 82));
}

/// One changed digit in an SS row fails the check (the 16th significant
/// digit: a 17th-digit change can round to the same double).
#[test]
fn a_changed_digit_fails() {
    let path = outputs_dir().join("vanilla/geom.txt");
    let text = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let line = text.lines().find(|l| l.starts_with("SS 1 ")).unwrap();
    let field = line.split_whitespace().nth(2).unwrap();
    let k = field.find('E').unwrap() - 2;
    let digit = field.as_bytes()[k];
    let mut changed = field.to_string().into_bytes();
    changed[k] = if digit == b'9' { b'8' } else { digit + 1 };
    let changed = String::from_utf8(changed).unwrap();
    let new_line = line.replacen(field, &changed, 1);
    let d = parse_geom(&text.replacen(line, &new_line, 1)).unwrap();
    let s = &d.surfaces[0];
    let (area, _) = sums(&d, s.first_strip, s.strips);
    assert_ne!(s.area.to_bits(), area.to_bits());
}
