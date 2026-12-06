! needs: airutil.f spline.f userio.f
!
! Probe for AVL's GETCAM (airutil.f): camber line and thickness of an airfoil
! outline, on every airfoil and body file in the sample runs folder plus the
! small body files of tests/data/avl-quirks/bfile. Each file is read with READBL
! and passed to GETCAM five ways: LNORM true with NC = 50 (as INPUT does for
! AFILE and AIRFOIL), LNORM false with NC = 50 (as INPUT does for BFILE),
! LNORM true with NC = 0 (GETCAM's default, 30), NC = 2, and LNORM false with
! NC = 7.
!
! Output: one row per call: file ID, case (1-5), LNORM (0/1), NC given,
! NC returned, XC(1..NC), YC(1..NC), TC(1..NC). Messages that LEFIND or SINVRT
! print during a call come on their own lines just before its row.
program probe_getcam
  implicit none
  integer, parameter :: ibx = 500, nf = 40, ncase = 5
  character(len=48) :: files(nf) = [character(len=48) :: &
    'a1.dat', 'ag35.dat', 'ag36.dat', 'ag37.dat', 'ag38.dat', 'ag40d.dat', &
    'ag41d.dat', 'ag42d.dat', 'ag43d.dat', 'ag45c.dat', 'ag46c.dat', 'ag47c.dat', &
    'b737a.dat', 'b737ab.dat', 'b737b.dat', 'b737c.dat', 'b737d.dat', &
    'd8f0c.dat', 'd8f1c.dat', 'd8f2c.dat', 'd8f3c.dat', 'da00.dat', 'da01.dat', &
    'da02.dat', 'da03.dat', 'da04.dat', 'da05.dat', 'fuseBD.dat', 'fuseSupra.dat', &
    'ht22.dat', 'ht23.dat', 'n2412.dat', 'sd7037.dat', 'sub.dat', 'whitcomb.dat', &
    '../../../tests/data/avl-quirks/bfile/p2.dat', &
    '../../../tests/data/avl-quirks/bfile/p3.dat', &
    '../../../tests/data/avl-quirks/bfile/pod.dat', &
    '../../../tests/data/avl-quirks/bfile/pod2.dat', &
    '../../../tests/data/avl-quirks/bfile/foil.dat']
  logical :: lnorm(ncase) = [.true., .false., .true., .true., .false.]
  integer :: ncin(ncase) = [50, 50, 0, 2, 7]
  real :: xb(ibx, 1), yb(ibx, 1), x(ibx), y(ibx), xc(ibx), yc(ibx), tc(ibx)
  real :: xinl, xout, ybot, ytop
  integer :: iib(1), nbl, n, k, c, nc, ln
  character(len=80) :: name

  write (*, '(A)') '# GETCAM from AVL 3.52 airutil.f, on the sample airfoil and body files'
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
end program probe_getcam
