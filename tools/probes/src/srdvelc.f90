! needs: aic.f
!
! Probe for AVL's SRDVELC (aic.f): velocity at a field point induced by a
! line segment from 1 to 2 carrying a unit source (UVWS) and unit doublets
! along x, y and z (UVWD), with Prandtl-Glauert scaling BETA and core
! radius RCORE (T139). AVL uses it for slender bodies.
!
! Output: one row per call:
!   X Y Z X1 Y1 Z1 X2 Y2 Z2 BETA RCORE US UVS WS
!   then UD(K,J) for K = 1..3 (velocity component), J = 1..3 (doublet axis)
! A field point on the segment's line with RCORE = 0 divides by zero, as in
! AVL (NaN or Inf).
program probe_srdvelc
  implicit none
  real :: p(3), a(3), b(3), beta, rcore
  real :: betas(2) = [1.0, 0.6]
  real :: cores(4) = [0.0, 1.0e-4, 0.05, 0.5]
  integer(8) :: seed
  integer :: i, k

  write (*, '(A)') '# SRDVELC from AVL 3.52 aic.f, unit source and doublets'
  write (*, '(A)') '# columns: X Y Z X1 Y1 Z1 X2 Y2 Z2 BETA RCORE US VS WS '// &
    'UD11 UD12 UD13 UD21 UD22 UD23 UD31 UD32 UD33 (UD(K,J): component K, doublet axis J)'

  ! A body line along x from 0 to 1, field points around it, Mach 0 and 0.8.
  do i = 1, 2
    beta = betas(i)
    call out([0.5, 0.3, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 0.0)
    call out([0.5, 0.0, 0.3], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 0.0)
    call out([0.5, -0.2, -0.2], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 0.0)
    call out([-0.5, 0.1, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 0.0)
    call out([1.5, 0.0, 0.1], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 0.0)
    ! On the axis, inside and outside the segment, with and without a core.
    call out([0.5, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 0.0)
    call out([0.5, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 0.05)
    call out([2.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 0.0)
    call out([2.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 0.05)
    call out([-1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 1.0e-4)
    ! At an endpoint.
    call out([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 0.05)
    call out([1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 0.5)
    ! In and near the core.
    call out([0.5, 0.01, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 0.0)
    call out([0.5, 0.01, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 0.05)
    call out([0.5, 0.01, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 0.5)
    call out([0.5, 0.0, 1.0e-6], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 1.0e-4)
    ! Far away.
    call out([1.0e6, 2.0e5, -3.0e5], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 0.0)
    call out([-1.0e6, 0.0, 1.0e6], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], beta, 1.0e-4)
    ! A very short segment, and a degenerate one (both ends equal).
    call out([1.0, 0.2, 0.0], [0.0, 0.0, 0.0], [1.0e-8, 0.0, 0.0], beta, 0.0)
    call out([1.0, 0.2, 0.3], [0.3, 0.2, 0.1], [0.3, 0.2, 0.1], beta, 0.05)
    ! Segments that are not along x (a bent or swept body line).
    call out([0.5, 0.5, 0.5], [0.0, 0.0, 0.0], [1.0, 0.2, 0.1], beta, 0.0)
    call out([0.5, 0.5, 0.5], [0.0, -0.3, 0.0], [0.0, 0.3, 0.0], beta, 0.02)
    call out([3.0, 1.0, -0.5], [2.0, 0.0, 0.0], [2.5, 0.0, 1.0], beta, 0.0)
    ! Mirror images: y -> -y, and the segment reversed.
    call out([0.4, 0.3, 0.2], [0.1, 0.2, 0.0], [0.9, 0.1, 0.1], beta, 1.0e-4)
    call out([0.4, -0.3, 0.2], [0.1, -0.2, 0.0], [0.9, -0.1, 0.1], beta, 1.0e-4)
    call out([0.4, 0.3, 0.2], [0.9, 0.1, 0.1], [0.1, 0.2, 0.0], beta, 1.0e-4)
    ! Large coordinates (an airliner-sized body).
    call out([120.0, 3.0, -1.0], [100.0, 0.0, 0.0], [110.0, 0.0, 0.5], beta, 0.05)
  end do

  ! Pseudo-random cases (fixed seed), each also with the segment reversed.
  seed = 1618033_8
  do i = 1, 40
    do k = 1, 3
      p(k) = 2.0 * rnd()
      a(k) = 2.0 * rnd()
      b(k) = 2.0 * rnd()
    end do
    beta = betas(mod(i, 2) + 1)
    rcore = cores(mod(i, 4) + 1)
    call out(p, a, b, beta, rcore)
    call out(p, b, a, beta, rcore)
  end do

contains

  real function rnd()
    ! Park-Miller generator (no integer overflow), values in (-1, 1).
    seed = mod(seed * 48271_8, 2147483647_8)
    rnd = 2.0 * real(seed) / 2147483647.0 - 1.0
  end function rnd

  subroutine out(f, r1, r2, bet, rc)
    real, intent(in) :: f(3), r1(3), r2(3), bet, rc
    real :: us(3), ud(3, 3)
    integer :: kk, jj
    call srdvelc(f(1), f(2), f(3), r1(1), r1(2), r1(3), r2(1), r2(2), r2(3), &
                 bet, rc, us, ud)
    write (*, '(23ES25.16E3)') f, r1, r2, bet, rc, us, ((ud(kk, jj), jj = 1, 3), kk = 1, 3)
  end subroutine out

end program probe_srdvelc
