! needs: airutil.f spline.f userio.f
!
! Probe for AVL's GETCAM (airutil.f) on awkward outlines, the scenario files
! in tests/data/avl-quirks/getcam/: a repeated nose point and a repeated
! upper-surface point (SEGSPL segment breaks), an open trailing edge, lower
! surface first, a circle, a very thin section, a large (x70) outline, a
! section rotated 30 degrees, a 5-point outline and a reflexed one.
! Each file is read with READBL
! and passed to GETCAM five ways: LNORM true with NC = 50 (as INPUT does for
! AFILE and AIRFOIL), LNORM false with NC = 50 (as INPUT does for BFILE),
! LNORM true with NC = 0 (GETCAM's default, 30), NC = 2, and LNORM false with
! NC = 7.
!
! Output: one row per call: file ID, case (1-5), LNORM (0/1), NC given,
! NC returned, XC(1..NC), YC(1..NC), TC(1..NC). Messages that LEFIND or SINVRT
! print during a call come on their own lines just before its row.
program probe_getcam_awkward
  implicit none
  integer, parameter :: ibx = 500, nf = 10, ncase = 5
  character(len=56) :: files(nf) = [character(len=56) :: &
    '../../../tests/data/avl-quirks/getcam/corner.dat', &
    '../../../tests/data/avl-quirks/getcam/open_te.dat', &
    '../../../tests/data/avl-quirks/getcam/lower_first.dat', &
    '../../../tests/data/avl-quirks/getcam/circle.dat', &
    '../../../tests/data/avl-quirks/getcam/thin.dat', &
    '../../../tests/data/avl-quirks/getcam/large.dat', &
    '../../../tests/data/avl-quirks/getcam/rotated.dat', &
    '../../../tests/data/avl-quirks/getcam/coarse.dat', &
    '../../../tests/data/avl-quirks/getcam/reflex.dat', &
    '../../../tests/data/avl-quirks/getcam/upper_corner.dat']
  logical :: lnorm(ncase) = [.true., .false., .true., .true., .false.]
  integer :: ncin(ncase) = [50, 50, 0, 2, 7]
  real :: xb(ibx, 1), yb(ibx, 1), x(ibx), y(ibx), xc(ibx), yc(ibx), tc(ibx)
  real :: xinl, xout, ybot, ytop
  integer :: iib(1), nbl, n, k, c, nc, ln
  character(len=80) :: name

  write (*, '(A)') '# GETCAM from AVL 3.52 airutil.f, on the awkward scenario outlines'
  write (*, '(A)') '# columns: file ID, case, LNORM, NC given, NC returned, XC(1..NC), YC(1..NC), TC(1..NC)'
  do k = 1, nf
    call readbl(trim(files(k)), ibx, 1, xb, yb, iib, nbl, name, xinl, xout, ybot, ytop)
    n = iib(1)
    do c = 1, ncase
      x(1:n) = xb(1:n, 1)
      y(1:n) = yb(1:n, 1)
      nc = ncin(c)
      call getcam(x, y, n, xc, yc, tc, nc, lnorm(c))
      ln = 0
      if (lnorm(c)) ln = 1
      write (*, '(I3, I3, I3, I4, I4, 2000ES25.16E3)') k, c, ln, ncin(c), nc, &
        xc(1:nc), yc(1:nc), tc(1:nc)
    end do
  end do
end program probe_getcam_awkward
