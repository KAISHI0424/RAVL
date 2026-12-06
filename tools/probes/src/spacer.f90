! needs: sgutil.f
!
! Probe for AVL's SPACER (sgutil.f): the normalized point spacing used for
! spanwise strips and body nodes.
!
! Output: one row per call: N, PSPACE, X(1..N).
program probe_spacer
  implicit none
  integer, parameter :: nn = 6, np = 21
  integer :: ns(nn) = [2, 3, 4, 5, 11, 33]
  real :: ps(np) = [0.0, 0.25, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, &
                    -0.25, -0.5, -1.0, -1.5, -2.0, -2.5, -3.0, -3.5, -4.0, &
                    1.0001, 2.9999]
  real :: x(64)
  integer :: i, j, k

  write (*, '(A)') '# SPACER(N, PSPACE, X) from AVL 3.52 sgutil.f'
  write (*, '(A)') '# columns: N, PSPACE, X(1) ... X(N)'
  do i = 1, nn
    do j = 1, np
      call spacer(ns(i), ps(j), x)
      write (*, '(I4, 100ES25.16E3)') ns(i), ps(j), (x(k), k = 1, ns(i))
    end do
  end do
end program probe_spacer
