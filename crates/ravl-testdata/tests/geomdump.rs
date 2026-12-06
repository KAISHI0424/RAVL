//! T183: the geometry dump (`tools/geomdump`) of `vanilla`, made by AVL's
//! own INPUT and ENCALC, is consistent with AVL's log and with the
//! `strips_input` probe (an independent run of AVL's INPUT): the same
//! counts, a surface table that covers every strip and vortex once, and
//! every strip value equal to the probe's, character for character.

use std::collections::BTreeMap;

use ravl_testdata::{outputs_dir, workspace_root};

fn read(path: &std::path::Path) -> String {
    std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

/// The dump's rows starting with `key`, split on blanks (the key dropped).
fn rows<'a>(text: &'a str, key: &str) -> Vec<Vec<&'a str>> {
    text.lines()
        .filter_map(|l| l.strip_prefix(key).and_then(|r| r.strip_prefix(' ')))
        .map(|r| r.split_whitespace().collect())
        .collect()
}

/// A count AVL's log prints after `LOAD`, such as `   41 Strips`.
fn log_count(log: &str, what: &str) -> usize {
    log.lines()
        .find_map(|l| l.trim().strip_suffix(what).map(str::trim))
        .unwrap_or_else(|| panic!("no '{what}' in the log"))
        .parse()
        .unwrap()
}

fn num(s: &str) -> usize {
    s.parse().unwrap()
}

#[test]
fn vanilla_dump_matches_avls_log_and_the_strips_probe() {
    let dump = read(&workspace_root().join("tests/data/geomdump/vanilla.txt"));
    let log = read(&outputs_dir().join("vanilla/avl.log"));

    // FILE <ERROR> <NSURF> <NSTRIP> <NVOR> <NBODY> <NLNODE>
    let file = rows(&dump, "FILE");
    assert_eq!(file.len(), 1);
    let f: Vec<usize> = file[0].iter().map(|s| num(s)).collect();
    let (error, nsurf, nstrip, nvor, nbody) = (f[0], f[1], f[2], f[3], f[4]);
    assert_eq!(error, 0);
    assert_eq!(nstrip, log_count(&log, "Strips"));
    assert_eq!(nvor, log_count(&log, "Vortices"));
    assert_eq!(nsurf, log_count(&log, "Solid surfaces"));
    assert_eq!(nbody, log_count(&log, "Bodies"));
    assert_eq!((nsurf, nstrip, nvor), (5, 41, 294));

    // SURF <n> <IMAGS> <JFRST> <NJ> <IFRST> <NK> <name>: contiguous ranges
    // covering every strip and vortex once.
    let surfs = rows(&dump, "SURF");
    assert_eq!(surfs.len(), nsurf);
    let (mut next_j, mut next_i) = (1, 1);
    let mut owner = BTreeMap::new();
    let mut nk_of = BTreeMap::new();
    for (k, s) in surfs.iter().enumerate() {
        let (n, imags, jfrst, nj, ifrst, nk) =
            (num(s[0]), s[1], num(s[2]), num(s[3]), num(s[4]), num(s[5]));
        assert_eq!(n, k + 1);
        assert!(imags == "1" || imags == "-1");
        assert_eq!((jfrst, ifrst), (next_j, next_i), "surface {n}");
        for j in jfrst..jfrst + nj {
            owner.insert(j, n);
            nk_of.insert(j, nk);
        }
        next_j += nj;
        next_i += nj * nk;
    }
    assert_eq!((next_j - 1, next_i - 1), (nstrip, nvor));

    // STRIP <j> <LSSURF> <IJFRST> <NVSTRP> and 16 values in ES25.16E3.
    let strips = rows(&dump, "STRIP");
    assert_eq!(strips.len(), nstrip);
    let mut next_i = 1;
    for (k, s) in strips.iter().enumerate() {
        let j = num(s[0]);
        assert_eq!(j, k + 1);
        assert_eq!(num(s[1]), owner[&j], "strip {j}");
        assert_eq!(num(s[2]), next_i, "strip {j}");
        assert_eq!(num(s[3]), nk_of[&j], "strip {j}");
        next_i += num(s[3]);
        assert_eq!(s.len(), 4 + 16, "strip {j}");
        for v in &s[4..] {
            // 17 significant digits: d.dddddddddddddddd E+ddd.
            let mantissa = v.trim_start_matches('-').split('E').next().unwrap();
            assert_eq!(mantissa.len(), 18, "strip {j}: {v}");
            assert!(v.parse::<f64>().unwrap().is_finite());
        }
    }

    // The strips probe ran AVL's INPUT on the same file: its J rows (RLE1,
    // RLE2, RLE) and K rows (CHORD1, CHORD2, CHORD, WSTRIP, TANLE, TANTE,
    // AINC1, AINC2, AINC) give the same text.
    let probe = read(&workspace_root().join("tests/data/probes/strips_input.txt"));
    let start = probe.find("TRY runs/vanilla.avl\n").unwrap();
    let block = &probe[start + 1..];
    let block = &block[..block.find("\nTRY ").unwrap_or(block.len())];
    let j_rows = rows(block, "J");
    let k_rows = rows(block, "K");
    assert_eq!((j_rows.len(), k_rows.len()), (nstrip, nstrip));
    for ((s, jr), kr) in strips.iter().zip(&j_rows).zip(&k_rows) {
        assert_eq!(s[0], jr[0]);
        assert_eq!(s[4..13], jr[1..10], "strip {} edges", s[0]);
        // CHORD1, CHORD2, CHORD, WSTRIP.
        assert_eq!(s[13..17], kr[1..5], "strip {} chords", s[0]);
        // AINC1, AINC2, AINC.
        assert_eq!(s[17..20], kr[7..10], "strip {} incidences", s[0]);
    }
}
