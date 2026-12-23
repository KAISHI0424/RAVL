//! T1188: the eigenvalues of a saved system (MODE's `S` text, read back
//! with `read_sys_text`) against AVL's `N` eigenvalues of the same run
//! case (`eig.txt`). The printed A carries 4 significant digits, so each
//! eigenvalue may move by up to its condition number (the norm of its
//! left eigenvector scaled to `w^H v = 1`, `v` of unit norm) times the
//! Frobenius norm of the print's half units (first-order perturbation
//! bound); every AVL eigenvalue must be met within that bound, on all 39
//! run cases of the 9 samples.

use volar_dyn::eigen::{eigenmodes, eigenvalues, left_modes};
use volar_dyn::listing::read_sys_text;
use volar_dyn::sysmat::{NSYS, SysInputs, ip, sysmat};
use volar_testdata::{SYS_CASES, SysState, outputs_dir, parse_eig, sys_dump};

fn inputs_of(st: &SysState) -> SysInputs {
    let half = |v: &[f64; 6], m: usize| [v[3 * m], v[3 * m + 1], v[3 * m + 2]];
    SysInputs {
        parval: st.parval.clone().try_into().unwrap(),
        unitl: st.refs[0],
        sref: st.refs[1],
        cref: st.refs[2],
        bref: st.refs[3],
        amass: st.amass,
        ainer: st.ainer,
        vinf: st.vinf,
        wrot: st.wrot,
        cftot: half(&st.ftot, 0),
        cmtot: half(&st.ftot, 1),
        cftot_u: st.ftot_u.map(|r| half(&r, 0)),
        cmtot_u: st.ftot_u.map(|r| half(&r, 1)),
        cftot_d: st.ftot_d.iter().map(|r| half(r, 0)).collect(),
        cmtot_d: st.ftot_d.iter().map(|r| half(r, 1)).collect(),
    }
}

/// The S blocks of a sys-text.txt file, in order.
fn s_blocks(text: &str) -> Vec<String> {
    let mut out: Vec<(bool, String)> = Vec::new();
    for line in text.split_inclusive('\n') {
        if let Some(h) = line.strip_prefix("# ") {
            out.push((h.starts_with("S "), String::new()));
        } else {
            out.last_mut().unwrap().1.push_str(line);
        }
    }
    out.into_iter().filter(|b| b.0).map(|b| b.1).collect()
}

/// Half a unit of the last digit of a printed number.
fn half_unit(x: &str) -> f64 {
    let (m, e) = match x.split_once('E') {
        Some((m, e)) => (m, e.parse::<i32>().unwrap()),
        None => (x, 0),
    };
    let digits = m.split_once('.').map_or(0, |(_, f)| f.len()) as i32;
    0.5 * 10f64.powi(e - digits)
}

#[test]
fn saved_systems_give_avls_eigenvalues() {
    let mut matched = 0;
    let mut extra = 0;
    let mut worst = 0.0f64;
    for name in SYS_CASES {
        let eig = std::fs::read_to_string(outputs_dir().join(name).join("eig.txt")).unwrap();
        let avl = parse_eig(&eig).unwrap();
        let text = std::fs::read_to_string(outputs_dir().join(name).join("sys-text.txt"))
            .unwrap()
            .replace("\r\n", "\n");
        let blocks = s_blocks(&text);
        let dumps = sys_dump(name).unwrap();
        assert_eq!(blocks.len(), dumps.len(), "{name}");
        for (block, s) in blocks.iter().zip(&dumps) {
            let inp = inputs_of(&s.state);
            let (vee, bref, unitl) = (inp.parval[ip::VEE], inp.bref, inp.unitl);
            // The print's half units, as a Frobenius norm.
            let df = block
                .lines()
                .skip(2)
                .flat_map(|l| {
                    l.split_whitespace()
                        .take(NSYS)
                        .map(half_unit)
                        .collect::<Vec<_>>()
                })
                .map(|h| h * h)
                .sum::<f64>()
                .sqrt();
            let exact = sysmat(&inp).unwrap();
            let modes = eigenmodes(&exact.a, vee, bref, unitl).unwrap();
            let left = left_modes(&exact.a, &modes).unwrap();
            let read = read_sys_text(block).unwrap();
            let got = eigenvalues(&read.a, vee, bref, unitl).unwrap();
            let want: Vec<_> = avl.iter().filter(|e| e.run_case == s.run).collect();
            let mut used = vec![false; got.len()];
            for w in &want {
                // The condition number of the exact mode nearest to it.
                let m = (0..modes.len())
                    .min_by(|&a, &b| {
                        let d =
                            |k: usize| (modes[k].value.re - w.re).hypot(modes[k].value.im - w.im);
                        d(a).total_cmp(&d(b))
                    })
                    .unwrap();
                let kappa = left[m]
                    .vector
                    .iter()
                    .map(|c| c.re * c.re + c.im * c.im)
                    .sum::<f64>()
                    .sqrt();
                let bound = kappa * df + 1e-7 * w.re.hypot(w.im);
                let d = |k: usize| (got[k].re - w.re).hypot(got[k].im - w.im);
                let k = (0..got.len())
                    .filter(|&k| !used[k])
                    .min_by(|&a, &b| d(a).total_cmp(&d(b)))
                    .unwrap_or_else(|| panic!("{name} run {}: too few eigenvalues", s.run));
                assert!(
                    d(k) <= bound,
                    "{name} run {}: AVL {w:?}, nearest {:?}, bound {bound:e}",
                    s.run,
                    got[k]
                );
                worst = worst.max(d(k) / bound);
                used[k] = true;
                matched += 1;
            }
            // The print adds no eigenvalue past AVL's ETOL filter.
            for k in (0..got.len()).filter(|&k| !used[k]) {
                eprintln!("{name} run {}: extra {:?} (df {df:e})", s.run, got[k]);
                extra += 1;
            }
        }
    }
    // Measured: the worst gap is about half its bound.
    eprintln!("worst {worst:.3} of the bound");
    assert_eq!((matched, extra), (312, 0));
}
