//! Eigenvalues of the state-space system (replaces AVL's `EIGSOL` and its
//! EISPACK `RG` call with `faer`'s general eigensolver).

use crate::sysmat::NSYS;

/// AVL's tolerance on eigenvalue size (`ETOL` in the MODE menu): an
/// eigenvalue smaller than `ETOL * V / Bref` (in dimensional units) is a
/// neutral mode of the position and heading states and is not kept.
pub const ETOL: f64 = 1.0e-5;

/// A complex eigenvalue: real part (1/s) and imaginary part (rad/s).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eigenvalue {
    /// Real part, 1/s.
    pub re: f64,
    /// Imaginary part, rad/s.
    pub im: f64,
}

/// Why the eigenvalues could not be computed.
#[derive(Debug, Clone, PartialEq)]
pub struct EigenError(pub String);

/// The eigenvalues of `a` that AVL keeps: those with
/// `re^2 + im^2 >= (ETOL * vee / (bref * unitl))^2`, as `EIGSOL` filters
/// them. Their order is `faer`'s, not EISPACK's; complex pairs come with
/// both signs of the imaginary part.
///
/// # Errors
/// When `faer`'s eigensolver does not converge.
// Ported from AVL 3.52 amode.f: EIGSOL (eigenvalues; EISPACK RG replaced by faer)
pub fn eigenvalues(
    a: &[[f64; NSYS]; NSYS],
    vee: f64,
    bref: f64,
    unitl: f64,
) -> Result<Vec<Eigenvalue>, EigenError> {
    let m = faer::Mat::<f64>::from_fn(NSYS, NSYS, |i, j| a[i][j]);
    let values = m
        .eigenvalues()
        .map_err(|e| EigenError(format!("eigenvalues did not converge: {e:?}")))?;
    let brefd = bref * unitl;
    let etolsq = (ETOL * vee / brefd) * (ETOL * vee / brefd);
    Ok(values
        .into_iter()
        .map(|c| Eigenvalue { re: c.re, im: c.im })
        .filter(|e| e.re * e.re + e.im * e.im >= etolsq)
        .collect())
}

/// A complex number (an eigenvector component).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Complex {
    /// Real part.
    pub re: f64,
    /// Imaginary part.
    pub im: f64,
}

/// A kept eigenvalue and its eigenvector (state order of `sysmat::je`).
#[derive(Debug, Clone, PartialEq)]
pub struct Mode {
    /// The eigenvalue.
    pub value: Eigenvalue,
    /// Its eigenvector, of unit 2-norm. The two modes of a conjugate pair
    /// have conjugate vectors, as `EIGSOL` stores them (it builds both
    /// from RG's one real/imaginary column pair).
    pub vector: [Complex; NSYS],
}

/// The eigenvalues AVL keeps (as [`eigenvalues`] filters them) with their
/// eigenvectors, as `EIGSOL` stores `EVAL` and `EVEC`. The vectors are
/// scaled to unit 2-norm (EISPACK's RG leaves them unscaled, so AVL's
/// scale differs by a complex factor per mode). Order as `faer` returns
/// the eigenvalues.
///
/// # Errors
/// When `faer`'s eigensolver does not converge or returns a zero vector.
// Ported from AVL 3.52 amode.f: EIGSOL (eigenvectors; EISPACK RG replaced by faer)
pub fn eigenmodes(
    a: &[[f64; NSYS]; NSYS],
    vee: f64,
    bref: f64,
    unitl: f64,
) -> Result<Vec<Mode>, EigenError> {
    let m = faer::Mat::<f64>::from_fn(NSYS, NSYS, |i, j| a[i][j]);
    let evd = m
        .eigen()
        .map_err(|e| EigenError(format!("eigenvectors did not converge: {e:?}")))?;
    let (u, s) = (evd.U(), evd.S().column_vector());
    let brefd = bref * unitl;
    let etolsq = (ETOL * vee / brefd) * (ETOL * vee / brefd);
    let column = |j: usize| -> Result<[Complex; NSYS], EigenError> {
        let norm = (0..NSYS)
            .map(|i| u[(i, j)].re * u[(i, j)].re + u[(i, j)].im * u[(i, j)].im)
            .sum::<f64>()
            .sqrt();
        if !(norm > 0.0 && norm.is_finite()) {
            return Err(EigenError(format!("eigenvector {j} has norm {norm}")));
        }
        Ok(std::array::from_fn(|i| Complex {
            re: u[(i, j)].re / norm,
            im: u[(i, j)].im / norm,
        }))
    };
    let mut modes = Vec::new();
    for j in 0..NSYS {
        let value = Eigenvalue {
            re: s[j].re,
            im: s[j].im,
        };
        if value.re * value.re + value.im * value.im < etolsq {
            continue;
        }
        let mut vector = column(j)?;
        if value.im == 0.0 {
            // A real eigenvalue: EIGSOL stores RG's real vector. Turn
            // faer's vector so its largest component is real, then drop
            // the round-off left in the imaginary parts.
            let big = vector
                .iter()
                .copied()
                .max_by(|x, y| x.re.hypot(x.im).total_cmp(&y.re.hypot(y.im)))
                .unwrap_or(Complex { re: 1.0, im: 0.0 });
            let r = big.re.hypot(big.im);
            let (pr, pi) = (big.re / r, -big.im / r);
            for c in &mut vector {
                *c = Complex {
                    re: c.re * pr - c.im * pi,
                    im: 0.0,
                };
            }
        } else if value.im < 0.0 {
            // EIGSOL builds the negative-frequency vector as the conjugate
            // of its partner's.
            if let Some(k) = (0..NSYS).find(|&k| s[k].re == value.re && s[k].im == -value.im) {
                vector = column(k)?.map(|c| Complex {
                    re: c.re,
                    im: -c.im,
                });
            }
        }
        modes.push(Mode { value, vector });
    }
    Ok(modes)
}

/// The text of AVL's eigenvalue file (`EIGOUT`, the MODE menu's `W`
/// command): `# <title>` (the title padded to AVL's 80 characters), `# `,
/// `#   Run case     Eigenvalue`, then one line `I7, 2G18.8` per
/// eigenvalue, run case by run case in the order given.
// Ported from AVL 3.52 amode.f: EIGOUT
pub fn eig_file(title: &str, runs: &[(usize, Vec<Eigenvalue>)]) -> String {
    use ravl_io::fortran_fmt::{fortran_g, fortran_i};
    let title: String = title.chars().take(80).collect();
    let mut out = format!("# {title:<80}\n# \n#   Run case     Eigenvalue\n");
    for (run, values) in runs {
        for e in values {
            out.push(' ');
            out.push_str(&fortran_i(*run as i64, 7));
            out.push_str(&fortran_g(e.re, 18, 8));
            out.push_str(&fortran_g(e.im, 18, 8));
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{ETOL, eigenvalues};
    use crate::sysmat::NSYS;

    /// A block-diagonal system: a damped oscillator (-1 +- 2i), real
    /// values 3 and -0.5, and zeros. The zeros and a value just below
    /// AVL's tolerance are dropped; one just above it is kept.
    #[test]
    fn known_values_and_the_tolerance() {
        let (vee, bref, unitl) = (40.0, 8.0, 0.5);
        let tol = ETOL * vee / (bref * unitl);
        let mut a = [[0.0; NSYS]; NSYS];
        a[0][0] = -1.0;
        a[0][1] = 2.0;
        a[1][0] = -2.0;
        a[1][1] = -1.0;
        a[2][2] = 3.0;
        a[3][3] = -0.5;
        a[4][4] = 0.99 * tol;
        a[5][5] = -1.01 * tol;
        let mut got: Vec<(f64, f64)> = eigenvalues(&a, vee, bref, unitl)
            .unwrap()
            .iter()
            .map(|e| (e.re, e.im))
            .collect();
        got.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.total_cmp(&y.1)));
        let want = [
            (-1.0, -2.0),
            (-1.0, 2.0),
            (-0.5, 0.0),
            (-1.01 * tol, 0.0),
            (3.0, 0.0),
        ];
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, w) in got.iter().zip(want) {
            assert!(
                (g.0 - w.0).abs() <= 1e-14 && (g.1 - w.1).abs() <= 1e-14,
                "{got:?}"
            );
        }
    }
}
