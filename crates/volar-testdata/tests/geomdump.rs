//! T183, T184, T299, T300: the geometry dumps (`tools/geomdump`,
//! `reference/outputs/<case>/geom.txt`) of every sample, made by AVL's own
//! INPUT and ENCALC, are
//! consistent with AVL's log and with the probes that ran AVL's INPUT on the
//! same files independently (`strips_input`, `vortex_input`, `encalc_input`,
//! `control_input`, `input_bodies`): the
//! same counts, a surface table that covers every strip and vortex once, and
//! every value the probes print equal to the dump's, character for
//! character.

use std::collections::{BTreeMap, BTreeSet};

use volar_testdata::{outputs_dir, workspace_root};

/// The text of a file; probe logs hold raw name bytes that may not be
/// UTF-8 (T274), so they are read as bytes.
fn read(path: &std::path::Path) -> String {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    String::from_utf8_lossy(&bytes).replace("\r\n", "\n")
}

/// The rows of `text` starting with `key`, split on blanks (the key dropped).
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

/// A value printed with ES25.16E3: 17 significant digits, finite.
fn assert_es(v: &str, what: &str) {
    let mantissa = v.trim_start_matches('-').split('E').next().unwrap();
    assert_eq!(mantissa.len(), 18, "{what}: {v}");
    assert_eq!(&mantissa[1..2], ".", "{what}: {v}");
    assert!(v.parse::<f64>().unwrap().is_finite(), "{what}: {v}");
}

fn is_zero(v: &str) -> bool {
    v.parse::<f64>().unwrap() == 0.0
}

/// The block a one-process-per-file probe printed for `runs/<case>.avl`.
fn probe_block(probe: &str, case: &str) -> String {
    let text = read(&workspace_root().join(format!("tests/data/probes/{probe}.txt")));
    let head = format!("TRY runs/{case}.avl\n");
    let start = text
        .find(&head)
        .unwrap_or_else(|| panic!("{probe}: no {case}"));
    let block = &text[start + head.len()..];
    block[..block.find("\nTRY ").unwrap_or(block.len())].to_string()
}

struct Counts {
    nsurf: usize,
    nstrip: usize,
    nvor: usize,
    ncontrol: usize,
}

fn check_case(case: &str, expect: Option<(usize, usize, usize, usize)>) {
    let dump = read(&outputs_dir().join(format!("{case}/geom.txt")));
    let log = read(&outputs_dir().join(format!("{case}/avl.log")));

    // FILE <ERROR> <NSURF> <NSTRIP> <NVOR> <NBODY> <NLNODE> <NCONTROL>
    // <NDESIGN>
    let file = rows(&dump, "FILE");
    assert_eq!(file.len(), 1);
    let f: Vec<usize> = file[0].iter().map(|s| num(s)).collect();
    assert_eq!(f.len(), 8);
    let c = Counts {
        nsurf: f[1],
        nstrip: f[2],
        nvor: f[3],
        ncontrol: f[6],
    };
    assert_eq!(f[0], 0);
    assert_eq!(c.nstrip, log_count(&log, "Strips"));
    assert_eq!(c.nvor, log_count(&log, "Vortices"));
    assert_eq!(c.nsurf, log_count(&log, "Solid surfaces"));
    assert_eq!(f[4], log_count(&log, "Bodies"));
    assert_eq!(c.ncontrol, log_count(&log, "Control variables"));
    assert_eq!(f[7], log_count(&log, "Design parameters"));
    if let Some(expect) = expect {
        assert_eq!((c.nsurf, c.nstrip, c.nvor, c.ncontrol), expect);
    }

    check_surfaces_and_strips(case, &dump, &c);
    check_vortices(case, &dump, &c, expect.is_some());
    check_bodies(case, &dump, f[4], f[5]);
    check_designs(case, &dump, f[7]);
    check_encalc(case, &dump, &c);
}

/// T303: SS and FL rows (every surface) and A rows (every strip) equal the
/// `encalc_input` probe's, text for text, on every surface and on every
/// strip the probe printed. Returns the numbers of (SS, FL, A) rows
/// compared.
fn check_encalc(case: &str, dump: &str, c: &Counts) -> (usize, usize, usize) {
    let (ss, fl, a) = (rows(dump, "SS"), rows(dump, "FL"), rows(dump, "A"));
    assert_eq!(
        (ss.len(), fl.len(), a.len()),
        (c.nsurf, c.nsurf, c.nstrip),
        "{case}"
    );
    for (k, (s, f)) in ss.iter().zip(&fl).enumerate() {
        assert_eq!((num(s[0]), num(f[0])), (k + 1, k + 1), "{case}");
        assert_eq!((s.len(), f.len()), (3, 5), "{case}");
        assert_es(s[1], case);
        assert_es(s[2], case);
    }
    let strips = rows(dump, "STRIP");
    for (k, r) in a.iter().enumerate() {
        assert_eq!(num(r[0]), k + 1, "{case}");
        assert_eq!(r.len(), 11, "{case}");
        // IJFRST and NVSTRP as the STRIP row has them.
        assert_eq!(r[1..3], strips[k][2..4], "{case}: strip {}", k + 1);
        for v in &r[3..] {
            assert_es(v, case);
        }
    }
    let eblock = probe_block("encalc_input", case);
    let (pss, pfl, pa) = (rows(&eblock, "SS"), rows(&eblock, "FL"), rows(&eblock, "A"));
    assert_eq!(pss, ss, "{case}: SS rows");
    assert_eq!(pfl, fl, "{case}: FL rows");
    assert_eq!(pa.is_empty(), c.nstrip == 0, "{case}");
    for p in &pa {
        let j = num(p[0]);
        assert_eq!(a[j - 1], *p, "{case}: strip {j} A row");
    }
    (ss.len(), fl.len(), pa.len())
}

/// T303: how many rows of each sample were compared with the probe, in
/// all (a sample or row that goes missing fails).
#[test]
fn encalc_rows_match_the_probe() {
    let (mut cases, mut total) = (0, (0, 0, 0));
    for e in std::fs::read_dir(outputs_dir()).unwrap() {
        let dir = e.unwrap().path();
        if !dir.join("geom.txt").is_file() {
            continue;
        }
        let case = dir.file_name().unwrap().to_string_lossy().into_owned();
        let dump = read(&dir.join("geom.txt"));
        let f: Vec<usize> = rows(&dump, "FILE")[0].iter().map(|s| num(s)).collect();
        let c = Counts {
            nsurf: f[1],
            nstrip: f[2],
            nvor: f[3],
            ncontrol: f[6],
        };
        let (s, l, a) = check_encalc(&case, &dump, &c);
        total = (total.0 + s, total.1 + l, total.2 + a);
        cases += 1;
    }
    assert_eq!((cases, total), (55, (203, 203, 662)));
}

/// T302: DSGN, G and NG rows (the design sensitivities `AINC_G`, `ENC_G`,
/// `ENV_G`, written only when not all zero) against the `encalc_input`
/// probe's G and NG rows, text for text, on every strip and vortex the
/// probe printed. Returns the numbers of (G, NG) rows compared.
fn check_designs(case: &str, dump: &str, ndesign: usize) -> (usize, usize) {
    let names = rows(dump, "DSGN");
    assert_eq!(names.len(), ndesign, "{case}: DSGN rows");
    for (k, r) in names.iter().enumerate() {
        assert_eq!(num(r[0]), k + 1, "{case}");
    }
    let mut g = BTreeMap::new();
    for r in rows(dump, "G") {
        assert_eq!(r.len(), 1 + ndesign, "{case}");
        assert!(!r[1..].iter().all(|v| is_zero(v)), "{case}: zero G row");
        for v in &r[1..] {
            assert_es(v, case);
        }
        assert!(g.insert(num(r[0]), r).is_none(), "{case}: two G rows");
    }
    let mut ng = BTreeMap::new();
    for r in rows(dump, "NG") {
        assert_eq!(r.len(), 8, "{case}");
        assert!(!r[2..].iter().all(|v| is_zero(v)), "{case}: zero NG row");
        let n = num(r[1]);
        assert!(n >= 1 && n <= ndesign, "{case}: design {n}");
        assert!(
            ng.insert((num(r[0]), n), r).is_none(),
            "{case}: two NG rows"
        );
    }
    if ndesign == 0 {
        assert!(g.is_empty() && ng.is_empty(), "{case}");
        return (0, 0);
    }
    let eblock = probe_block("encalc_input", case);
    let (mut gs, mut ngs) = (0, 0);
    let probe_g = rows(&eblock, "G");
    assert!(!probe_g.is_empty(), "{case}: no G rows in the probe");
    for p in &probe_g {
        let j = num(p[0]);
        let ours = g.get(&j).map(|r| r[1..].to_vec());
        let want = Some(p[1..].to_vec()).filter(|x| !x.iter().all(|v| is_zero(v)));
        assert_eq!(ours, want, "{case}: strip {j} AINC_G");
        gs += 1;
    }
    let mut probe_ng = BTreeMap::new();
    for r in rows(&eblock, "NG") {
        probe_ng.insert((num(r[0]), num(r[1])), r[2..].to_vec());
    }
    for pn in rows(&eblock, "N") {
        let i = num(pn[0]);
        for n in 1..=ndesign {
            assert_eq!(
                ng.get(&(i, n)).map(|r| r[2..].to_vec()),
                probe_ng.get(&(i, n)).cloned(),
                "{case}: vortex {i} design {n} ENC_G, ENV_G"
            );
            ngs += usize::from(probe_ng.contains_key(&(i, n)));
        }
    }
    (gs, ngs)
}

/// T302: the samples with design variables, and how many of their probe
/// rows were compared (a sample or row that goes missing fails).
#[test]
fn design_sensitivities_match_the_probe() {
    let mut got = Vec::new();
    for case in [
        "d81",
        "d81t",
        "supra",
        "supra-big",
        "supra0",
        "suprabad",
        "suprad",
        "testdes",
    ] {
        let dump = read(&outputs_dir().join(format!("{case}/geom.txt")));
        let n = num(rows(&dump, "FILE")[0][7]);
        got.push((case, n, check_designs(case, &dump, n)));
    }
    let want: Vec<(&str, usize, (usize, usize))> = vec![
        ("d81", 1, (14, 10)),
        ("d81t", 1, (18, 10)),
        ("supra", 1, (12, 15)),
        ("supra-big", 1, (18, 35)),
        ("supra0", 1, (12, 15)),
        ("suprabad", 1, (12, 15)),
        ("suprad", 1, (12, 15)),
        ("testdes", 5, (16, 160)),
    ];
    assert_eq!(got, want);
}

/// BODY and NODE rows: numbered in order, node ranges in order, and every
/// row equal to the `input_bodies` probe's (a separate run of AVL's INPUT),
/// text for text.
fn check_bodies(case: &str, dump: &str, nbody: usize, nlnode: usize) {
    let bodies = rows(dump, "BODY");
    let nodes = rows(dump, "NODE");
    assert_eq!((bodies.len(), nodes.len()), (nbody, nlnode), "{case}");
    let mut next_l = 1;
    for (k, b) in bodies.iter().enumerate() {
        assert_eq!(num(b[0]), k + 1, "{case}");
        // BODY <ib> [<name>] <LFRST> <NL> and 3 values; the name may hold
        // blanks.
        let n = b.len();
        let (lfrst, nl) = (num(b[n - 5]), num(b[n - 4]));
        assert!(lfrst >= next_l && nl >= 2, "{case}: body {}", b[0]);
        next_l = lfrst + nl;
        for v in &b[n - 3..] {
            assert_es(v, &format!("{case}: body {}", b[0]));
        }
    }
    assert!(next_l - 1 <= nlnode, "{case}: nodes");
    for (k, r) in nodes.iter().enumerate() {
        assert_eq!(num(r[0]), k + 1, "{case}");
        assert_eq!(r.len(), 1 + 4, "{case}: node {}", r[0]);
        for v in &r[1..] {
            assert_es(v, &format!("{case}: node {}", r[0]));
        }
    }
    if nbody == 0 {
        return;
    }
    let text = read(&workspace_root().join("tests/data/probes/input_bodies.txt"));
    let head = format!("FILE runs/{case}.avl 0 {nbody} {nlnode}\n");
    let start = text
        .find(&head)
        .unwrap_or_else(|| panic!("input_bodies: no {head}"));
    let block = &text[start + head.len()..];
    let block = &block[..block.find("\nFILE ").unwrap_or(block.len())];
    assert_eq!(bodies, rows(block, "BODY"), "{case}: bodies");
    assert_eq!(nodes, rows(block, "NODE"), "{case}: nodes");
}

fn check_surfaces_and_strips(case: &str, dump: &str, c: &Counts) {
    // SURF <n> <IMAGS> <JFRST> <NJ> <IFRST> <NK> <name>: contiguous ranges
    // covering every strip and vortex once.
    let surfs = rows(dump, "SURF");
    assert_eq!(surfs.len(), c.nsurf);
    let (mut next_j, mut next_i) = (1, 1);
    let mut owner = BTreeMap::new();
    let mut nk_of = BTreeMap::new();
    for (k, s) in surfs.iter().enumerate() {
        let (n, imags, jfrst, nj, ifrst, nk) =
            (num(s[0]), s[1], num(s[2]), num(s[3]), num(s[4]), num(s[5]));
        assert_eq!(n, k + 1);
        assert!(imags == "1" || imags == "-1");
        assert_eq!((jfrst, ifrst), (next_j, next_i), "{case}: surface {n}");
        for j in jfrst..jfrst + nj {
            owner.insert(j, n);
            nk_of.insert(j, nk);
        }
        next_j += nj;
        next_i += nj * nk;
    }
    assert_eq!((next_j - 1, next_i - 1), (c.nstrip, c.nvor));

    // STRIP <j> <LSSURF> <IJFRST> <NVSTRP> and 16 values in ES25.16E3.
    let strips = rows(dump, "STRIP");
    assert_eq!(strips.len(), c.nstrip);
    let mut next_i = 1;
    for (k, s) in strips.iter().enumerate() {
        let j = num(s[0]);
        assert_eq!(j, k + 1);
        assert_eq!(num(s[1]), owner[&j], "{case}: strip {j}");
        assert_eq!(num(s[2]), next_i, "{case}: strip {j}");
        assert_eq!(num(s[3]), nk_of[&j], "{case}: strip {j}");
        next_i += num(s[3]);
        assert_eq!(s.len(), 4 + 16, "{case}: strip {j}");
        for v in &s[4..] {
            assert_es(v, &format!("{case}: strip {j}"));
        }
    }

    // The strips probe ran AVL's INPUT on the same file: its J rows (RLE1,
    // RLE2, RLE) and K rows (CHORD1, CHORD2, CHORD, WSTRIP, TANLE, TANTE,
    // AINC1, AINC2, AINC) give the same text.
    let block = probe_block("strips_input", case);
    let j_rows = rows(&block, "J");
    let k_rows = rows(&block, "K");
    assert_eq!((j_rows.len(), k_rows.len()), (c.nstrip, c.nstrip));
    for ((s, jr), kr) in strips.iter().zip(&j_rows).zip(&k_rows) {
        assert_eq!(s[0], jr[0]);
        assert_eq!(s[4..13], jr[1..10], "{case}: strip {} edges", s[0]);
        // CHORD1, CHORD2, CHORD, WSTRIP.
        assert_eq!(s[13..17], kr[1..5], "{case}: strip {} chords", s[0]);
        // AINC1, AINC2, AINC.
        assert_eq!(s[17..20], kr[7..10], "{case}: strip {} incidences", s[0]);
    }
}

fn check_vortices(case: &str, dump: &str, c: &Counts, named: bool) {
    // CTRL <n> <DNAME>, as the control probe names them.
    // (The control probe covers the samples with a CONTROL line.)
    let ctrl = rows(dump, "CTRL");
    assert_eq!(ctrl.len(), c.ncontrol);
    let cblock = if c.ncontrol > 0 {
        probe_block("control_input", case)
    } else {
        String::new()
    };
    let names = rows(&cblock, "NAME");
    assert_eq!(ctrl, names, "{case}: control names");

    // VORT <i> <LVCOMP> <LVNC> <LVALBE> and 19 values; NORM <i> and 6.
    let vort = rows(dump, "VORT");
    let norm = rows(dump, "NORM");
    assert_eq!((vort.len(), norm.len()), (c.nvor, c.nvor));
    for (k, (v, n)) in vort.iter().zip(&norm).enumerate() {
        let i = k + 1;
        assert_eq!((num(v[0]), num(n[0])), (i, i), "{case}");
        assert_eq!(v.len(), 4 + 19, "{case}: vortex {i}");
        assert_eq!(n.len(), 1 + 6, "{case}: vortex {i}");
        assert!(num(v[1]) >= 1, "{case}: vortex {i} component");
        for flag in &v[2..4] {
            assert!(*flag == "T" || *flag == "F", "{case}: vortex {i}");
        }
        for x in v[4..].iter().chain(&n[1..]) {
            assert_es(x, &format!("{case}: vortex {i}"));
        }
        // Unit normals (ENCALC normalises them).
        for at in [1, 4] {
            let len: f64 = n[at..at + 3]
                .iter()
                .map(|x| x.parse::<f64>().unwrap().powi(2))
                .sum::<f64>()
                .sqrt();
            assert!((len - 1.0).abs() < 1e-14, "{case}: vortex {i} normal {len}");
        }
    }

    // GAIN <i> <n> <DCONTROL> <ENC_D(1:3)> <ENV_D(1:3)>, in (i, n) order,
    // only when not all zero.
    let mut gain = BTreeMap::new();
    let mut last = (0, 0);
    for g in rows(dump, "GAIN") {
        let key = (num(g[0]), num(g[1]));
        assert!(key > last, "{case}: GAIN rows out of order at {key:?}");
        assert!((1..=c.nvor).contains(&key.0) && (1..=c.ncontrol).contains(&key.1));
        assert_eq!(g.len(), 2 + 7, "{case}: gain {key:?}");
        assert!(!g[2..].iter().all(|x| is_zero(x)), "{case}: gain {key:?}");
        for x in &g[2..] {
            assert_es(x, &format!("{case}: gain {key:?}"));
        }
        gain.insert(key, g);
        last = key;
    }
    assert_eq!(gain.is_empty(), c.ncontrol == 0, "{case}: control gains");

    // The vortex probe's V rows (RV1, RV2, RV, RC, RS) and W rows (DXV,
    // CHORDV, SLOPEC, SLOPEV).
    let vblock = probe_block("vortex_input", case);
    let (v_rows, w_rows) = (rows(&vblock, "V"), rows(&vblock, "W"));
    assert_eq!(v_rows.is_empty(), c.nvor == 0, "{case}");
    assert_eq!(v_rows.len(), w_rows.len());
    let mut seen = BTreeSet::new();
    for (pv, pw) in v_rows.iter().zip(&w_rows) {
        let i = num(pv[0]);
        assert_eq!(num(pw[0]), i);
        seen.insert(i);
        let d = &vort[i - 1];
        assert_eq!(d[4..19], pv[1..16], "{case}: vortex {i} points");
        assert_eq!(d[19..23], pw[1..5], "{case}: vortex {i} chords, slopes");
    }

    // The ENCALC probe's N rows (ENC, ENV), NF rows (LVNC, LVALBE, LVCOMP)
    // and ND rows (ENC_D, ENV_D when not zero).
    let eblock = probe_block("encalc_input", case);
    let (n_rows, nf_rows) = (rows(&eblock, "N"), rows(&eblock, "NF"));
    let mut nd = BTreeMap::new();
    for r in rows(&eblock, "ND") {
        nd.insert((num(r[0]), num(r[1])), r);
    }
    assert_eq!(n_rows.is_empty(), c.nvor == 0, "{case}");
    assert_eq!(n_rows.len(), nf_rows.len());
    for (pn, pf) in n_rows.iter().zip(&nf_rows) {
        let i = num(pn[0]);
        assert_eq!(num(pf[0]), i);
        seen.insert(i);
        assert_eq!(norm[i - 1][1..], pn[1..], "{case}: vortex {i} normals");
        let d = &vort[i - 1];
        assert_eq!([d[2], d[3], d[1]], pf[1..4], "{case}: vortex {i} flags");
        for n in 1..=c.ncontrol {
            let derivs = gain
                .get(&(i, n))
                .map(|g| g[3..9].to_vec())
                .filter(|x| !x.iter().all(|v| is_zero(v)));
            assert_eq!(
                derivs,
                nd.get(&(i, n)).map(|r| r[2..8].to_vec()),
                "{case}: vortex {i} control {n} derivatives"
            );
        }
    }

    // The control probe's D rows: DCONTROL for every control.
    let d_rows = rows(&cblock, "D");
    assert_eq!(d_rows.is_empty(), c.ncontrol == 0, "{case}");
    for r in &d_rows {
        let i = num(r[0]);
        seen.insert(i);
        assert_eq!(r.len(), 1 + c.ncontrol);
        for (n, d) in r.iter().enumerate().skip(1) {
            match gain.get(&(i, n)) {
                Some(g) => assert_eq!(g[2], *d, "{case}: vortex {i} control {n}"),
                None => assert!(is_zero(d), "{case}: vortex {i} control {n}"),
            }
        }
    }

    // The probes sample the vortices (at least a tenth of them in the four
    // samples checked by name, the first and the last included).
    assert!(
        c.nvor == 0 || (seen.contains(&1) && seen.contains(&c.nvor)),
        "{case}"
    );
    if named {
        assert!(seen.len() * 10 >= c.nvor, "{case}: {} checked", seen.len());
    }
    // Every vortex the probes' sampling rule picks was checked: all strips
    // of a file with up to 40 (else the first and last 3 and every 13th),
    // and of each such strip all vortices if it has up to 6 (else the first
    // and last 2 and every 5th).
    for s in rows(dump, "STRIP") {
        let (j, ijfrst, nv) = (num(s[0]), num(s[2]), num(s[3]));
        if c.nstrip > 40 && j > 3 && j <= c.nstrip - 3 && j % 13 != 0 {
            continue;
        }
        for iv in 1..=nv {
            if nv > 6 && iv > 2 && iv <= nv - 2 && iv % 5 != 0 {
                continue;
            }
            let i = ijfrst + iv - 1;
            assert!(seen.contains(&i), "{case}: vortex {i} not checked");
        }
    }

    // Every vortex lies on its strip, as MAKESURF builds it: the bound
    // leg's ends at the strip's edges (y, z of RLE1, RLE2), the leg's middle
    // and the control point at the strip's middle (y, z of RLE), and CHORDV
    // the strip's chord, text for text.
    for s in rows(dump, "STRIP") {
        let (ijfrst, nvstrp) = (num(s[2]), num(s[3]));
        for i in ijfrst..ijfrst + nvstrp {
            let v = &vort[i - 1];
            let what = format!("{case}: strip {} vortex {i}", s[0]);
            assert_eq!(v[5..7], s[5..7], "{what}: RV1");
            assert_eq!(v[8..10], s[8..10], "{what}: RV2");
            assert_eq!(v[11..13], s[11..13], "{what}: RV");
            assert_eq!(v[14..16], s[11..13], "{what}: RC");
            assert_eq!(v[20], s[15], "{what}: CHORDV");
        }
    }
}

#[test]
fn vanilla_dump_matches_avls_log_and_the_probes() {
    check_case("vanilla", Some((5, 41, 294, 4)));
}

#[test]
fn bd_dump_matches_avls_log_and_the_probes() {
    check_case("bd", Some((5, 83, 484, 2)));
}

#[test]
fn supra_dump_matches_avls_log_and_the_probes() {
    check_case("supra", Some((7, 88, 604, 4)));
}

#[test]
fn b737_dump_matches_avls_log_and_the_probes() {
    check_case("b737", Some((11, 137, 1505, 5)));
}

/// Every sample in `reference/outputs` has a dump (AVL reads all of them),
/// and every dump passes the same checks.
#[test]
fn every_sample_has_a_consistent_dump() {
    let mut cases: Vec<String> = std::fs::read_dir(outputs_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("avl.log").is_file())
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    cases.sort();
    assert_eq!(cases.len(), 55);
    for case in &cases {
        check_case(case, None);
    }
}
