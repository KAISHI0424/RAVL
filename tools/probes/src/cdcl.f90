! needs: cdcl.f
!
! Probe for AVL's CDCL (cdcl.f): profile drag CD and dCD/dCL from the 3-point
! CD(CL) polar (CLneg CDneg CLmin CDmin CLpos CDpos), in all four regions.
!
! Output: one row per call: POLAR(1:6) CL CD CD_CL.
! For a polar whose CL values are out of order, AVL first prints
! " * CDCL: input CL data out of order" and returns CD = CD_CL = 0.
program probe_cdcl
  implicit none
  real :: polars(6, 9)
  real :: p(6), cl
  integer :: i, k

  polars(:, 1) = [-0.5, 0.05, 0.3, 0.008, 1.5, 0.05]    ! testcdcl samples
  polars(:, 2) = [-0.4, 0.06, 0.3, 0.010, 1.2, 0.06]
  polars(:, 3) = [-1.0, 0.02, 0.0, 0.006, 1.0, 0.02]    ! symmetric
  polars(:, 4) = [-0.2, 0.0, 0.1, 0.0, 0.9, 0.0]        ! zero drag
  polars(:, 5) = [0.1, 0.01, 0.2, 0.02, 0.3, 0.005]     ! CDmin above the others
  polars(:, 6) = [-1.0e3, 5.0, 1.0e-3, 1.0e-6, 2.0e3, 7.0]
  polars(:, 7) = [0.3, 0.05, 0.3, 0.008, 1.5, 0.05]     ! CLneg = CLmin: out of order
  polars(:, 8) = [-0.5, 0.05, 1.5, 0.008, 1.5, 0.05]    ! CLpos = CLmin: out of order
  polars(:, 9) = [1.5, 0.05, 0.3, 0.008, -0.5, 0.05]    ! reversed: out of order

  write (*, '(A)') '# CDCL from AVL 3.52 cdcl.f'
  write (*, '(A)') '# columns: CLneg CDneg CLmin CDmin CLpos CDpos CL CD CD_CL'

  do i = 1, 9
    p = polars(:, i)
    ! The three break points exactly, and values just next to them.
    call out(p, p(1))
    call out(p, p(3))
    call out(p, p(5))
    call out(p, p(1) - 1.0e-12)
    call out(p, p(3) - 1.0e-12)
    call out(p, p(5) - 1.0e-12)
    call out(p, p(3) + 1.0e-12)
    ! A sweep from well below the negative stall to well above the positive one.
    do k = 0, 40
      cl = p(1) - 1.0 + (p(5) - p(1) + 2.0) * real(k) / 40.0
      if (i >= 7) cl = -2.0 + 4.0 * real(k) / 40.0
      call out(p, cl)
    end do
  end do

contains

  subroutine out(pol, c)
    real, intent(in) :: pol(6), c
    real :: cd, cd_cl
    call cdcl(pol, c, cd, cd_cl)
    write (*, '(9ES25.16E3)') pol, c, cd, cd_cl
  end subroutine out

end program probe_cdcl
