! needs: aic.f
!
! Probe for AVL's VORVELC (aic.f): velocity at a field point induced by a
! horseshoe vortex of unit strength (bound leg from 1 to 2, trailing legs to
! x = +infinity), with Prandtl-Glauert scaling BETA and Leishman core RCORE.
!
! Output: one row per call:
!   X Y Z LBOUND(0/1) X1 Y1 Z1 X2 Y2 Z2 BETA RCORE U V W
! A field point on a trailing-leg line with RCORE = 0 gives NaN, as in AVL.
program probe_vorvelc
  implicit none
  real :: p(3), a(3), b(3), beta, rcore
  real :: betas(3) = [1.0, 0.6, 0.3]
  real :: cores(4) = [0.0, 1.0e-4, 0.05, 0.5]
  integer(8) :: seed
  integer :: i, k

  write (*, '(A)') '# VORVELC from AVL 3.52 aic.f, unit circulation'
  write (*, '(A)') '# columns: X Y Z LBOUND X1 Y1 Z1 X2 Y2 Z2 BETA RCORE U V W'

  ! A plain unswept bound leg from y = -1 to y = 1, at Mach 0 and 0.8.
  call out([1.0, 0.0, 0.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.0)
  call out([1.0, 0.0, 0.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 0.6, 0.0)
  call out([-1.0, 0.0, 0.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.0)
  call out([0.0, 0.0, 1.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.0)
  call out([0.0, 0.0, -1.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 0.6, 0.0)
  ! The same without the bound leg.
  call out([1.0, 0.0, 0.0], .false., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.0)
  call out([0.0, 0.0, 1.0], .false., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 0.6, 0.0)
  ! Field point on the bound leg (A x B = 0): bound leg skipped.
  call out([0.0, 0.0, 0.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.0)
  call out([0.0, 0.5, 0.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 1.0e-4)
  ! On the bound leg's line, outside the segment.
  call out([0.0, 3.0, 0.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.0)
  ! At an endpoint (|A| = 0 or |B| = 0): that leg and the bound leg skipped.
  call out([0.0, -1.0, 0.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.0)
  call out([0.0, 1.0, 0.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 0.6, 0.0)
  ! Degenerate segment (both endpoints equal).
  call out([1.0, 0.5, 0.2], .true., [0.0, 0.0, 0.0], [0.0, 0.0, 0.0], 1.0, 0.0)
  call out([1.0, 0.5, 0.2], .true., [0.3, 0.2, 0.1], [0.3, 0.2, 0.1], 0.6, 0.05)
  ! On a trailing-leg line, downstream and upstream of its start, with and
  ! without a core (no core: 0/0 or 2/0 in AVL, giving NaN).
  call out([2.0, -1.0, 0.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 1.0e-4)
  call out([-2.0, 1.0, 0.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 1.0e-4)
  call out([2.0, -1.0, 0.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.0)
  call out([-2.0, 1.0, 0.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.0)
  ! Inside and near the core of the bound leg.
  call out([0.01, 0.0, 0.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.0)
  call out([0.01, 0.0, 0.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.05)
  call out([0.01, 0.0, 0.0], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.5)
  call out([0.0, 0.0, 1.0e-6], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 0.6, 1.0e-4)
  ! Mirror-image field points (y -> -y) and a reversed segment.
  call out([0.5, 0.3, 0.2], .true., [0.1, 0.2, 0.0], [0.2, 1.2, 0.1], 1.0, 1.0e-4)
  call out([0.5, -0.3, 0.2], .true., [0.2, -1.2, 0.1], [0.1, -0.2, 0.0], 1.0, 1.0e-4)
  call out([0.5, 0.3, 0.2], .true., [0.2, 1.2, 0.1], [0.1, 0.2, 0.0], 1.0, 1.0e-4)
  ! Far away, and a very short segment.
  call out([1.0e6, 2.0e5, -3.0e5], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.0)
  call out([-1.0e6, 0.0, 1.0e6], .true., [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 0.6, 1.0e-4)
  call out([1.0, 0.0, 0.0], .true., [0.0, -1.0e-8, 0.0], [0.0, 1.0e-8, 0.0], 1.0, 0.0)
  ! Swept and dihedral bound legs, a vertical (fin) leg and large coordinates.
  call out([2.0, 0.7, 0.4], .true., [0.5, 0.0, 0.0], [1.5, 2.0, 0.35], 1.0, 1.0e-4)
  call out([2.0, 0.0, 0.5], .true., [3.0, 0.0, 0.0], [3.4, 0.0, 1.0], 0.6, 0.02)
  call out([120.0, 35.0, -4.0], .true., [100.0, 30.0, -5.0], [104.0, 40.0, -3.0], 0.3, 0.05)

  ! Pseudo-random cases (fixed seed, so the output is stable).
  seed = 2718281_8
  do i = 1, 80
    do k = 1, 3
      p(k) = 2.0 * rnd()
      a(k) = 2.0 * rnd()
      b(k) = 2.0 * rnd()
    end do
    beta = betas(mod(i, 3) + 1)
    rcore = cores(mod(i, 4) + 1)
    call out(p, mod(i, 5) /= 0, a, b, beta, rcore)
  end do

contains

  real function rnd()
    ! Park-Miller generator (no integer overflow), values in (-1, 1).
    seed = mod(seed * 48271_8, 2147483647_8)
    rnd = 2.0 * real(seed) / 2147483647.0 - 1.0
  end function rnd

  subroutine out(f, lbound, r1, r2, bet, rc)
    real, intent(in) :: f(3), r1(3), r2(3), bet, rc
    logical, intent(in) :: lbound
    real :: u, v, w, flag
    call vorvelc(f(1), f(2), f(3), lbound, r1(1), r1(2), r1(3), r2(1), r2(2), r2(3), &
                 bet, u, v, w, rc)
    flag = 0.0
    if (lbound) flag = 1.0
    write (*, '(15ES25.16E3)') f, flag, r1, r2, bet, rc, u, v, w
  end subroutine out

end program probe_vorvelc
