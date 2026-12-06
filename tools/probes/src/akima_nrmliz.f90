! needs: sgutil.f
!
! Probe for AVL's AKIMA (local cubic interpolation) and NRMLIZ (normalize an
! array to 0..1) from sgutil.f.
!
! Rows start with KIND:
!   KIND 0  data set:     ID, N, X(1..N), Y(1..N)
!   KIND 1  AKIMA:        ID, XX, YY, SLP
!   KIND 2  NRMLIZ:       N, X(1..N) before, X(1..N) after
program probe_akima_nrmliz
  implicit none
  integer, parameter :: nmx = 40, nsets = 9
  real :: x(nmx, nsets), y(nmx, nsets), w(nmx), xx, yy, slp, lo, hi
  integer :: n(nsets)
  integer(8) :: seed
  integer :: i, k, id

  seed = 4242_8
  write (*, '(A)') '# AKIMA and NRMLIZ from AVL 3.52 sgutil.f'
  write (*, '(A)') '# rows: KIND 0 = data (ID N X Y), 1 = AKIMA (ID XX YY SLP), 2 = NRMLIZ (N before after)'

  ! 1: two points (linear).  2: three points (parabolic).  3: four points.
  n(1) = 2
  x(1:2, 1) = [0.0, 2.0]
  y(1:2, 1) = [1.0, 5.0]
  n(2) = 3
  x(1:3, 2) = [0.0, 1.0, 3.0]
  y(1:3, 2) = [0.0, 1.0, 9.0]
  n(3) = 4
  x(1:4, 3) = [-1.0, 0.0, 0.5, 2.0]
  y(1:4, 3) = [2.0, 0.0, 0.25, -1.0]
  ! 4: a camber-like curve on cosine-spaced x (as AVL's airfoil sections).
  n(4) = 15
  do i = 1, n(4)
    x(i, 4) = 0.5 * (1.0 - cos(3.14159265358979 * real(i - 1) / real(n(4) - 1)))
    y(i, 4) = 0.08 * x(i, 4) * (1.0 - x(i, 4)) * (1.0 + 0.5 * x(i, 4))
  end do
  ! 5: the same curve in descending order.
  n(5) = n(4)
  do i = 1, n(5)
    x(i, 5) = x(n(4) + 1 - i, 4)
    y(i, 5) = y(n(4) + 1 - i, 4)
  end do
  ! 6: straight segments with a kink (equal neighbouring slopes give A + B = 0).
  n(6) = 7
  x(1:7, 6) = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0]
  y(1:7, 6) = [0.0, 1.0, 2.0, 3.0, 3.0, 3.0, 3.0]
  ! 7: degenerate, X(1) = X(N).
  n(7) = 3
  x(1:3, 7) = [1.0, 2.0, 1.0]
  y(1:3, 7) = [7.0, 8.0, 9.0]
  ! 8: random increasing x, random y.
  n(8) = 12
  x(1, 8) = -3.0
  do i = 2, n(8)
    x(i, 8) = x(i - 1, 8) + 0.01 + abs(rnd())
  end do
  do i = 1, n(8)
    y(i, 8) = 5.0 * rnd()
  end do
  ! 9: a body radius-like shape (zero at both ends), descending x.
  n(9) = 9
  do i = 1, n(9)
    x(i, 9) = 10.0 - 1.25 * real(i - 1)
    y(i, 9) = sqrt(max(0.0, x(i, 9) * (10.0 - x(i, 9)))) * 0.1
  end do

  do id = 1, nsets
    write (*, '(I2, I3, I4, 200ES25.16E3)') 0, id, n(id), x(1:n(id), id), y(1:n(id), id)
  end do

  do id = 1, nsets
    lo = min(x(1, id), x(n(id), id))
    hi = max(x(1, id), x(n(id), id))
    do i = 1, n(id)
      call row(id, x(i, id))
    end do
    do i = 1, n(id) - 1
      call row(id, 0.5 * (x(i, id) + x(i + 1, id)))
    end do
    call row(id, lo - 0.3 * (hi - lo + 1.0))
    call row(id, hi + 0.3 * (hi - lo + 1.0))
    do k = 1, 12
      call row(id, lo + 0.5 * (rnd() + 1.0) * (hi - lo))
    end do
  end do

  ! NRMLIZ: ascending, descending, constant, one and two points.
  call nrow(5, [0.5, 0.7, 1.1, 2.0, 2.5])
  call nrow(4, [3.0, 1.0, 0.2, -1.0])
  call nrow(3, [2.0, 2.0, 2.0])
  call nrow(1, [4.0])
  call nrow(2, [-1.0e-3, 7.0e3])
  do i = 1, 10
    w(i) = rnd() * 100.0
  end do
  call nrow(10, w(1:10))

contains

  real function rnd()
    ! Park-Miller generator (no integer overflow), values in (-1, 1).
    seed = mod(seed * 48271_8, 2147483647_8)
    rnd = 2.0 * real(seed) / 2147483647.0 - 1.0
  end function rnd

  subroutine row(id, xv)
    integer, intent(in) :: id
    real, intent(in) :: xv
    xx = xv
    call akima(x(1, id), y(1, id), n(id), xx, yy, slp)
    write (*, '(I2, I3, 3ES25.16E3)') 1, id, xx, yy, slp
  end subroutine row

  subroutine nrow(m, v)
    integer, intent(in) :: m
    real, intent(in) :: v(m)
    real :: a(m)
    a = v
    call nrmliz(m, a)
    write (*, '(I2, I4, 200ES25.16E3)') 2, m, v, a
  end subroutine nrow

end program probe_akima_nrmliz
