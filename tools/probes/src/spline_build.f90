! needs: spline.f
!
! Probe for AVL's spline-building routines (spline.f): SCALC (arc length),
! SPLIND (spline with end conditions) and SEGSPL (segmented spline).
!
! Output rows start with KIND, N, XS1, XS2, then 3*N numbers:
!   KIND 1  SPLIND: S(1..N), X(1..N), XS(1..N)
!   KIND 2  SEGSPL: S(1..N), X(1..N), XS(1..N)       (XS1 = XS2 = 0)
!   KIND 3  SCALC:  X(1..N), Y(1..N), S(1..N)        (XS1 = XS2 = 0)
program probe_spline_build
  implicit none
  integer, parameter :: nmx = 64
  real :: s(nmx), x(nmx), y(nmx), xs(nmx)
  real :: ends(3) = [999.0, -999.0, 0.7]
  real :: pi, t
  integer(8) :: seed
  integer :: i, j, n

  pi = 4.0 * atan(1.0)
  write (*, '(A)') '# SCALC, SPLIND and SEGSPL from AVL 3.52 spline.f'
  write (*, '(A)') '# columns: KIND, N, XS1, XS2, then three arrays of N (see the probe source)'

  ! SPLIND, two points, every end-condition pair (including the special
  ! zero-3rd/zero-3rd case).
  s(1:2) = [0.0, 1.0]
  x(1:2) = [1.0, 3.0]
  do i = 1, 3
    do j = 1, 3
      call splind_row(2, ends(i), ends(j))
    end do
  end do

  ! SPLIND, five uneven points.
  s(1:5) = [0.0, 0.3, 1.0, 1.1, 2.5]
  do i = 1, 5
    x(i) = sin(s(i)) + 0.1 * s(i)**2
  end do
  do i = 1, 3
    do j = 1, 3
      call splind_row(5, ends(i), ends(j))
    end do
  end do

  ! SPLIND, pseudo-random increasing S and random X.
  seed = 2024_8
  n = 12
  s(1) = 0.0
  do i = 2, n
    s(i) = s(i - 1) + 0.05 + abs(rnd())
  end do
  do i = 1, n
    x(i) = rnd() * 10.0
  end do
  do i = 1, 3
    do j = 1, 3
      call splind_row(n, ends(i), ends(j))
    end do
  end do
  ! Large and small scales.
  s(1:n) = s(1:n) * 1.0e6
  call splind_row(n, 999.0, -999.0)
  s(1:n) = s(1:n) * 1.0e-12
  x(1:n) = x(1:n) * 1.0e-6
  call splind_row(n, -999.0, 0.7)

  ! SCALC and SEGSPL on a closed NACA 0012-like outline (TE upper -> LE -> TE lower).
  n = 25
  do i = 1, n
    t = pi * real(i - 1) / real(n - 1)
    x(i) = 0.5 * (1.0 + cos(t))
    y(i) = 0.6 * (0.2969 * sqrt(x(i)) - 0.1260 * x(i) - 0.3516 * x(i)**2 &
                  + 0.2843 * x(i)**3 - 0.1015 * x(i)**4)
    if (i > (n + 1) / 2) y(i) = -y(i)
  end do
  call scalc_row(n)
  call segspl_row(n, x)
  call segspl_row(n, y)

  ! SEGSPL with one and with two segment joints (duplicated S values).
  n = 9
  s(1:n) = [0.0, 0.5, 1.2, 1.2, 2.0, 2.4, 2.4, 3.1, 4.0]
  x(1:n) = [0.0, 0.4, 0.9, 0.9, 0.2, -0.3, -0.3, 0.5, 1.5]
  call segspl_row(n, x)
  n = 6
  s(1:n) = [0.0, 1.0, 2.0, 2.0, 3.0, 4.5]
  x(1:n) = [1.0, 2.0, 0.0, 0.0, 1.0, -1.0]
  call segspl_row(n, x)

  ! SCALC on random points, including a repeated point (zero-length step).
  n = 10
  do i = 1, n
    x(i) = rnd() * 3.0
    y(i) = rnd()
  end do
  x(5) = x(4)
  y(5) = y(4)
  call scalc_row(n)

contains

  real function rnd()
    ! Park-Miller generator (no integer overflow), values in (-1, 1).
    seed = mod(seed * 48271_8, 2147483647_8)
    rnd = 2.0 * real(seed) / 2147483647.0 - 1.0
  end function rnd

  subroutine splind_row(m, e1, e2)
    integer, intent(in) :: m
    real, intent(in) :: e1, e2
    call splind(x, xs, s, m, e1, e2)
    write (*, '(I2, I4, 200ES25.16E3)') 1, m, e1, e2, s(1:m), x(1:m), xs(1:m)
  end subroutine splind_row

  subroutine segspl_row(m, v)
    integer, intent(in) :: m
    real, intent(in) :: v(nmx)
    real :: w(nmx)
    w = v
    call segspl(w, xs, s, m)
    write (*, '(I2, I4, 200ES25.16E3)') 2, m, 0.0, 0.0, s(1:m), w(1:m), xs(1:m)
  end subroutine segspl_row

  subroutine scalc_row(m)
    integer, intent(in) :: m
    call scalc(x, y, s, m)
    write (*, '(I2, I4, 200ES25.16E3)') 3, m, 0.0, 0.0, x(1:m), y(1:m), s(1:m)
  end subroutine scalc_row

end program probe_spline_build
