! needs: airutil.f spline.f userio.f sgutil.f
!
! Probe for AVL's MAKEBODY (amake.f lines 630-705): the nodes as in probe
! body_nodes, then the body's length, surface area and volume. The
! number of nodes NVB = Nbody (capped at KLMAX = 101 with AVL's message),
! SPACER over NVB points with Bspace, end fractions pinned to 0 and 1, then
! each node from AKIMA on the thread line (XBOD, YBOD, TBOD) with the body's
! SCALE and TRANSLATE (RL, RADL). The thread line comes from READBL and GETCAM
! with LNORM false and 50 points, as INPUT's BFILE block makes it. The block
! is copied with the common-block arrays made local.
!
! Output: one row per shape and case: file ID, case ID, NVB, ELBDY, SRFBDY,
! VOLBDY. AVL's cap message comes on its own line before the row.
program probe_body_size
  implicit none
  integer, parameter :: ibx = 300, nf = 6, nc = 7, klmax = 101
  character(len=48) :: files(nf) = [character(len=48) :: &
    'fuseBD.dat', 'fuseSupra.dat', &
    '../../../tests/data/avl-quirks/bfile/pod.dat', &
    '../../../tests/data/avl-quirks/bfile/pod2.dat', &
    '../../../tests/data/avl-quirks/bfile/p3.dat', &
    '../../../tests/data/avl-quirks/bfile/foil.dat']
  integer :: nbodys(nc) = [10, 25, 2, 101, 150, 1, 13]
  real :: bspaces(nc) = [1.0, 2.0, 0.0, -2.0, 1.5, 1.0, 3.0]
  real :: scals(3, nc), trans(3, nc)
  real :: xb(ibx), yb(ibx), xbod(ibx), ybod(ibx), tbod(ibx)
  real :: xpt(klmax), fspace(klmax), rl(3, klmax), radl(klmax)
  real :: xyzscal(3), xyztran(3), bspace, xvb, yvb, tvb, dydx, drdx
  real :: xinl, xout, ybot, ytop, pi, volb, srfb, xbmn, xbmx, x0, x1, dx, r0, r1, dvol, ds, dsrf
  integer :: nl0, nl1
  integer :: nb, nbl, nblds, nbod, k, c, nvb, ivb, nspace
  character(len=80) :: aname

  scals = reshape([1.0, 1.0, 1.0, 2.0, 0.5, 1.5, 1.0, 1.0, 1.0, 0.8, 1.2, 0.9, &
                   1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, -1.0, 1.0], [3, nc])
  trans = reshape([0.0, 0.0, 0.0, -1.0, 0.7, 0.3, 0.0, 0.0, 0.0, 2.5, -1.5, -0.25, &
                   0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0], [3, nc])
  pi = 4.0*atan(1.0)
  write (*, '(A)') '# MAKEBODY of AVL 3.52 (amake.f): body length, area and volume, on body shapes through READBL and GETCAM'
  write (*, '(A)') '# columns: file ID, case ID, NVB, ELBDY, SRFBDY, VOLBDY'
  do k = 1, nf
    nblds = 1
    call readbl(trim(files(k)), ibx, nblds, xb, yb, nb, nbl, aname, xinl, xout, ybot, ytop)
    nbod = min(50, ibx)
    call getcam(xb, yb, nb, xbod, ybod, tbod, nbod, .false.)
    do c = 1, nc
      nvb = nbodys(c)
      bspace = bspaces(c)
      xyzscal = scals(:, c)
      xyztran = trans(:, c)
      if (nvb .gt. klmax) then
        write (*, *) '* MAKEBODY: Array overflow.  Increase KLMAX to', nvb
        nvb = klmax
      end if
      nspace = nvb
      call spacer(nspace, bspace, fspace)
      do ivb = 1, nvb
        xpt(ivb) = fspace(ivb)
      end do
      xpt(1) = 0.0
      xpt(nvb) = 1.0
      do ivb = 1, nvb
        xvb = xbod(1) + (xbod(nbod) - xbod(1))*xpt(ivb)
        call akima(xbod, ybod, nbod, xvb, yvb, dydx)
        rl(1, ivb) = xyztran(1) + xyzscal(1)*xvb
        rl(2, ivb) = xyztran(2)
        rl(3, ivb) = xyztran(3) + xyzscal(3)*yvb
        call akima(xbod, tbod, nbod, xvb, tvb, drdx)
        radl(ivb) = sqrt(xyzscal(2)*xyzscal(3))*0.5*tvb
      end do
      volb = 0.0
      srfb = 0.0
      xbmn = rl(1, 1)
      xbmx = xbmn
      do ivb = 1, nvb - 1
        nl0 = ivb
        nl1 = nl0 + 1
        x0 = rl(1, nl0)
        x1 = rl(1, nl1)
        dx = abs(x1 - x0)
        r0 = radl(nl0)
        r1 = radl(nl1)
        dvol = pi*dx*(r0**2 + r0*r1 + r1**2)/3.0
        ds = sqrt((r0 - r1)**2 + dx**2)
        dsrf = pi*ds*(r0 + r1)
        srfb = srfb + dsrf
        volb = volb + dvol
        xbmn = min(xbmn, x0, x1)
        xbmx = max(xbmx, x0, x1)
      end do
      write (*, '(I3, I3, I5, 3ES25.16E3)') k, c, nvb, xbmx - xbmn, srfb, volb
    end do
  end do
end program probe_body_size
