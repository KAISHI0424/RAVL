! needs: airutil.f spline.f userio.f sgutil.f
!
! Probe for the node block of AVL's MAKEBODY (amake.f lines 630-680): the
! number of nodes NVB = Nbody (capped at KLMAX = 101 with AVL's message),
! SPACER over NVB points with Bspace, end fractions pinned to 0 and 1, then
! each node from AKIMA on the thread line (XBOD, YBOD, TBOD) with the body's
! SCALE and TRANSLATE (RL, RADL). The thread line comes from READBL and GETCAM
! with LNORM false and 50 points, as INPUT's BFILE block makes it. The block
! is copied with the common-block arrays made local.
!
! Output: one row per shape and case: file ID, case ID, NVB, then
! RL(1,1..NVB), RL(2,1..NVB), RL(3,1..NVB), RADL(1..NVB). AVL's cap message
! comes on its own line before the row.
program probe_body_nodes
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
  real :: xinl, xout, ybot, ytop
  integer :: nb, nbl, nblds, nbod, k, c, nvb, ivb, nspace
  character(len=80) :: aname

  scals = reshape([1.0, 1.0, 1.0, 2.0, 0.5, 1.5, 1.0, 1.0, 1.0, 0.8, 1.2, 0.9, &
                   1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, -1.0, 1.0], [3, nc])
  trans = reshape([0.0, 0.0, 0.0, -1.0, 0.7, 0.3, 0.0, 0.0, 0.0, 2.5, -1.5, -0.25, &
                   0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0], [3, nc])
  write (*, '(A)') '# MAKEBODY node block of AVL 3.52 (amake.f), on body shapes through READBL and GETCAM'
  write (*, '(A)') '# columns: file ID, case ID, NVB, RL(1,:), RL(2,:), RL(3,:), RADL(:)'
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
      write (*, '(I3, I3, I5, 2000ES25.16E3)') k, c, nvb, rl(1, 1:nvb), rl(2, 1:nvb), &
        rl(3, 1:nvb), radl(1:nvb)
    end do
  end do
end program probe_body_nodes
