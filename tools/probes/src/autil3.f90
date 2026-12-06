! needs: autil.f
!
! Probe for AVL's 3x3 utilities (autil.f): M3INV (inverse with a zero pivot
! read as infinity), RATEKI3 (Euler-angle rate kinematics and derivatives) and
! ROTENS3 (rotation tensor and derivatives).
!
! Output rows start with a tag. Matrices are printed row by row; derivative
! tensors D(i,j,k) with k outermost, then i, then j.
!   1  A(3x3)  AINV(3x3)                    M3INV
!   2  ANG(1:3)  R(3x3)  R_A(3x3x3)         RATEKI3
!   3  ANG(1:3)  T(3x3)  T_A(3x3x3)         ROTENS3
program probe_autil3
  implicit none
  real :: a(3, 3), ang(3)
  real :: angs(7) = [0.0, -0.0, 1.0e-8, 0.3, -1.2, 1.5707963267948966, 3.141592653589793]
  integer(8) :: seed
  integer :: i, j, k

  write (*, '(A)') '# M3INV, RATEKI3, ROTENS3 from AVL 3.52 autil.f'
  write (*, '(A)') '# 1 A(3x3) AINV(3x3); 2 ANG R R_A; 3 ANG T T_A (rows; k, i, j for tensors)'

  ! M3INV: identity, diagonal, general, zero pivots (read as infinity), a
  ! singular matrix, huge and tiny entries, and an inertia-like tensor.
  call inv(reshape([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], [3, 3]))
  call inv(reshape([2.0, 0.0, 0.0, 0.0, -4.0, 0.0, 0.0, 0.0, 0.5], [3, 3]))
  call inv(reshape([4.0, 1.0, 2.0, 1.0, 3.0, 0.5, 2.0, 0.5, 5.0], [3, 3]))
  call inv(reshape([0.0, 1.0, 2.0, 1.0, 3.0, 0.5, 2.0, 0.5, 5.0], [3, 3]))
  call inv(reshape([4.0, 1.0, 2.0, 1.0, 0.0, 0.5, 2.0, 0.5, 5.0], [3, 3]))
  call inv(reshape([4.0, 1.0, 2.0, 1.0, 3.0, 0.5, 2.0, 0.5, 0.0], [3, 3]))
  call inv(reshape([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], [3, 3]))
  call inv(reshape([1.0, 2.0, 3.0, 2.0, 4.0, 6.0, 1.0, 0.0, 1.0], [3, 3]))
  call inv(reshape([1.0e100, 2.0e99, 0.0, 3.0e99, 5.0e100, 1.0e98, 0.0, 1.0e99, 2.0e100], [3, 3]))
  call inv(reshape([1.0e-100, 2.0e-101, 0.0, 3.0e-101, 5.0e-100, 1.0e-102, 0.0, 1.0e-101, 2.0e-100], [3, 3]))
  call inv(reshape([12.5, 0.0, -0.8, 0.0, 30.2, 0.0, -0.8, 0.0, 40.1], [3, 3]))

  ! RATEKI3 and ROTENS3 on every combination of the fixed angles.
  do i = 1, 7
    do j = 1, 7
      do k = 1, 7, 3
        ang = [angs(i), angs(j), angs(k)]
        call kin(ang)
      end do
    end do
  end do

  ! Pseudo-random cases (fixed seed, so the output is stable).
  seed = 2236067_8
  do i = 1, 60
    do j = 1, 3
      do k = 1, 3
        a(j, k) = rnd() * 10.0
      end do
      ang(j) = 3.141592653589793 * rnd()
    end do
    call inv(a)
    call kin(ang)
  end do

contains

  real function rnd()
    ! Park-Miller generator (no integer overflow), values in (-1, 1).
    seed = mod(seed * 48271_8, 2147483647_8)
    rnd = 2.0 * real(seed) / 2147483647.0 - 1.0
  end function rnd

  subroutine inv(m)
    real, intent(in) :: m(3, 3)
    real :: mi(3, 3)
    call m3inv(m, mi)
    write (*, '(I2,18ES25.16E3)') 1, transpose(m), transpose(mi)
  end subroutine inv

  subroutine kin(an)
    real, intent(in) :: an(3)
    real :: r(3, 3), r_a(3, 3, 3)
    integer :: kk
    call rateki3(an, r, r_a)
    write (*, '(I2,39ES25.16E3)') 2, an, transpose(r), (transpose(r_a(:, :, kk)), kk = 1, 3)
    call rotens3(an, r, r_a)
    write (*, '(I2,39ES25.16E3)') 3, an, transpose(r), (transpose(r_a(:, :, kk)), kk = 1, 3)
  end subroutine kin

end program probe_autil3
