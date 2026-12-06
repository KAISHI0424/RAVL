! needs: airutil.f spline.f userio.f sgutil.f
!
! Probe for MAKESURF's camber slope at a chord fraction between two sections
! (amake.f lines 517-528): AKIMA on each section's XASEC/SASEC at XC, blended
! by the span fraction FC and the chord ratios:
!   SLOPE = (1-FC)*(CHORDL/CHORDC)*SLOPEL + FC*(CHORDR/CHORDC)*SLOPER
! The sections' arrays are made as INPUT makes them: the default flat section
! (ainput.f 608-614), NACA 4-digit (676-701 and NRMLIZ) and AFILE (780-799).
!
! Output: one row per call: pair ID, FC, CHORDL, CHORDR, CHORDC, XC, SLOPE.
program probe_camber_slope
  implicit none
  integer, parameter :: ibx = 300, nsecs = 7, npair = 6, nfc = 4, nch = 3, nxc = 9
  real :: xasec(ibx, nsecs), sasec(ibx, nsecs)
  integer :: nasec(nsecs)
  ! Sections: 1 flat, 2 NACA 2412, 3 NACA 0012, 4 NACA 4415 over x/c 0.1-0.9,
  ! 5 AFILE sd7037, 6 AFILE ag35 over x/c 0.2-0.8, 7 NACA 6409.
  integer :: pairs(2, npair) = reshape([1, 2, 3, 4, 5, 6, 2, 5, 1, 1, 7, 3], [2, npair])
  real :: fcs(nfc) = [0.0, 0.3, 0.75, 1.0]
  real :: chs(3, nch) = reshape([1.0, 1.0, 1.0, 2.0, 1.0, 1.4, 0.5, 1.5, 0.8], [3, nch])
  real :: xcs(nxc) = [0.0, 0.01, 0.1, 0.25, 0.4, 0.5, 0.75, 0.97, 1.0]
  integer :: ip, jf, jc, jx, isl, isr
  real :: fc, chordl, chordr, chordc, xc, slopel, sloper, dsdx, slope

  call flat_section(1)
  call naca_section(2, 2412, 0.0, 1.0)
  call naca_section(3, 12, 0.0, 1.0)
  call naca_section(4, 4415, 0.1, 0.9)
  call afile_section(5, 'sd7037.dat', 0.0, 1.0)
  call afile_section(6, 'ag35.dat', 0.2, 0.8)
  call naca_section(7, 6409, 0.0, 1.0)

  write (*, '(A)') '# MAKESURF camber slope between two sections (AVL 3.52 amake.f 517-528)'
  write (*, '(A)') '# columns: pair ID, FC, CHORDL, CHORDR, CHORDC, XC, SLOPE'
  do ip = 1, npair
    isl = pairs(1, ip)
    isr = pairs(2, ip)
    do jf = 1, nfc
      do jc = 1, nch
        do jx = 1, nxc
          fc = fcs(jf)
          chordl = chs(1, jc)
          chordr = chs(2, jc)
          chordc = chs(3, jc)
          xc = xcs(jx)
          call akima(xasec(1, isl), sasec(1, isl), nasec(isl), xc, slopel, dsdx)
          call akima(xasec(1, isr), sasec(1, isr), nasec(isr), xc, sloper, dsdx)
          slope = (1.-fc)*(chordl/chordc)*slopel + fc*(chordr/chordc)*sloper
          write (*, '(I3, 6ES25.16E3)') ip, fc, chordl, chordr, chordc, xc, slope
        end do
      end do
    end do
  end do

contains

  subroutine flat_section(isec)
    integer, intent(in) :: isec
    nasec(isec) = 2
    xasec(1, isec) = 0.0
    xasec(2, isec) = 1.0
    sasec(1, isec) = 0.0
    sasec(2, isec) = 0.0
  end subroutine flat_section

  subroutine naca_section(isec, ides, xfmin, xfmax)
    integer, intent(in) :: isec, ides
    real, intent(in) :: xfmin, xfmax
    integer :: icam, ipos, i
    real :: c, p, xf, slp
    icam = ides/1000
    ipos = (ides - 1000*icam)/100
    c = float(icam)/100.0
    p = float(ipos)/10.0
    nasec(isec) = min(50, ibx)
    do i = 1, nasec(isec)
      xf = xfmin + (xfmax - xfmin)*float(i - 1)/float(nasec(isec) - 1)
      if (xf .lt. p) then
        slp = c*2.0*(p - xf)/p**2
      else if (xf .gt. p) then
        slp = c*2.0*(p - xf)/(1.0 - p)**2
      else
        slp = 0
      end if
      xasec(i, isec) = xf
      sasec(i, isec) = slp
    end do
    call nrmliz(nasec(isec), xasec(1, isec))
  end subroutine naca_section

  subroutine afile_section(isec, fname, xfmin, xfmax)
    integer, intent(in) :: isec
    character(len=*), intent(in) :: fname
    real, intent(in) :: xfmin, xfmax
    real :: xb(ibx, 1), yb(ibx, 1), xin(ibx), yin(ibx), tin(ibx)
    real :: xinl, xout, ybot, ytop, xf, dummy
    integer :: iib(1), nbl, nb, nin, i
    character(len=80) :: name
    call readbl(fname, ibx, 1, xb, yb, iib, nbl, name, xinl, xout, ybot, ytop)
    nb = iib(1)
    nin = min(50, ibx)
    call getcam(xb, yb, nb, xin, yin, tin, nin, .true.)
    nasec(isec) = nin
    do i = 1, nin
      xf = xfmin + (xfmax - xfmin)*float(i - 1)/float(nasec(isec) - 1)
      xasec(i, isec) = xin(1) + xf*(xin(nin) - xin(1))
      call akima(xin, yin, nin, xasec(i, isec), dummy, sasec(i, isec))
    end do
    call nrmliz(nasec(isec), xasec(1, isec))
  end subroutine afile_section

end program probe_camber_slope
