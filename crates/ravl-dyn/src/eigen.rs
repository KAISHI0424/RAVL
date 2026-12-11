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
