! needs: airutil.f spline.f userio.f
!
! Probe for AVL's LEFIND and NORMIT (airutil.f) on every airfoil file the
! samples use: read with READBL, splined like GETCAM (SCALC, SEGSPL), leading
! edge found with LEFIND, then normalized to unit chord with NORMIT.
!
! Output: one row per file: ID, N, SLE (from LEFIND), SLE (after NORMIT),
! X(1..N), Y(1..N) as read, then X(1..N), Y(1..N), S(1..N) after NORMIT.
! LEFIND prints "** LEFIND: Leading edge not found." before the row of a file
! where its Newton iteration failed.
program probe_lefind_normit
  implicit none
  integer, parameter :: ibx = 500, nf = 24
  character(len=12) :: files(nf) = [character(len=12) :: &
    'a1.dat', 'ag35.dat', 'ag36.dat', 'ag37.dat', 'ag38.dat', 'ag40d.dat', &
    'ag41d.dat', 'ag42d.dat', 'ag43d.dat', 'ag45c.dat', 'ag46c.dat', 'ag47c.dat', &
    'd8f0c.dat', 'd8f1c.dat', 'd8f2c.dat', 'd8f3c.dat', 'da00.dat', 'da02.dat', &
    'da03.dat', 'da04.dat', 'da05.dat', 'ht22.dat', 'sd7037.dat', 'whitcomb.dat']
  real :: xb(ibx, 1), yb(ibx, 1), x0(ibx), y0(ibx), xp(ibx), yp(ibx), s(ibx)
  real :: xinl, xout, ybot, ytop, sle, sle0
  integer :: iib(1), nbl, n, k
  character(len=80) :: name

  write (*, '(A)') '# LEFIND and NORMIT from AVL 3.52 airutil.f, on the sample airfoil files'
  write (*, '(A)') '# columns: ID, N, SLE, SLE normalized, X(1..N), Y(1..N), X, Y, S normalized'
  do k = 1, nf
    call readbl(trim(files(k)), ibx, 1, xb, yb, iib, nbl, name, xinl, xout, ybot, ytop)
    n = iib(1)
    x0(1:n) = xb(1:n, 1)
    y0(1:n) = yb(1:n, 1)
    call scalc(xb, yb, s, n)
    call segspl(xb, xp, s, n)
    call segspl(yb, yp, s, n)
    call lefind(sle, xb, xp, yb, yp, s, n)
    sle0 = sle
    call normit(sle, xb, xp, yb, yp, s, n)
    write (*, '(I3, I5, 2000ES25.16E3)') k, n, sle0, sle, x0(1:n), y0(1:n), &
      xb(1:n, 1), yb(1:n, 1), s(1:n)
  end do
end program probe_lefind_normit
