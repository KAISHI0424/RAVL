//! STL writer and reader (task T126): exact text, exact file sizes, round
//! trips, and every error.

use proptest::prelude::*;
use volar_io::stl::{
    BINARY_HEADER_PREFIX, Solid, StlError, Triangle, read_ascii, read_binary, write_ascii,
    write_binary,
};

/// Unit cube [0,1]^3 as 12 outward triangles (counter-clockwise from outside).
fn cube() -> Vec<Triangle> {
    let p = |i: u8| {
        [
            f64::from(i & 1),
            f64::from((i >> 1) & 1),
            f64::from((i >> 2) & 1),
        ]
    };
    // Faces as corner indices (bit 0 = x, bit 1 = y, bit 2 = z), each quad
    // counter-clockwise from outside.
    let quads = [
        [0, 2, 3, 1], // z = 0, normal -z
        [4, 5, 7, 6], // z = 1, normal +z
        [0, 1, 5, 4], // y = 0, normal -y
        [2, 6, 7, 3], // y = 1, normal +y
        [0, 4, 6, 2], // x = 0, normal -x
        [1, 3, 7, 5], // x = 1, normal +x
    ];
    let mut tris = Vec::new();
    for [a, b, c, d] in quads {
        tris.push(Triangle::new(p(a), p(b), p(c)));
        tris.push(Triangle::new(p(a), p(c), p(d)));
    }
    tris
}

#[test]
fn ascii_text_of_one_triangle_is_exact() {
    let s = Solid::new(
        "wing",
        vec![Triangle::new(
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [0.0, -0.25, 1.5e-7],
        )],
    );
    let text = write_ascii(&[s]).unwrap();
    // Normal of (2,0,0) x (0,-0.25,1.5e-7) = (0, -3e-7, -0.5), scaled.
    let n = Triangle::new([0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, -0.25, 1.5e-7]).normal();
    assert_eq!(n[0], 0.0);
    assert!((n[1] + 6e-7).abs() < 1e-18 && (n[2] + 1.0).abs() < 1e-12);
    let expected = format!(
        "solid wing\n  facet normal 0e0 {:e} {:e}\n    outer loop\n      vertex 0e0 0e0 0e0\n      vertex 2e0 0e0 0e0\n      vertex 0e0 -2.5e-1 1.5e-7\n    endloop\n  endfacet\nendsolid wing\n",
        n[1], n[2]
    );
    assert_eq!(text, expected);
}

#[test]
fn cube_normals_point_outward() {
    let expected = [
        [0.0, 0.0, -1.0],
        [0.0, 0.0, 1.0],
        [0.0, -1.0, 0.0],
        [0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
    ];
    for (k, t) in cube().iter().enumerate() {
        assert_eq!(t.normal(), expected[k / 2], "triangle {k}");
    }
}

#[test]
fn ascii_cube_size_is_exact() {
    let text = write_ascii(&[Solid::new("box", cube())]).unwrap();
    // Per facet: "  facet normal " (15) + numbers + 2 blanks + "\n";
    // "    outer loop\n" (15); 3 x ("      vertex " (13) + 3 x 3 + 2 + 1 = 25);
    // "    endloop\n" (12); "  endfacet\n" (11).
    // Normal numbers: 3 x 3 chars, plus 1 for a "-1e0" (6 of 12 facets).
    let facet_plain = 15 + 9 + 2 + 1 + 15 + 3 * 25 + 12 + 11;
    let size = "solid box\n".len() + 12 * facet_plain + 6 + "endsolid box\n".len();
    assert_eq!(text.len(), size);
    assert_eq!(text.len(), 1709); // 10 + 12 * 140 + 6 + 13
    assert_eq!(text.lines().count(), 2 + 12 * 7);
}

#[test]
fn binary_cube_bytes_are_exact() {
    let bytes = write_binary(&Solid::new("box", cube())).unwrap();
    assert_eq!(bytes.len(), 84 + 50 * 12);
    let header = b"VOLAR binary STL: box";
    assert_eq!(&bytes[..header.len()], header);
    assert!(bytes[header.len()..80].iter().all(|&b| b == 0));
    assert_eq!(&bytes[80..84], &12u32.to_le_bytes());
    // First facet: normal (0,0,-1), corners (0,0,0), (0,1,0), (1,1,0), attr 0.
    let floats: [f32; 12] = [0., 0., -1., 0., 0., 0., 0., 1., 0., 1., 1., 0.];
    let mut want = Vec::new();
    for x in floats {
        want.extend_from_slice(&x.to_le_bytes());
    }
    want.extend_from_slice(&[0, 0]);
    assert_eq!(&bytes[84..134], &want[..]);
}

#[test]
fn empty_solids_and_files() {
    assert_eq!(write_ascii(&[]).unwrap(), "");
    assert_eq!(
        write_ascii(&[Solid::new("a", vec![])]).unwrap(),
        "solid a\nendsolid a\n"
    );
    let b = write_binary(&Solid::new("a", vec![])).unwrap();
    assert_eq!(b.len(), 84);
    let back = read_binary(&b).unwrap();
    assert!(back.facets.is_empty());
    assert_eq!(back.volar_name(), Some("a"));
}

#[test]
fn several_named_solids_round_trip() {
    let mut top = cube();
    let bottom = top.split_off(6);
    let solids = [Solid::new("upper", top), Solid::new("lower_2", bottom)];
    let text = write_ascii(&solids).unwrap();
    let back = read_ascii(&text).unwrap();
    assert_eq!(back.len(), 2);
    for (s, r) in solids.iter().zip(&back) {
        assert_eq!(r.name, s.name);
        assert_eq!(r.facets.len(), s.triangles.len());
        for (t, f) in s.triangles.iter().zip(&r.facets) {
            assert_eq!(f.triangle, *t);
            assert_eq!(f.normal, t.normal());
        }
    }
}

#[test]
fn long_name_is_cut_in_binary_header() {
    let name = "x".repeat(100);
    let b = write_binary(&Solid::new(name.clone(), vec![])).unwrap();
    let back = read_binary(&b).unwrap();
    let kept = 80 - BINARY_HEADER_PREFIX.len();
    assert_eq!(back.volar_name(), Some(&name[..kept]));
    // The full name is kept in ASCII.
    let text = write_ascii(&[Solid::new(name.clone(), vec![])]).unwrap();
    assert_eq!(read_ascii(&text).unwrap()[0].name, name);
}

#[test]
fn bad_names_are_refused() {
    for name in ["", "two words", "tab\there", "line\n", "flügel", "nul\0"] {
        let s = Solid::new(name, vec![]);
        let want = StlError::BadName(name.to_string());
        assert_eq!(write_ascii(std::slice::from_ref(&s)), Err(want.clone()));
        assert_eq!(write_binary(&s), Err(want));
    }
    assert_eq!(
        StlError::BadName("two words".into()).to_string(),
        "bad STL solid name \"two words\": use printable ASCII without blanks"
    );
}

#[test]
fn non_finite_vertices_are_refused() {
    let ok = [1.0, 2.0, 3.0];
    for (bad, f32_only) in [
        (f64::NAN, false),
        (f64::INFINITY, false),
        (f64::NEG_INFINITY, false),
        (1e39, true),
        (-f64::MAX, true),
    ] {
        let t = Triangle::new(ok, ok, [1.0, bad, 3.0]);
        let s = Solid::new("w", vec![Triangle::new(ok, ok, ok), t]);
        let want = StlError::NotFinite {
            solid: "w".into(),
            triangle: 1,
            vertex: 2,
            axis: 1,
        };
        assert_eq!(write_binary(&s), Err(want.clone()), "{bad}");
        if f32_only {
            assert!(write_ascii(std::slice::from_ref(&s)).is_ok(), "{bad}");
        } else {
            assert_eq!(write_ascii(std::slice::from_ref(&s)), Err(want), "{bad}");
        }
    }
    assert_eq!(
        StlError::NotFinite {
            solid: "w".into(),
            triangle: 1,
            vertex: 2,
            axis: 1
        }
        .to_string(),
        "solid w: triangle 1 vertex 2 y is not a finite number"
    );
}

#[test]
fn binary_length_errors() {
    assert_eq!(
        read_binary(&[0u8; 83]),
        Err(StlError::BadLength { len: 83, count: 0 })
    );
    let mut b = write_binary(&Solid::new("box", cube())).unwrap();
    b.pop();
    let e = read_binary(&b).unwrap_err();
    assert_eq!(
        e,
        StlError::BadLength {
            len: 683,
            count: 12
        }
    );
    assert_eq!(
        e.to_string(),
        "binary STL is 683 bytes, but 12 triangles need 684 bytes"
    );
    b.extend_from_slice(&[0, 0]);
    assert_eq!(
        read_binary(&b),
        Err(StlError::BadLength {
            len: 685,
            count: 12
        })
    );
}

#[test]
fn ascii_syntax_errors_name_the_line() {
    let good = write_ascii(&[Solid::new("w", cube()[..1].to_vec())]).unwrap();
    let cases: [(&str, &str, usize, &str); 6] = [
        ("solid w", "solidus w", 1, "`solid`"),
        ("outer loop", "outer", 4, "`loop`"), // the line of the token found instead
        ("vertex 1e0", "vertex one", 6, "a number"),
        ("endloop", "endlop", 7, "`endloop`"),
        ("endsolid w", "endsolid v", 9, "`endsolid w`"),
        ("endsolid w", "end", 9, "`facet` or `endsolid`"),
    ];
    for (from, to, line, expected) in cases {
        assert!(good.contains(from), "{from}");
        let bad = good.replacen(from, to, 1);
        assert_eq!(
            read_ascii(&bad),
            Err(StlError::Syntax {
                line,
                expected: expected.into()
            }),
            "{to}"
        );
    }
    // Text cut short reports the last line.
    let cut: String = good.lines().take(4).collect::<Vec<_>>().join("\n");
    assert_eq!(
        read_ascii(&cut),
        Err(StlError::Syntax {
            line: 4,
            expected: "`vertex`".into()
        })
    );
    assert_eq!(
        read_ascii(""),
        Err(StlError::Syntax {
            line: 1,
            expected: "`solid`".into()
        })
    );
    assert_eq!(
        StlError::Syntax {
            line: 3,
            expected: "`loop`".into()
        }
        .to_string(),
        "STL line 3: expected `loop`"
    );
}

#[test]
fn reader_takes_other_writers_layout() {
    // Unnamed solid, CRLF, tabs, other number styles.
    let text = "solid\r\nfacet normal 0 0 1\r\n\touter loop\r\nvertex 0 0 0\r\nvertex 1.0 0 0\r\nvertex 0 1E+00 0\r\nendloop\r\nendfacet\r\nendsolid\r\n";
    let r = read_ascii(text).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].name, "");
    assert_eq!(r[0].facets[0].normal, [0.0, 0.0, 1.0]);
    assert_eq!(r[0].facets[0].triangle.vertices[2], [0.0, 1.0, 0.0]);
}

/// Any finite f64.
fn finite() -> impl Strategy<Value = f64> + Clone {
    use proptest::num::f64::{NEGATIVE, NORMAL, POSITIVE, SUBNORMAL, ZERO};
    POSITIVE | NEGATIVE | NORMAL | SUBNORMAL | ZERO
}

/// Any finite f32, widened.
fn finite32() -> impl Strategy<Value = f64> + Clone {
    use proptest::num::f32::{NEGATIVE, NORMAL, POSITIVE, SUBNORMAL, ZERO};
    (POSITIVE | NEGATIVE | NORMAL | SUBNORMAL | ZERO).prop_map(f64::from)
}

fn triangles(coord: impl Strategy<Value = f64> + Clone) -> impl Strategy<Value = Vec<Triangle>> {
    let p = [coord.clone(), coord.clone(), coord];
    prop::collection::vec(
        [p.clone(), p.clone(), p].prop_map(|[a, b, c]| Triangle::new(a, b, c)),
        0..20,
    )
}

fn name() -> impl Strategy<Value = String> {
    "[!-~]{1,90}"
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn ascii_round_trip_is_bit_exact(n in name(), tris in triangles(finite())) {
        let s = Solid::new(n, tris);
        let text = write_ascii(std::slice::from_ref(&s)).unwrap();
        let back = read_ascii(&text).unwrap();
        prop_assert_eq!(back.len(), 1);
        prop_assert_eq!(&back[0].name, &s.name);
        prop_assert_eq!(back[0].facets.len(), s.triangles.len());
        for (t, f) in s.triangles.iter().zip(&back[0].facets) {
            for k in 0..3 {
                for a in 0..3 {
                    prop_assert_eq!(f.triangle.vertices[k][a].to_bits(), t.vertices[k][a].to_bits());
                }
                prop_assert_eq!(f.normal[k].to_bits(), t.normal()[k].to_bits());
            }
        }
        prop_assert_eq!(text.lines().count(), 2 + 7 * s.triangles.len());
    }

    #[test]
    fn binary_round_trip_and_size(n in name(), tris in triangles(finite32())) {
        let s = Solid::new(n, tris);
        let bytes = write_binary(&s).unwrap();
        prop_assert_eq!(bytes.len(), 84 + 50 * s.triangles.len());
        let back = read_binary(&bytes).unwrap();
        let kept = s.name.len().min(80 - BINARY_HEADER_PREFIX.len());
        prop_assert_eq!(back.volar_name(), Some(&s.name[..kept]));
        prop_assert!(back.attributes.iter().all(|&a| a == 0));
        for (t, f) in s.triangles.iter().zip(&back.facets) {
            for k in 0..3 {
                for a in 0..3 {
                    prop_assert_eq!(f.triangle.vertices[k][a].to_bits(), t.vertices[k][a].to_bits());
                }
                prop_assert_eq!(f.normal[k], f64::from(t.normal()[k] as f32));
            }
        }
    }

    #[test]
    fn unit_normal_or_zero(tris in triangles(-1e6f64..1e6)) {
        for t in tris {
            let n = t.normal();
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            prop_assert!(len == 0.0 || (len - 1.0).abs() < 1e-14);
        }
    }

    #[test]
    fn reversing_a_triangle_flips_its_normal(tris in triangles(-1e3f64..1e3)) {
        for t in tris {
            let [a, b, c] = t.vertices;
            let r = Triangle::new(a, c, b).normal();
            let n = t.normal();
            for k in 0..3 {
                prop_assert!((r[k] + n[k]).abs() < 1e-9, "{:?} {:?}", n, r);
            }
        }
    }
}
