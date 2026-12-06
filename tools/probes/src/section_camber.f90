! needs: airutil.f spline.f userio.f sgutil.f
!
! Probe for the camber block of AVL's INPUT (ainput.f) for an AFILE or AIRFOIL
! section: GETCAM with LNORM true and NIN = 50 points, then AKIMA for the
! camber slope (SASEC), thickness (TASEC) and the outline (XLASEC, ZLASEC,
! XUASEC, ZUASEC) at the x/c range's 50 stations (XASEC), then NRMLIZ on XASEC.
! The block is copied from ainput.f lines 780-799 with the section arrays made
! one-dimensional. Each airfoil file in the sample runs folder (bodies left
! out), plus the BFILE scenarios' foil.dat, is run with six x/c ranges: full,
! two partial ones, a short one, a single point and a reversed one.
!
! Output: one row per file and range: file ID, range ID, XFMIN, XFMAX, then
! XASEC, SASEC, TASEC, XLASEC, ZLASEC, XUASEC, ZUASEC (50 values each).
! Messages that LEFIND or SINVRT print come on their own lines before the row.
program probe_section_camber
  implicit none
  integer, parameter :: ibx = 500, nf = 34, nr = 6, nsec = 50
  character(len=48) :: files(nf) = [character(len=48) :: &
    'a1.dat', 'ag35.dat', 'ag36.dat', 'ag37.dat', 'ag38.dat', 'ag40d.dat', &
    'ag41d.dat', 'ag42d.dat', 'ag43d.dat', 'ag45c.dat', 'ag46c.dat', 'ag47c.dat', &
    'b737a.dat', 'b737ab.dat', 'b737b.dat', 'b737c.dat', 'b737d.dat', &
    'd8f0c.dat', 'd8f1c.dat', 'd8f2c.dat', 'd8f3c.dat', 'da00.dat', 'da01.dat', &
    'da02.dat', 'da03.dat', 'da04.dat', 'da05.dat', &
    'ht22.dat', 'ht23.dat', 'n2412.dat', 'sd7037.dat', 'sub.dat', 'whitcomb.dat', &
    '../../../tests/data/avl-quirks/bfile/foil.dat']
  real :: xfmins(nr) = [0.0, 0.2, 0.0, 0.45, 0.3, 0.8]
  real :: xfmaxs(nr) = [1.0, 0.8, 0.6, 0.55, 0.3, 0.2]
  real :: xb(ibx, 1), yb(ibx, 1), xin(ibx), yin(ibx), tin(ibx)
  real :: xasec(nsec), sasec(nsec), tasec(nsec)
  real :: xlasec(nsec), zlasec(nsec), xuasec(nsec), zuasec(nsec)
  real :: xinl, xout, ybot, ytop, xfmin, xfmax, xf, dummy, zc
  integer :: iib(1), nbl, nb, k, r, i, nin, nasec
  character(len=80) :: name

  write (*, '(A)') '# AFILE/AIRFOIL camber block of AVL 3.52 INPUT (ainput.f), on the sample airfoil files'
  write (*, '(A)') '# columns: file ID, range ID, XFMIN, XFMAX, XASEC, SASEC, TASEC, XLASEC, ZLASEC, XUASEC, ZUASEC (50 each)'
  do k = 1, nf
    do r = 1, nr
      call readbl(trim(files(k)), ibx, 1, xb, yb, iib, nbl, name, xinl, xout, ybot, ytop)
      nb = iib(1)
      xfmin = xfmins(r)
      xfmax = xfmaxs(r)
      nin = min(50, ibx)
      call getcam(xb, yb, nb, xin, yin, tin, nin, .true.)
      nasec = nin
      do i = 1, nin
        xf = xfmin + (xfmax - xfmin)*float(i - 1)/float(nasec - 1)
        xasec(i) = xin(1) + xf*(xin(nin) - xin(1))
        call akima(xin, yin, nin, xasec(i), dummy, sasec(i))
        call akima(xin, tin, nin, xasec(i), tasec(i), dummy)
        call akima(xin, yin, nin, xasec(i), zc, dummy)
        xlasec(i) = xasec(i)
        xuasec(i) = xasec(i)
        zlasec(i) = zc - 0.5*tasec(i)
        zuasec(i) = zc + 0.5*tasec(i)
      end do
      call nrmliz(nasec, xasec)
      write (*, '(I3, I3, 2ES25.16E3, 2000ES25.16E3)') k, r, xfmin, xfmax, &
        xasec, sasec, tasec, xlasec, zlasec, xuasec, zuasec
    end do
  end do
end program probe_section_camber
