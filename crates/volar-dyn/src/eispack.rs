//! EISPACK's eigenvalue order (T1018): the eigenvalues of a real matrix
//! as AVL's `RG` call returns them, in its order.
//!
//! VOLAR takes its eigenvalues and eigenvectors from `faer`
//! ([`crate::eigen`]). The MODE menu's `N` listing prints the modes in
//! the order of `RG`'s `WR`, `WI` arrays: the position of each eigenvalue
//! on the diagonal of the real Schur form that `BALANC`, `ELMHES` and the
//! QR iteration leave (eigenvalues isolated by the balancing keep their
//! row; the others are stored where the iteration deflates them, from
//! the bottom up). This module ports those three routines line by line
//! (eigenvalues only: `HQR`, which iterates on the same active block as
//! `RG`'s `HQR2`, so the positions are the same) so the modes can be put
//! in that order.

// Index loops keep the Fortran's shape, line by line.
#![allow(clippy::needless_range_loop)]

use volar_math::Portable;

/// `BALANC`: balances `a` (rows and columns permuted to isolate
/// eigenvalues, then scaled by powers of 16). Returns `(LOW, IGH)`,
/// from 1.
// Ported from AVL 3.52 eispack.f: BALANC
#[allow(clippy::many_single_char_names, clippy::too_many_lines)]
fn balanc(a: &mut [Vec<f64>], n: usize) -> (usize, usize) {
    // `a` is indexed from 1 (row 0 and column 0 unused).
    let radix = 16.0_f64;
    let b2 = radix * radix;
    let mut k = 1usize;
    let mut l = n;
    // The exchange of row and column `m` with `j` (label 20); `iexc`
    // says where to go next (1: label 80, 2: label 130).
    let exchange = |a: &mut [Vec<f64>], j: usize, m: usize, k: usize, l: usize| {
        if j == m {
            return;
        }
        for row in a.iter_mut().take(l + 1).skip(1) {
            row.swap(j, m);
        }
        for i in k..=n {
            let f = a[j][i];
            a[j][i] = a[m][i];
            a[m][i] = f;
        }
    };
    // Rows isolating an eigenvalue: search for a row with no off-diagonal
    // nonzero in columns 1..l, from the bottom (labels 100-120).
    'rows: loop {
        let mut found = None;
        for jj in 1..=l {
            let j = l + 1 - jj;
            if (1..=l).all(|i| i == j || a[j][i] == 0.0) {
                found = Some(j);
                break;
            }
        }
        match found {
            Some(j) => {
                exchange(a, j, l, k, l);
                // Label 80.
                if l == 1 {
                    return (k, l);
                }
                l -= 1;
            }
            None => break 'rows,
        }
    }
    // Columns isolating an eigenvalue (labels 140-170).
    loop {
        let mut found = None;
        for j in k..=l {
            if (k..=l).all(|i| i == j || a[i][j] == 0.0) {
                found = Some(j);
                break;
            }
        }
        match found {
            Some(j) => {
                exchange(a, j, k, k, l);
                // Label 130.
                k += 1;
            }
            None => break,
        }
    }
    // Scaling (labels 180-270).
    loop {
        let mut noconv = false;
        for i in k..=l {
            let mut c = 0.0;
            let mut r = 0.0;
            for j in k..=l {
                if j == i {
                    continue;
                }
                c += a[j][i].abs();
                r += a[i][j].abs();
            }
            if c == 0.0 || r == 0.0 {
                continue;
            }
            let mut g = r / radix;
            let mut f = 1.0;
            let s = c + r;
            while c < g {
                f *= radix;
                c *= b2;
            }
            g = r * radix;
            while c >= g {
                f /= radix;
                c /= b2;
            }
            if (c + r) / f >= 0.95 * s {
                continue;
            }
            let g = 1.0 / f;
            noconv = true;
            for j in k..=n {
                a[i][j] *= g;
            }
            for row in a.iter_mut().take(l + 1).skip(1) {
                row[i] *= f;
            }
        }
        if !noconv {
            break;
        }
    }
    (k, l)
}

/// `ELMHES`: reduces rows and columns `low..=igh` of `a` to upper
/// Hessenberg form by stabilized elementary similarity transformations.
// Ported from AVL 3.52 eispack.f: ELMHES
fn elmhes(a: &mut [Vec<f64>], n: usize, low: usize, igh: usize) {
    let la = igh.saturating_sub(1);
    let kp1 = low + 1;
    if la < kp1 {
        return;
    }
    for m in kp1..=la {
        let mm1 = m - 1;
        let mut x = 0.0_f64;
        let mut i = m;
        for j in m..=igh {
            if a[j][mm1].abs() <= x.abs() {
                continue;
            }
            x = a[j][mm1];
            i = j;
        }
        if i != m {
            for j in mm1..=n {
                let y = a[i][j];
                a[i][j] = a[m][j];
                a[m][j] = y;
            }
            for row in a.iter_mut().take(igh + 1).skip(1) {
                row.swap(i, m);
            }
        }
        if x == 0.0 {
            continue;
        }
        for i in m + 1..=igh {
            let mut y = a[i][mm1];
            if y == 0.0 {
                continue;
            }
            y /= x;
            a[i][mm1] = y;
            for j in m..=n {
                a[i][j] -= y * a[m][j];
            }
            for j in 1..=igh {
                a[j][m] += y * a[j][i];
            }
        }
    }
}

/// `HQR`: the eigenvalues of the upper Hessenberg matrix `h` by the
/// double-shift QR method, stored at their diagonal positions (`WR`,
/// `WI`, from 1). `Err(EN)` when an eigenvalue takes more than `30 N`
/// iterations (EISPACK's `IERR`).
// Ported from AVL 3.52 eispack.f: HQR
#[allow(clippy::many_single_char_names, clippy::too_many_lines)]
fn hqr(
    h: &mut [Vec<f64>],
    n: usize,
    low: usize,
    igh: usize,
) -> Result<(Vec<f64>, Vec<f64>), usize> {
    let mut wr = vec![0.0; n + 1];
    let mut wi = vec![0.0; n + 1];
    let mut norm = 0.0;
    let mut k = 1;
    for i in 1..=n {
        for j in k..=n {
            norm += h[i][j].abs();
        }
        k = i;
        if i >= low && i <= igh {
            continue;
        }
        wr[i] = h[i][i];
        wi[i] = 0.0;
    }
    let mut en = igh;
    let mut t = 0.0;
    let mut itn = 30 * n;
    // Label 60.
    while en >= low {
        let mut its = 0;
        let na = en - 1;
        let enm2 = na.wrapping_sub(1);
        loop {
            // Label 70: look for a single small subdiagonal element.
            let mut l = low;
            for ll in low..=en {
                l = en + low - ll;
                if l == low {
                    break;
                }
                let mut s = h[l - 1][l - 1].abs() + h[l][l].abs();
                if s == 0.0 {
                    s = norm;
                }
                let tst1 = s;
                let tst2 = tst1 + h[l][l - 1].abs();
                if tst2 == tst1 {
                    break;
                }
            }
            // Label 100: form the shift.
            let mut x = h[en][en];
            if l == en {
                // Label 270: one root found.
                wr[en] = x + t;
                wi[en] = 0.0;
                en = na;
                break;
            }
            let mut y = h[na][na];
            let mut w = h[en][na] * h[na][en];
            if l == na {
                // Label 280: two roots found.
                let p = (y - x) / 2.0;
                let q = p * p + w;
                let mut zz = q.abs().sqrt();
                x += t;
                if q < 0.0 {
                    // Label 320: complex pair.
                    wr[na] = x + p;
                    wr[en] = x + p;
                    wi[na] = zz;
                    wi[en] = -zz;
                } else {
                    zz = p + zz.copysign(p);
                    wr[na] = x + zz;
                    wr[en] = wr[na];
                    if zz != 0.0 {
                        wr[en] = x - w / zz;
                    }
                    wi[na] = 0.0;
                    wi[en] = 0.0;
                }
                // Label 330.
                en = enm2;
                break;
            }
            if itn == 0 {
                return Err(en);
            }
            if its == 10 || its == 20 {
                // Form an exceptional shift.
                t += x;
                for i in low..=en {
                    h[i][i] -= x;
                }
                let s = h[en][na].abs() + h[na][enm2].abs();
                x = 0.75 * s;
                y = x;
                w = -0.4375 * s * s;
            }
            // Label 130.
            its += 1;
            itn -= 1;
            // Look for two consecutive small subdiagonal elements.
            let (mut p, mut q, mut r) = (0.0, 0.0, 0.0);
            let mut m = l;
            for mm in l..=enm2 {
                m = enm2 + l - mm;
                let zz = h[m][m];
                r = x - zz;
                let s = y - zz;
                p = (r * s - w) / h[m + 1][m] + h[m][m + 1];
                q = h[m + 1][m + 1] - zz - r - s;
                r = h[m + 2][m + 1];
                let s = p.abs() + q.abs() + r.abs();
                p /= s;
                q /= s;
                r /= s;
                if m == l {
                    break;
                }
                let tst1 = p.abs() * (h[m - 1][m - 1].abs() + zz.abs() + h[m + 1][m + 1].abs());
                let tst2 = tst1 + h[m][m - 1].abs() * (q.abs() + r.abs());
                if tst2 == tst1 {
                    break;
                }
            }
            // Label 150.
            let mp2 = m + 2;
            for i in mp2..=en {
                h[i][i - 2] = 0.0;
                if i == mp2 {
                    continue;
                }
                h[i][i - 3] = 0.0;
            }
            // Double QR step on rows l..en and columns m..en.
            for k in m..=na {
                let notlas = k != na;
                let mut xk = 0.0;
                if k != m {
                    p = h[k][k - 1];
                    q = h[k + 1][k - 1];
                    r = 0.0;
                    if notlas {
                        r = h[k + 2][k - 1];
                    }
                    xk = p.abs() + q.abs() + r.abs();
                    if xk == 0.0 {
                        continue;
                    }
                    p /= xk;
                    q /= xk;
                    r /= xk;
                }
                // Label 170.
                let s = (p * p + q * q + r * r).sqrt().copysign(p);
                if k == m {
                    // Label 180.
                    if l != m {
                        h[k][k - 1] = -h[k][k - 1];
                    }
                } else {
                    h[k][k - 1] = -s * xk;
                }
                // Label 190.
                p += s;
                let x = p / s;
                let y = q / s;
                let zz = r / s;
                q /= p;
                r /= p;
                let jmax = en.min(k + 3);
                if notlas {
                    // Label 225.
                    for j in k..=n {
                        let p = h[k][j] + q * h[k + 1][j] + r * h[k + 2][j];
                        h[k][j] -= p * x;
                        h[k + 1][j] -= p * y;
                        h[k + 2][j] -= p * zz;
                    }
                    for i in 1..=jmax {
                        let p = x * h[i][k] + y * h[i][k + 1] + zz * h[i][k + 2];
                        h[i][k] -= p;
                        h[i][k + 1] -= p * q;
                        h[i][k + 2] -= p * r;
                    }
                } else {
                    for j in k..=n {
                        let p = h[k][j] + q * h[k + 1][j];
                        h[k][j] -= p * x;
                        h[k + 1][j] -= p * y;
                    }
                    for i in 1..=jmax {
                        let p = x * h[i][k] + y * h[i][k + 1];
                        h[i][k] -= p;
                        h[i][k + 1] -= p * q;
                    }
                }
            }
        }
        if en == 0 || en < low {
            break;
        }
    }
    Ok((wr, wi))
}

/// The eigenvalues of the `n` by `n` matrix `a` (rows of `a`) in the
/// order AVL's EISPACK `RG` returns them (`BALANC`, `ELMHES`, `HQR`), as
/// `(re, im)` pairs. `None` when the iteration does not converge.
///
/// # Panics
/// If `a` is not square.
#[must_use]
pub fn rg_eigenvalues(a: &[Vec<f64>]) -> Option<Vec<(f64, f64)>> {
    let n = a.len();
    assert!(a.iter().all(|r| r.len() == n), "a square matrix");
    if n == 0 {
        return Some(Vec::new());
    }
    let mut m = vec![vec![0.0; n + 1]; n + 1];
    for (i, row) in a.iter().enumerate() {
        m[i + 1][1..].copy_from_slice(row);
    }
    let (low, igh) = balanc(&mut m, n);
    elmhes(&mut m, n, low, igh);
    let (wr, wi) = hqr(&mut m, n, low, igh).ok()?;
    Some((1..=n).map(|i| (wr[i], wi[i])).collect())
}

/// The order that puts `values` (any order, each pair of a complex
/// conjugate pair included) in [`rg_eigenvalues`]' order for the matrix
/// `a`: `order[k]` is the index in `values` of RG's `k`-th eigenvalue
/// among those in `values`. Each of RG's eigenvalues takes the nearest
/// unused value (RG's eigenvalues not in `values`, such as those AVL's
/// tolerance drops, are skipped by taking only as many as `values`
/// holds, nearest first). `None` when RG does not converge, in which
/// case the caller keeps its own order.
#[must_use]
pub fn rg_order(a: &[Vec<f64>], values: &[(f64, f64)]) -> Option<Vec<usize>> {
    let rg = rg_eigenvalues(a)?;
    // Every (RG, value) pair by distance; RG's eigenvalues that match no
    // value (the dropped ones) are left out greedily, nearest pairs first.
    let mut pairs: Vec<(f64, usize, usize)> = Vec::with_capacity(rg.len() * values.len());
    for (i, r) in rg.iter().enumerate() {
        for (j, v) in values.iter().enumerate() {
            pairs.push(((r.0 - v.0).phypot(r.1 - v.1), i, j));
        }
    }
    pairs.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
    let mut rg_of = vec![None; values.len()];
    let mut rg_used = vec![false; rg.len()];
    let mut left = values.len();
    for (_, i, j) in pairs {
        if left == 0 {
            break;
        }
        if rg_used[i] || rg_of[j].is_some() {
            continue;
        }
        rg_used[i] = true;
        rg_of[j] = Some(i);
        left -= 1;
    }
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by_key(|&j| rg_of[j]);
    Some(order)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagonal_and_triangular_keep_their_rows() {
        // BALANC isolates every eigenvalue of a triangular matrix.
        let a = vec![
            vec![3.0, 1.0, 2.0],
            vec![0.0, -1.0, 5.0],
            vec![0.0, 0.0, 7.0],
        ];
        let v = rg_eigenvalues(&a).unwrap();
        let mut re: Vec<f64> = v.iter().map(|x| x.0).collect();
        re.sort_by(f64::total_cmp);
        assert_eq!(re, [-1.0, 3.0, 7.0]);
        assert!(v.iter().all(|x| x.1 == 0.0));
    }

    #[test]
    fn rotation_gives_a_conjugate_pair() {
        let a = vec![vec![0.0, -2.0], vec![2.0, 0.0]];
        let v = rg_eigenvalues(&a).unwrap();
        assert_eq!(v, [(0.0, 2.0), (0.0, -2.0)]);
    }

    #[test]
    fn order_matches_values_given_in_another_order() {
        let a = vec![
            vec![1.0, 2.0, 0.5, 0.0],
            vec![-3.0, 0.5, 1.0, 2.0],
            vec![0.2, 0.0, -2.0, 1.0],
            vec![1.0, 1.0, 0.0, 4.0],
        ];
        let rg = rg_eigenvalues(&a).unwrap();
        let mut shuffled = rg.clone();
        shuffled.reverse();
        let order = rg_order(&a, &shuffled).unwrap();
        let back: Vec<(f64, f64)> = order.iter().map(|&j| shuffled[j]).collect();
        assert_eq!(back, rg);
        // The sum of the eigenvalues is the trace.
        let trace: f64 = (0..4).map(|i| a[i][i]).sum();
        let sum: f64 = rg.iter().map(|x| x.0).sum();
        assert!((sum - trace).abs() < 1e-12);
    }
}
