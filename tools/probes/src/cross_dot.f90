! needs: aic.f
!
! Probe for AVL's CROSS and DOT (aic.f): the 3-vector cross and dot products.
!
! Output: one row per vector pair: U(1:3), V(1:3), W = U x V (1:3), U . V.
program probe_cross_dot
  implicit none
  real :: u(3), v(3), w(3), d, dot
  real :: scales(7) = [1.0e-150, 1.0e-3, 1.0, 1.0, 1.0e3, 1.0e150, 1.0]
  integer(8) :: seed
  integer :: i, k

  write (*, '(A)') '# CROSS(U, V, W) and DOT(U, V) from AVL 3.52 aic.f'
  write (*, '(A)') '# columns: U(1) U(2) U(3) V(1) V(2) V(3) W(1) W(2) W(3) DOT'

  ! Fixed edge cases: zeros, unit axes, parallel and antiparallel vectors.
  call out([0.0, 0.0, 0.0], [1.0, 2.0, 3.0])
  call out([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])
  call out([0.0, 1.0, 0.0], [0.0, 0.0, 1.0])
  call out([0.0, 0.0, 1.0], [1.0, 0.0, 0.0])
  call out([1.0, 2.0, 3.0], [2.0, 4.0, 6.0])
  call out([1.0, -2.0, 3.0], [-1.0, 2.0, -3.0])
  call out([-0.0, 0.0, -0.0], [0.0, -0.0, 0.0])
  call out([0.1, 0.2, 0.3], [0.3, 0.2, 0.1])

  ! Pseudo-random vectors over many magnitudes (fixed seed, so output is stable).
  seed = 12345_8
  do i = 1, 70
    do k = 1, 3
      u(k) = rnd() * scales(mod(i, 7) + 1)
      v(k) = rnd() * scales(mod(i + 3, 7) + 1)
    end do
    call out(u, v)
  end do

contains

  real function rnd()
    ! Park-Miller generator (no integer overflow), values in (-1, 1).
    seed = mod(seed * 48271_8, 2147483647_8)
    rnd = 2.0 * real(seed) / 2147483647.0 - 1.0
  end function rnd

  subroutine out(a, b)
    real, intent(in) :: a(3), b(3)
    call cross(a, b, w)
    d = dot(a, b)
    write (*, '(10ES25.16E3)') a, b, w, d
  end subroutine out

end program probe_cross_dot
