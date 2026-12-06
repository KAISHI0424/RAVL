! needs: sgutil.f
!
! Probe for AVL's CSPACER (sgutil.f): chordwise positions of panel edges,
! vortices, sources and control points.
!
! Output: one row per call: NVC, CSPACE, CLAF, XPT(1..NVC+1), XVR(1..NVC),
! XSR(1..NVC), XCP(1..NVC).
program probe_cspacer
  implicit none
  integer, parameter :: nn = 7, np = 15, nc = 4
  integer :: ns(nn) = [0, 1, 2, 3, 5, 8, 12]
  real :: ps(np) = [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, &
                    -0.5, -1.0, -1.5, -2.0, -2.5, -3.0, -3.5]
  real :: cs(nc) = [1.0, 0.8, 1.2, 0.0]
  real :: xpt(32), xvr(32), xsr(32), xcp(32)
  integer :: i, j, l, k, n

  write (*, '(A)') '# CSPACER(NVC, CSPACE, CLAF, XPT, XVR, XSR, XCP) from AVL 3.52 sgutil.f'
  write (*, '(A)') '# columns: NVC, CSPACE, CLAF, XPT(1..NVC+1), XVR(1..NVC), XSR(1..NVC), XCP(1..NVC)'
  do i = 1, nn
    do j = 1, np
      do l = 1, nc
        n = ns(i)
        call cspacer(n, ps(j), cs(l), xpt, xvr, xsr, xcp)
        write (*, '(I4, 200ES25.16E3)') n, ps(j), cs(l), (xpt(k), k = 1, n + 1), &
          (xvr(k), k = 1, n), (xsr(k), k = 1, n), (xcp(k), k = 1, n)
      end do
    end do
  end do
end program probe_cspacer
