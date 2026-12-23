//! T288: a coordinate file's name is READBL's first 80 bytes, in UTF-8 too.

use volar_io::coords::read_coordinates;

proptest::proptest! {
    /// Any name line keeps the characters that fit in 80 bytes whole, and
    /// warns exactly when the cut falls inside a character, which it drops.
    #[test]
    fn names_keep_what_fits_in_80_bytes(name in "x[^\\r\\n]{0,90}") {
        let f = read_coordinates(&format!("{name}\n1 0\n0 0\n")).unwrap();
        let mut used = 0;
        let kept: String = name
            .chars()
            .take_while(|c| {
                used += c.len_utf8();
                used <= 80
            })
            .collect();
        let split = name.len() > kept.len() && kept.len() < 80;
        let want = if split { kept.as_str() } else { kept.trim_end_matches(' ') };
        proptest::prop_assert_eq!(f.name.as_deref(), Some(want));
        proptest::prop_assert_eq!(f.warnings.len(), usize::from(split));
        proptest::prop_assert_eq!(f.points.len(), 2);
    }
}
