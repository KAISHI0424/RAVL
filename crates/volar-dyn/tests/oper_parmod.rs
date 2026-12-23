//! T893: OPER's `M` command is the same `PARMOD`, called with OPER's
//! current run case (`IRUN`). A recorded OPER session on supra
//! (`tests/data/operparmod`, see its README) is replayed with `parmod`:
//! both `M` sessions' text equals AVL's byte for byte (the second one
//! lists the values the first set), and OPER's run-case header after the
//! first shows the run case and count PARMOD left.

use volar_dyn::parmod::{ParmodState, parmod, run_fraction};
use volar_io::case::{RunFile, load};
use volar_testdata::{runs_dir, workspace_root};

#[test]
fn supra_oper_session() {
    let dir = workspace_root().join("tests/data/operparmod");
    let keys = std::fs::read_to_string(dir.join("supra-oper.keys")).unwrap();
    let log = std::fs::read_to_string(dir.join("supra-oper.log")).unwrap();
    let case = load(&runs_dir().join("supra.avl")).unwrap();
    let RunFile::Read { mut tables, .. } = case.run else {
        panic!("supra has a .run file");
    };
    let units = volar_io::run::tables::UnitNames::from_mass(case.mass.as_ref().unwrap());
    let lines: Vec<&str> = keys.lines().collect();
    // oper, 3 (IRUN = 3), m ...
    assert_eq!(&lines[..3], ["oper", "3", "m"]);
    let (mut irun, mut irune) = (3, 0);
    let mut rest = lines[3..].iter().copied();
    let mut at = 0;
    for session in 0..2 {
        let (text, end) = {
            let mut st = ParmodState {
                tables: &mut tables,
                irun: &mut irun,
                irune: &mut irune,
            };
            let ire = *st.irun;
            parmod(&mut st, &units, ire, rest.by_ref())
        };
        assert_eq!(end, Ok(()), "session {session}");
        let start = at + log[at..].find("\n     Parameters of run case").unwrap();
        let got = &log[start..(start + text.len()).min(log.len())];
        if got != text {
            let k = got
                .bytes()
                .zip(text.bytes())
                .position(|(a, b)| a != b)
                .unwrap_or(got.len().min(text.len()));
            panic!(
                "session {session}: differs at byte {k}:\nAVL:  {:?}\nVOLAR: {:?}",
                &got[k.saturating_sub(200)..(k + 80).min(got.len())],
                &text[k.saturating_sub(200)..(k + 80).min(text.len())]
            );
        }
        at = start + text.len();
        if session == 0 {
            // OPER's header names IRUN and the run-case count PARMOD left.
            let title = tables.titles[irun - 1].as_deref().unwrap_or("");
            let header = format!(
                " Operation of run case {}:  {:<40}\n",
                run_fraction(irun, tables.nrun),
                title
            );
            let next = &log[at..];
            let k = next.find(" Operation of run case").unwrap();
            assert_eq!(&next[k..k + header.len()], header);
            assert_eq!((irun, tables.nrun), (3, 5));
            // The next M comes after OPER's prompt.
            assert_eq!(rest.next(), Some("m"));
        }
    }
    assert_eq!(rest.collect::<Vec<_>>(), ["", "", "quit"]);
    // `v 9` set case 3; `n oper case` named case 4 (the old case 5 after
    // `-` deleted the copy `+` made).
    assert_eq!(tables.parval[2][volar_dyn::sysmat::ip::VEE], 9.0);
    assert_eq!(
        tables.titles[3].as_deref().map(str::trim_end),
        Some("oper case")
    );
}
