//! T848: the mode listing MODE prints after `N` (`EIGLST`), against every
//! listing in the reference session logs of the 9 samples with a mass file
//! (39 run cases, 312 modes). The writer reprints AVL's own numbers byte
//! for byte; RAVL's eigenvectors (from SYSMAT fed `sys.txt`'s inputs)
//! equal AVL's printed ones after one complex scale per mode (EISPACK
//! leaves its vectors unscaled), to AVL's printed digits plus 2e-4 of the
//! mode's largest component, and its eigenvalues to the printed digits.

use ravl_dyn::eigen::{Complex, Eigenvalue, Mode, eigenmodes};
use ravl_dyn::listing::mode_list;
use ravl_dyn::sysmat::{NSYS, SysInputs, ip, je, sysmat};
use ravl_testdata::{SYS_CASES, SysState, outputs_dir, sys_dump};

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

/// One run case's listing in a log: its number, title bytes, the text
/// (from the blank line before "Run case" to the last mode's psi line)
/// and AVL's printed modes.
struct Listed {
    ir: usize,
    title: Vec<u8>,
    text: String,
    modes: Vec<Mode>,
}

/// The order the listing prints the states in: (label, state) by line.
const ROWS: [[usize; 3]; 4] = [
    [je::U, je::V, je::X],
    [je::W, je::P, je::Y],
    [je::Q, je::R, je::Z],
    [je::TH, je::PH, je::PS],
];

fn listings(log: &str) -> Vec<Listed> {
    let lines: Vec<&str> = log.split_inclusive('\n').collect();
    let mut out = Vec::new();
    for (k, l) in lines.iter().enumerate() {
        let Some(rest) = l.strip_prefix(" Run case") else {
            continue;
        };
        if !lines.get(k + 2).is_some_and(|n| n.starts_with("  mode")) {
            continue;
        }
        let ir: usize = rest[..3].trim().parse().unwrap();
        let title = rest[6..].trim_end_matches('\n').as_bytes().to_vec();
        let mut end = k + 1;
        let mut modes = Vec::new();
        while end + 5 < lines.len() + 1
            && lines.get(end + 1).is_some_and(|m| m.starts_with("  mode"))
        {
            let head: Vec<&str> = lines[end + 1]
                .split(':')
                .nth(1)
                .unwrap()
                .split_whitespace()
                .collect();
            let value = Eigenvalue {
                re: head[0].parse().unwrap(),
                im: head[1].parse().unwrap(),
            };
            let mut vector = [Complex { re: 0.0, im: 0.0 }; NSYS];
            for (r, row) in ROWS.iter().enumerate() {
                let parts: Vec<&str> = lines[end + 2 + r].split(':').collect();
                for (c, &j) in row.iter().enumerate() {
                    let t: Vec<&str> = parts[c + 1].split_whitespace().collect();
                    vector[j] = Complex {
                        re: t[0].parse().unwrap(),
                        im: t[1].parse().unwrap(),
                    };
                }
            }
            modes.push(Mode { value, vector });
            end += 6;
        }
        out.push(Listed {
            ir,
            title,
            text: lines[k - 1..end].concat(),
            modes,
        });
    }
    out
}

fn logged(name: &str) -> Vec<Listed> {
    let log = std::fs::read_to_string(outputs_dir().join(name).join("avl.log"))
        .unwrap()
        .replace("\r\n", "\n");
    listings(&log)
}

#[test]
fn avls_numbers_reprint_byte_for_byte() {
    let (mut cases, mut modes) = (0, 0);
    for name in SYS_CASES {
        for l in logged(name) {
            let got = mode_list(l.ir, &l.title, &l.modes);
            for (g, w) in got.lines().zip(l.text.lines()) {
                assert_eq!(g, w, "{name} run {}", l.ir);
            }
            assert_eq!(got, l.text, "{name} run {}", l.ir);
            cases += 1;
            modes += l.modes.len();
        }
    }
    assert_eq!((cases, modes), (39, 312));
}

/// The half unit of the last printed digit of `v` in column `c` (F11.4
/// for the first two, G12.4 for the third).
fn printed_half_unit(v: f64, c: usize) -> f64 {
    if c < 2 || v == 0.0 {
        5e-5
    } else {
        5e-5 * 10f64.powf(v.abs().log10().floor() + 1.0)
    }
}

#[test]
fn ravls_vectors_equal_avls_up_to_scale() {
    let (mut checked, mut worst) = (0, 0.0f64);
    for name in SYS_CASES {
        let dumps = sys_dump(name).unwrap();
        for l in logged(name) {
            let s = dumps.iter().find(|d| d.run == l.ir).unwrap();
            let inp = inputs_of(&s.state);
            let a = sysmat(&inp).unwrap().a;
            let ours = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
            for (k, w) in l.modes.iter().enumerate() {
                let what = format!("{name} run {} mode {}", l.ir, k + 1);
                let size = w.value.re.hypot(w.value.im);
                let m = ours
                    .iter()
                    .min_by(|x, y| {
                        let d = |m: &Mode| (m.value.re - w.value.re).hypot(m.value.im - w.value.im);
                        d(x).total_cmp(&d(y))
                    })
                    .unwrap();
                let d = (m.value.re - w.value.re).hypot(m.value.im - w.value.im);
                assert!(
                    d <= 1e-5 * size,
                    "{what}: eigenvalue {:?} vs AVL {:?}",
                    m.value,
                    w.value
                );
                // The complex scale s minimising |s v - w|.
                let (mut nr, mut ni, mut dd) = (0.0, 0.0, 0.0);
                for (v, u) in m.vector.iter().zip(&w.vector) {
                    nr += v.re * u.re + v.im * u.im;
                    ni += v.re * u.im - v.im * u.re;
                    dd += v.re * v.re + v.im * v.im;
                }
                let (sr, si) = (nr / dd, ni / dd);
                let big = w
                    .vector
                    .iter()
                    .map(|u| u.re.hypot(u.im))
                    .fold(0.0, f64::max);
                for row in &ROWS {
                    for (c, &j) in row.iter().enumerate() {
                        let (v, u) = (m.vector[j], w.vector[j]);
                        let (gr, gi) = (sr * v.re - si * v.im, sr * v.im + si * v.re);
                        for (g, a) in [(gr, u.re), (gi, u.im)] {
                            let off = (g - a).abs() - printed_half_unit(a, c);
                            worst = worst.max(off / big);
                            assert!(
                                off <= 2e-4 * big,
                                "{what}: state {j}: {g:e} vs AVL {a:e} (largest {big})"
                            );
                        }
                    }
                }
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 312);
    eprintln!("worst {worst:e} of the largest component beyond the printed digits");
}
