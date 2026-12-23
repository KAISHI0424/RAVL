//! T260: the names SDUPL gives `YDUPLICATE` image surfaces. Every image
//! surface the probe `strips_input` prints (95 on the samples and scenario
//! files, `SURF n -1 ...` lines) is named `image_surface_name` of the
//! surface printed before it; and on the `image-names` scenario files (names
//! that fit, lose part or all of the suffix, inner and trailing blanks, a
//! Latin-1 and a UTF-8 name) the name equals, byte for byte, what the
//! reference AVL printed in its "Building duplicate image-surface" line.

use volar_geom::input::load_avl_bytes;
use volar_geom::strips::image_surface_name;
use volar_testdata::{probe_text, workspace_root};

/// The name on a probe `SURF` line: the text after the fifth field, as
/// printed (inner blanks kept).
fn surf_name(line: &str) -> (i32, &str) {
    let mut rest = line;
    let mut fields = Vec::new();
    for _ in 0..5 {
        rest = rest.trim_start_matches(' ');
        let end = rest.find(' ').unwrap_or(rest.len());
        fields.push(&rest[..end]);
        rest = &rest[end..];
    }
    (
        fields[2].parse().unwrap(),
        rest.strip_prefix(' ').unwrap_or(rest),
    )
}

#[test]
fn every_probe_image_name_matches_avl() {
    let text = probe_text("strips_input").unwrap();
    let (mut images, mut previous) = (0, None);
    for line in text.lines().filter(|l| l.starts_with("SURF ")) {
        let (imags, name) = surf_name(line);
        if imags == 1 {
            previous = Some(name);
        } else {
            assert_eq!(imags, -1, "{line}");
            let real = previous.take().expect("an image follows its surface");
            assert_eq!(image_surface_name(real, false), name, "{line}");
            images += 1;
        }
    }
    assert_eq!(images, 95);
}

#[test]
fn image_names_cut_like_avl() {
    let dir = workspace_root().join("tests/data/avl-quirks/image-names");
    let log =
        std::fs::read_to_string(workspace_root().join("tests/data/avl-quirks/image-names.txt"))
            .unwrap()
            .replace("\r\n", "\n");
    let mut checked = Vec::new();
    for line in log.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split(' ').collect();
        if f[1] != "image-hex" {
            continue;
        }
        let want: Vec<u8> = (0..f[2].len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&f[2][i..i + 2], 16).unwrap())
            .collect();
        let bytes = std::fs::read(dir.join(format!("{}.avl", f[0]))).unwrap();
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let file = load_avl_bytes(&bytes, &dir).unwrap();
        assert_eq!(file.surfaces.len(), 1, "{}", f[0]);
        let got = image_surface_name(&file.surfaces[0].name, latin1);
        // A Latin-1 file's characters are its bytes.
        let got: Vec<u8> = if latin1 {
            got.chars()
                .map(|c| u8::try_from(u32::from(c)).unwrap())
                .collect()
        } else {
            got.into_bytes()
        };
        assert_eq!(got, want, "{}", f[0]);
        checked.push((f[0].to_string(), latin1));
    }
    assert_eq!(checked.len(), 10);
    assert_eq!(
        checked.iter().filter(|c| c.1).count(),
        1,
        "one Latin-1 file"
    );
}

/// Hand-made names: the cut counts AVL's bytes, never splits a character,
/// and drops the blanks it leaves at the end.
#[test]
fn image_name_cut_rules() {
    let a = "A".repeat(33);
    assert_eq!(image_surface_name(&a, false), format!("{a} (YDUP)"));
    assert_eq!(
        image_surface_name(&format!("{a}B"), false),
        format!("{a}B (YDUP")
    );
    // 39 characters: the cut leaves " ", which goes.
    let b = "B".repeat(39);
    assert_eq!(image_surface_name(&b, false), b);
    // An empty name keeps the blank before the suffix (STITLE(NN)(1:0)).
    assert_eq!(image_surface_name("", false), " (YDUP)");
    // é is 2 bytes in UTF-8, 1 in a Latin-1 file.
    let e = format!("{}é", "C".repeat(32));
    assert_eq!(image_surface_name(&e, true), format!("{e} (YDUP)"));
    assert_eq!(image_surface_name(&e, false), format!("{e} (YDUP"));
    // A 2-byte character that would straddle byte 40 is dropped whole.
    let s = format!("{}é", "D".repeat(39));
    assert_eq!(image_surface_name(&s, false), "D".repeat(39));
    assert_eq!(image_surface_name(&s, true), s);
}
