! needs: spline.f
!
! Probe for AVL's spline evaluation routines (spline.f): SEVAL, DEVAL, D2VAL
! and SINVRT.
!
! Rows start with KIND:
!   KIND 0  spline definition: ID, N, S(1..N), X(1..N), XS(1..N)
!   KIND 1  evaluation:        ID, SS, SEVAL, DEVAL, D2VAL
!   KIND 2  inversion:         ID, SI (guess), XI, SI (result)
! SINVRT prints " SINVRT: spline inversion failed.  Continuing..." just before
! the KIND 2 row of an inversion that did not converge.
program probe_spline_eval
  implicit none
  integer, parameter :: nmx = 64
  real :: s(nmx, 4), x(nmx, 4), xs(nmx, 4), y(nmx)
  integer :: n(4)
  real :: pi, t, ss, range, si, guesses(8), xis(9)
  real :: seval, deval, d2val
  integer(8) :: seed
  integer :: i, j, k, id

  pi = 4.0 * atan(1.0)
  seed = 777_8
  write (*, '(A)') '# SEVAL, DEVAL, D2VAL and SINVRT from AVL 3.52 spline.f'
  write (*, '(A)') '# rows: KIND 0 = spline (ID N S X XS), 1 = eval (ID SS X dX/dS d2X/dS2), 2 = SINVRT (ID SI0 XI SI)'

  ! 1, 2: x(s) and y(s) of a closed NACA 0012-like outline (TE -> LE -> TE).
  n(1) = 25
  do i = 1, n(1)
    t = pi * real(i - 1) / real(n(1) - 1)
    x(i, 1) = 0.5 * (1.0 + cos(t))
    y(i) = 0.6 * (0.2969 * sqrt(x(i, 1)) - 0.1260 * x(i, 1) - 0.3516 * x(i, 1)**2 &
                  + 0.2843 * x(i, 1)**3 - 0.1015 * x(i, 1)**4)
    if (i > (n(1) + 1) / 2) y(i) = -y(i)
  end do
  call scalc(x(1, 1), y, s(1, 1), n(1))
  call segspl(x(1, 1), xs(1, 1), s(1, 1), n(1))
  n(2) = n(1)
  s(:, 2) = s(:, 1)
  x(:, 2) = 0.0
  x(1:n(2), 2) = y(1:n(2))
  call segspl(x(1, 2), xs(1, 2), s(1, 2), n(2))

  ! 3: a curve with two corners (duplicated S values).
  n(3) = 9
  s(1:9, 3) = [0.0, 0.5, 1.2, 1.2, 2.0, 2.4, 2.4, 3.1, 4.0]
  x(1:9, 3) = [0.0, 0.4, 0.9, 0.9, 0.2, -0.3, -0.3, 0.5, 1.5]
  call segspl(x(1, 3), xs(1, 3), s(1, 3), n(3))

  ! 4: random points, natural ends.
  n(4) = 12
  s(1, 4) = 0.0
  do i = 2, n(4)
    s(i, 4) = s(i - 1, 4) + 0.05 + abs(rnd())
  end do
  do i = 1, n(4)
    x(i, 4) = rnd() * 10.0
  end do
  call splind(x(1, 4), xs(1, 4), s(1, 4), n(4), 999.0, 999.0)

  do id = 1, 4
    write (*, '(I2, I3, I4, 200ES25.16E3)') 0, id, n(id), s(1:n(id), id), x(1:n(id), id), &
      xs(1:n(id), id)
  end do

  ! Evaluations: every node, every mid-point, outside both ends, random points.
  do id = 1, 4
    range = s(n(id), id) - s(1, id)
    do i = 1, n(id)
      call eval_row(id, s(i, id))
    end do
    do i = 1, n(id) - 1
      call eval_row(id, 0.5 * (s(i, id) + s(i + 1, id)))
    end do
    call eval_row(id, s(1, id) - 0.1 * range)
    call eval_row(id, s(n(id), id) + 0.1 * range)
    do k = 1, 20
      call eval_row(id, s(1, id) + 0.5 * (rnd() + 1.0) * range)
    end do
  end do

  ! Inversions on the outline's x(s), as GETCAM does: upper and lower surface
  ! guesses, and targets outside the outline (these fail to converge).
  xis = [0.0, 1.0e-4, 0.01, 0.1, 0.3, 0.5, 0.9, 1.0, 1.5]
  range = s(n(1), 1) - s(1, 1)
  guesses = [0.05, 0.25, 0.45, 0.49, 0.51, 0.55, 0.75, 0.95]
  do j = 1, 9
    do k = 1, 8
      si = guesses(k) * range
      call sinvrt(si, xis(j), x(1, 1), xs(1, 1), s(1, 1), n(1))
      write (*, '(I2, I3, 3ES25.16E3)') 2, 1, guesses(k) * range, xis(j), si
    end do
  end do

contains

  real function rnd()
    ! Park-Miller generator (no integer overflow), values in (-1, 1).
    seed = mod(seed * 48271_8, 2147483647_8)
    rnd = 2.0 * real(seed) / 2147483647.0 - 1.0
  end function rnd

  subroutine eval_row(id, sv)
    integer, intent(in) :: id
    real, intent(in) :: sv
    ss = sv
    write (*, '(I2, I3, 4ES25.16E3)') 1, id, ss, seval(ss, x(1, id), xs(1, id), s(1, id), n(id)), &
      deval(ss, x(1, id), xs(1, id), s(1, id), n(id)), d2val(ss, x(1, id), xs(1, id), s(1, id), n(id))
  end subroutine eval_row

end program probe_spline_eval
