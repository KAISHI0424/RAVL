//! T059: the `.run` writer (`RUNSAV`) and its round trip. For every sample
//! with a `.run` file and every `tests/data/run-bytes` scenario AVL reads,
//! the reference AVL 3.52 saved its run cases right after start-up (`OPER`,
//! `S`; `tests/data/runsav/run.sh`). Loading the same case in VOLAR
//! (`case::load`) and writing it gives AVL's file byte for byte. Reading a
//! written file back gives the same cases (values to `G14.6`'s 6 digits),
//! and writing those again gives the same bytes.

use volar_io::case::{RunFile, load};
use volar_io::run::names::RunNames;
use volar_io::run::read::{RunTables, read_run_bytes};
use volar_io::run::tables::UnitNames;
use volar_io::run::write::write_run;
use volar_testdata::workspace_root;

struct Loaded {
    tables: RunTables,
    latin1: bool,
    controls: Vec<Vec<u8>>,
    units: UnitNames,
}

fn loaded(folder: &str, name: &str) -> Loaded {
    let dir = match folder {
        "runs" => workspace_root().join("reference/avl-3.52/runs"),
        f => workspace_root().join("tests/data").join(f),
    };
    let case = load(&dir.join(format!("{name}.avl"))).unwrap();
    let RunFile::Read { tables, report } = case.run else {
        panic!("{name}: {:?}", case.run)
    };
    Loaded {
        tables,
        latin1: report.latin1,
        controls: case
            .avl
            .control_name_bytes()
            .iter()
            .map(|n| n.to_vec())
            .collect(),
        units: case
            .mass
            .as_ref()
            .map_or_else(UnitNames::default, UnitNames::from_mass),
    }
}

fn write(l: &Loaded, tables: &RunTables) -> Vec<u8> {
    let controls: Vec<&[u8]> = l.controls.iter().map(Vec::as_slice).collect();
    write_run(tables, &controls, &l.units, l.latin1)
}

fn read_back(l: &Loaded, bytes: &[u8]) -> RunTables {
    let controls: Vec<&[u8]> = l.controls.iter().map(Vec::as_slice).collect();
    let mut t = RunTables::zeroed(controls.len());
    let r = read_run_bytes(bytes, &RunNames::new(&controls), &mut t);
    assert_eq!(r.error, None);
    t
}

/// `a` and `b` agree to `G14.6`'s 6 significant digits.
fn six_digits(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 5e-6 * a.abs().max(b.abs())
}

#[test]
fn written_files_equal_avls_and_round_trip() {
    let dir = workspace_root().join("tests/data/runsav");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|n| n.strip_suffix(".run").map(str::to_string))
        .collect();
    names.sort();
    let (mut samples, mut cases, mut unset, mut long, mut split) = (0, 0, 0, 0usize, 0);
    for full in &names {
        let (folder, name) = full.split_once("__").unwrap();
        let l = loaded(folder, name);
        let want = std::fs::read(dir.join(format!("{full}.run"))).unwrap();
        // CR LF on a Windows checkout: AVL wrote LF.
        let mut want: Vec<u8> = want.into_iter().filter(|&b| b != b'\r').collect();
        // A UTF-8 title cut inside a character: AVL kept the character's
        // first bytes, VOLAR dropped them (T233), so its padding has blanks
        // there.
        if !l.latin1
            && let Err(e) = std::str::from_utf8(&want)
        {
            let at = e.valid_up_to();
            let len = want[at..].iter().take_while(|&&b| b >= 0x80).count();
            want[at..at + len].fill(b' ');
            assert!(std::str::from_utf8(&want).is_ok(), "{full}");
            split += 1;
        }
        let got = write(&l, &l.tables);
        assert!(
            got == want,
            "{full}:\n{}\nAVL:\n{}",
            String::from_utf8_lossy(&got),
            String::from_utf8_lossy(&want)
        );
        // Round trip.
        let back = read_back(&l, &got);
        assert_eq!(back.nrun, l.tables.nrun, "{full}");
        // RUNSAV writes two blanks after the colon, and RUNGET's 40-byte
        // title starts right after it: a title longer than 38 bytes comes
        // back cut to 38 (in AVL too).
        let cut: Vec<Option<String>> = l
            .tables
            .titles
            .iter()
            .enumerate()
            .map(|(ir, t)| {
                // An unset title is written as 40 zero bytes, which come
                // back as a title of 38.
                if t.is_none() && ir < l.tables.nrun {
                    return Some("\0".repeat(38));
                }
                t.as_ref().map(|t| {
                    let raw = if l.latin1 {
                        volar_io::text::latin1_bytes(t).unwrap()
                    } else {
                        t.as_bytes().to_vec()
                    };
                    let kept = &raw[..raw.len().min(38)];
                    let kept = &kept[..kept.iter().rposition(|&b| b != b' ').map_or(0, |e| e + 1)];
                    volar_io::run::lines::text_of(kept, l.latin1)
                })
            })
            .collect();
        long += usize::from(cut != l.tables.titles);
        assert_eq!(back.titles, cut, "{full}");
        assert_eq!(back.icon, l.tables.icon, "{full}");
        for ir in 0..l.tables.nrun {
            for (ic, (&a, &b)) in back.conval[ir].iter().zip(&l.tables.conval[ir]).enumerate() {
                let used = l.tables.icon[ir].contains(&(ic + 1));
                assert!(
                    !used || six_digits(a, b),
                    "{full} case {ir} CONVAL {ic}: {a} {b}"
                );
            }
            for (ip, (&a, &b)) in back.parval[ir].iter().zip(&l.tables.parval[ir]).enumerate() {
                assert!(six_digits(a, b), "{full} case {ir} PARVAL {ip}: {a} {b}");
            }
            unset += l.tables.icon[ir].iter().filter(|&&ic| ic == 0).count();
        }
        // The second round trip changes nothing.
        let again = write(&l, &back);
        assert_eq!(
            write(&l, &read_back(&l, &again)),
            again,
            "{full}: second write"
        );
        samples += usize::from(folder == "runs");
        cases += l.tables.nrun;
    }
    // 16 samples and 11 scenarios (r07 makes AVL use its defaults).
    assert_eq!((names.len(), samples), (27, 16));
    assert!(cases > 60, "{cases}");
    assert!(unset > 0, "a variable with no constraint line is covered");
    assert_eq!(
        long, 2,
        "titles a round trip changes (r02: over 38 bytes; r08: unset)"
    );
    assert_eq!(split, 2, "UTF-8 titles cut inside a character (r04, r05)");
}

mod props {
    use super::*;
    use proptest::prelude::*;
    use volar_io::run::tables::{ICTOT, IPTOT, IVTOT, Parameter};

    fn value() -> impl Strategy<Value = f64> {
        prop_oneof![
            Just(0.0),
            Just(-0.0),
            (-1e6..1e6f64),
            (-30i32..30, -9.99..9.99f64).prop_map(|(e, m)| m * 10f64.powi(e)),
        ]
    }

    proptest! {
        /// Any run cases (titles of up to 38 blanks-free-ended bytes, any
        /// constraint choice, any values) come back from a written file
        /// with the same titles and constraints and values to 6 digits; the
        /// second write is the first.
        #[test]
        fn round_trip(
            nrun in 1usize..5,
            titles in proptest::collection::vec("[ -~]{0,38}", 5),
            icon in proptest::collection::vec(
                proptest::collection::vec(1usize..=ICTOT + 2, IVTOT + 2), 5),
            conval in proptest::collection::vec(
                proptest::collection::vec(value(), ICTOT + 2), 5),
            parval in proptest::collection::vec(
                proptest::collection::vec(value(), IPTOT), 5),
        ) {
            let controls: Vec<&[u8]> = vec![b"flap", b"aileron"];
            let mut t = RunTables::zeroed(2);
            t.nrun = nrun;
            for ir in 0..nrun {
                t.titles[ir] = Some(titles[ir].trim_matches(' ').to_string());
                t.icon[ir] = icon[ir].clone();
                t.conval[ir] = conval[ir].clone();
                t.parval[ir].copy_from_slice(&parval[ir]);
            }
            let units = UnitNames::default();
            let w = write_run(&t, &controls, &units, false);
            let mut b = RunTables::zeroed(2);
            let r = read_run_bytes(&w, &RunNames::new(&controls), &mut b);
            prop_assert_eq!(r.error, None);
            prop_assert!(r.messages.is_empty(), "{:?}", r.messages);
            prop_assert_eq!(b.nrun, nrun);
            prop_assert_eq!(&b.titles, &t.titles);
            prop_assert_eq!(&b.icon, &t.icon);
            for ir in 0..nrun {
                for iv in 0..IVTOT + 2 {
                    let ic = t.icon[ir][iv] - 1;
                    prop_assert!(six_digits(b.conval[ir][ic], t.conval[ir][ic]));
                }
                // RUNGET reads `visc CL_u` and `visc CM_u` into `visc CL_a`
                // and `visc CM_a` (PARN keeps 8 bytes, T181): AVL's own
                // round trip moves those two values, and leaves the `_u`
                // parameters as they were before the read (zero here).
                let mut want = t.parval[ir];
                let i = |p: Parameter| p.index() - 1;
                want[i(Parameter::ViscClA)] = want[i(Parameter::ViscClU)];
                want[i(Parameter::ViscCmA)] = want[i(Parameter::ViscCmU)];
                want[i(Parameter::ViscClU)] = 0.0;
                want[i(Parameter::ViscCmU)] = 0.0;
                for (ip, (&got, &w)) in b.parval[ir].iter().zip(&want).enumerate() {
                    prop_assert!(six_digits(got, w), "{} {} {}", ip, got, w);
                }
            }
            // Two round trips empty the `_u` parameters (and copy them to
            // `_a` once); from then on the file is a fixed point.
            let cycle = |w: &[u8]| {
                let mut c = RunTables::zeroed(2);
                read_run_bytes(w, &RunNames::new(&controls), &mut c);
                write_run(&c, &controls, &units, false)
            };
            let w3 = cycle(&cycle(&w));
            prop_assert!(cycle(&w3) == w3, "not a fixed point:\n{}", String::from_utf8_lossy(&w3));
        }
    }
}
