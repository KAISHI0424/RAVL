//! T066: `parse_geom` reads every `reference/outputs/<case>/geom.txt`, and
//! writing what it read back in the dump's format (ES25.16E3) gives every
//! keyed row of every dump again, character for character: no field is
//! lost, misplaced or rounded (T302's DSGN, G and NG rows and T303's SS, FL and A rows included).

use proptest::prelude::*;
use volar_testdata::{GeomDump, outputs_dir, reference_geom, sample_cases};

/// A value as gfortran's ES25.16E3 prints it: 17 significant digits, a
/// three-digit exponent, right-aligned in 25 columns.
fn es(v: f64) -> String {
    let s = if v == 0.0 {
        format!(
            "{}0.0000000000000000E+000",
            if v.is_sign_negative() { "-" } else { "" }
        )
    } else {
        let t = format!("{v:.16e}");
        let (m, e) = t.split_once('e').unwrap();
        let e: i32 = e.parse().unwrap();
        format!("{m}E{}{:03}", if e < 0 { '-' } else { '+' }, e.abs())
    };
    format!("{s:>25}")
}

fn es_all(vs: &[f64]) -> String {
    vs.iter().map(|v| es(*v)).collect()
}

fn tf(b: bool) -> char {
    if b { 'T' } else { 'F' }
}

/// The keyed rows of a dump, written back from the parsed values.
fn write_rows(d: &GeomDump) -> Vec<String> {
    let mut out = Vec::new();
    for (k, c) in d.controls.iter().enumerate() {
        out.push(format!("CTRL {} {c}", k + 1));
    }
    for (k, g) in d.design_names.iter().enumerate() {
        out.push(format!("DSGN {} {g}", k + 1));
    }
    for (k, s) in d.surfaces.iter().enumerate() {
        out.push(format!(
            "SURF {} {} {} {} {} {} {}",
            k + 1,
            s.imags,
            s.first_strip,
            s.strips,
            s.first_vortex,
            s.chordwise,
            s.name
        ));
        out.push(format!("SS {}{}", k + 1, es_all(&[s.area, s.mean_chord])));
        out.push(format!(
            "FL {} {} {} {} {}",
            k + 1,
            s.component,
            tf(s.flags[0]),
            tf(s.flags[1]),
            tf(s.flags[2])
        ));
    }
    for (k, s) in d.strips.iter().enumerate() {
        let mut v = Vec::new();
        v.extend(s.rle1);
        v.extend(s.rle2);
        v.extend(s.rle);
        v.extend([
            s.chord1, s.chord2, s.chord, s.width, s.ainc1, s.ainc2, s.ainc,
        ]);
        out.push(format!(
            "STRIP {} {} {} {}{}",
            k + 1,
            s.surface,
            s.first_vortex,
            s.vortices,
            es_all(&v)
        ));
        let mut a = s.ess.to_vec();
        a.extend(s.ens);
        a.extend(s.sref);
        out.push(format!(
            "A {} {} {}{}",
            k + 1,
            s.first_vortex,
            s.vortices,
            es_all(&a)
        ));
        if s.ainc_g.iter().any(|g| *g != 0.0) {
            out.push(format!("G {}{}", k + 1, es_all(&s.ainc_g)));
        }
    }
    for (k, x) in d.vortices.iter().enumerate() {
        let i = k + 1;
        let mut v = Vec::new();
        for p in [x.rv1, x.rv2, x.rv, x.rc, x.rs] {
            v.extend(p);
        }
        v.extend([x.dxv, x.chordv, x.slopec, x.slopev]);
        out.push(format!(
            "VORT {i} {} {} {}{}",
            x.component,
            tf(x.enforce_normal),
            tf(x.sees_freestream),
            es_all(&v)
        ));
        out.push(format!("NORM {i}{}{}", es_all(&x.enc), es_all(&x.env)));
        for g in d.gains.iter().filter(|g| g.vortex == i) {
            out.push(format!(
                "GAIN {i} {}{}{}{}",
                g.control,
                es(g.dcontrol),
                es_all(&g.enc_d),
                es_all(&g.env_d)
            ));
        }
        for g in d.design_gains.iter().filter(|g| g.vortex == i) {
            out.push(format!(
                "NG {i} {}{}{}",
                g.design,
                es_all(&g.enc_g),
                es_all(&g.env_g)
            ));
        }
    }
    for (k, b) in d.bodies.iter().enumerate() {
        out.push(format!(
            "BODY {} [{}] {} {}{}",
            k + 1,
            b.name,
            b.first_node,
            b.nodes,
            es_all(&[b.length, b.area, b.volume])
        ));
    }
    for (k, n) in d.nodes.iter().enumerate() {
        out.push(format!("NODE {}{}", k + 1, es_all(n)));
    }
    out
}

const KEYS: [&str; 15] = [
    "CTRL ", "SURF ", "STRIP ", "VORT ", "NORM ", "GAIN ", "BODY ", "NODE ", "FILE ", "DSGN ",
    "G ", "NG ", "SS ", "FL ", "A ",
];

#[test]
fn every_dump_reads_and_writes_back_exactly() {
    let cases = sample_cases();
    let mut dumps = 0;
    for case in &cases {
        if !outputs_dir().join(case).join("geom.txt").is_file() {
            continue;
        }
        dumps += 1;
        let d = reference_geom(case).unwrap_or_else(|e| panic!("{e}"));
        assert!(!d.error, "{case}");
        let bytes = std::fs::read(outputs_dir().join(case).join("geom.txt")).unwrap();
        let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
        let original: Vec<&str> = text
            .lines()
            .filter(|l| KEYS.iter().any(|k| l.starts_with(k)) && !l.starts_with("FILE "))
            .collect();
        let written = write_rows(&d);
        assert_eq!(written.len(), original.len(), "{case}");
        for (w, o) in written.iter().zip(&original) {
            assert_eq!(w, o, "{case}");
        }
        // The messages are the other lines, comments left out.
        let messages = text
            .lines()
            .filter(|l| !l.starts_with('#') && !KEYS.iter().any(|k| l.starts_with(k)))
            .count();
        assert_eq!(d.messages.len(), messages, "{case}");
    }
    assert_eq!(dumps, 55);
}

#[test]
fn vanilla_and_b737_load() {
    let v = reference_geom("vanilla").unwrap();
    assert_eq!(
        (
            v.surfaces.len(),
            v.strips.len(),
            v.vortices.len(),
            v.bodies.len()
        ),
        (5, 41, 294, 0)
    );
    assert_eq!(v.controls, ["flap", "aileron", "elevator", "rudder"]);
    assert_eq!(v.designs, 0);
    let b = reference_geom("b737").unwrap();
    assert_eq!(
        (
            b.surfaces.len(),
            b.strips.len(),
            b.vortices.len(),
            b.bodies.len()
        ),
        (11, 137, 1505, 0)
    );
    assert_eq!(
        b.controls,
        ["slat", "flap", "aileron", "elevator", "rudder"]
    );
    // Ranges chain: each strip's vortices follow the previous strip's.
    for d in [&v, &b] {
        let mut next = 1;
        for s in &d.strips {
            assert_eq!(s.first_vortex, next);
            next += s.vortices;
        }
        assert_eq!(next - 1, d.vortices.len());
        assert!(
            d.gains
                .iter()
                .all(|g| d.gain(g.vortex, g.control) == Some(g))
        );
    }
    let s = reference_geom("supra").unwrap();
    assert_eq!((s.bodies.len(), s.nodes.len(), s.designs), (1, 28, 1));
    assert!(reference_geom("no-such-sample").is_err());
}

proptest! {
    /// Any finite value written the dump's way reads back bit for bit.
    #[test]
    fn es_values_read_back_exactly(bits in any::<u64>()) {
        let v = f64::from_bits(bits);
        prop_assume!(v.is_finite() && (v == 0.0 || (1e-99..1e99).contains(&v.abs())));
        let row = format!("NODE 1{}{}{}{}", es(v), es(-v), es(v), es(0.0));
        let text = format!("FILE 0 0 0 0 0 1 0 0\n{row}\n");
        let d = volar_testdata::parse_geom(&text).unwrap();
        prop_assert_eq!(d.nodes[0][0].to_bits(), v.to_bits());
        prop_assert_eq!(d.nodes[0][1].to_bits(), (-v).to_bits());
        prop_assert_eq!(write_rows(&d), vec![row]);
    }
}
