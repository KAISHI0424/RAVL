! Shared driver of the LU probes (lu.f90 and lu_lapack.f90), included after
! the probe declares `solver`, the AVL source file it links.
!
! Output rows start with a tag:
!   1  CASE N NRHS          header of a case
!   2  A(I,1:N)             matrix rows, I = 1..N
!   3  B(1:N)               a right-hand side
!   4  X(1:N)               AVL's solution for the B just above
  integer, parameter :: nmax = 40
  real :: a(nmax, nmax), b(nmax, 3)
  integer(8) :: seed
  integer :: icase, n, i, j

  write (*, '(A)') '# LUDCMP + BAKSUB from AVL 3.52 ' // solver
  write (*, '(A)') '# 1 CASE N NRHS; 2 A row; 3 B; 4 X (AVL solution of A X = B)'

  seed = 1414213_8
  icase = 0

  ! 1x1 systems, including a negative pivot and huge and tiny values.
  call one(3.0, [6.0, 0.0, 1.0e300])
  call one(-0.5, [2.0, -7.0, 1.0e-300])
  call one(1.0e-200, [1.0e-200, 3.0e-201, 1.0])

  ! 2x2 that needs a row swap (zero leading pivot), and a near-swap.
  n = 2
  a(1, 1:2) = [0.0, 1.0]
  a(2, 1:2) = [1.0, 0.0]
  call std_rhs()
  call run(3)
  a(1, 1:2) = [1.0e-10, 1.0]
  a(2, 1:2) = [1.0, 1.0]
  call std_rhs()
  call run(3)

  ! Identity, and a diagonal with mixed scales (implicit row scaling).
  n = 5
  a(1:n, 1:n) = 0.0
  do i = 1, n
    a(i, i) = 1.0
  end do
  call std_rhs()
  call run(3)
  n = 6
  a(1:n, 1:n) = 0.0
  do i = 1, n
    a(i, i) = 10.0**(3 * i - 10)
  end do
  call std_rhs()
  call run(3)

  ! Upper and lower triangular, a permutation and a symmetric matrix.
  n = 7
  do i = 1, n
    do j = 1, n
      a(i, j) = 0.0
      if (j >= i) a(i, j) = rnd() + merge(3.0, 0.0, i == j)
    end do
  end do
  call std_rhs()
  call run(3)
  a(1:n, 1:n) = transpose(a(1:n, 1:n))
  call std_rhs()
  call run(3)
  a(1:n, 1:n) = 0.0
  do i = 1, n
    a(i, mod(3 * i, n) + 1) = real(i)
  end do
  call std_rhs()
  call run(3)
  n = 9
  do i = 1, n
    do j = 1, i
      a(i, j) = rnd()
      a(j, i) = a(i, j)
    end do
    a(i, i) = a(i, i) + 4.0
  end do
  call std_rhs()
  call run(3)

  ! Small Hilbert matrix (moderately ill-conditioned).
  n = 3
  do i = 1, n
    do j = 1, n
      a(i, j) = 1.0 / real(i + j - 1)
    end do
  end do
  call std_rhs()
  call run(3)

  ! Diagonally dominant matrices like a vortex-lattice AIC, sizes 3 to 40.
  do n = 3, nmax, 37 / 5
    call random_matrix(4.0)
    call std_rhs()
    call run(3)
  end do
  n = nmax
  call random_matrix(4.0)
  call std_rhs()
  call run(3)

  ! General random matrices (pivoting needed), sizes 2 to 12.
  do n = 2, 12
    call random_matrix(0.0)
    call std_rhs()
    call run(3)
  end do

  ! Rows scaled from 1e-6 to 1e6 (tests the implicit row scaling).
  n = 8
  call random_matrix(1.0)
  do i = 1, n
    a(i, 1:n) = a(i, 1:n) * 10.0**(i - 4)
  end do
  call std_rhs()
  call run(3)

contains

  real function rnd()
    ! Park-Miller generator (no integer overflow), values in (-1, 1).
    seed = mod(seed * 48271_8, 2147483647_8)
    rnd = 2.0 * real(seed) / 2147483647.0 - 1.0
  end function rnd

  subroutine random_matrix(dominance)
    real, intent(in) :: dominance
    integer :: ii, jj
    do ii = 1, n
      do jj = 1, n
        a(ii, jj) = rnd()
      end do
      a(ii, ii) = a(ii, ii) + dominance * sign(1.0, a(ii, ii))
    end do
  end subroutine random_matrix

  subroutine std_rhs()
    ! A random right-hand side, a zero one and the last unit vector.
    integer :: ii
    do ii = 1, n
      b(ii, 1) = rnd()
      b(ii, 2) = 0.0
      b(ii, 3) = 0.0
    end do
    b(n, 3) = 1.0
  end subroutine std_rhs

  subroutine one(a11, rhs)
    real, intent(in) :: a11, rhs(3)
    n = 1
    a(1, 1) = a11
    b(1, 1:3) = rhs
    call run(3)
  end subroutine one

  subroutine run(nrhs)
    integer, intent(in) :: nrhs
    real :: lu(nmax, nmax), work(nmax), x(nmax)
    integer :: indx(nmax), ii, k
    icase = icase + 1
    write (*, '(I2,1X,I0,1X,I0,1X,I0)') 1, icase, n, nrhs
    do ii = 1, n
      write (*, '(I2,*(ES25.16E3))') 2, a(ii, 1:n)
    end do
    lu = a
    call ludcmp(nmax, n, lu, indx, work)
    do k = 1, nrhs
      x(1:n) = b(1:n, k)
      call baksub(nmax, n, lu, indx, x)
      write (*, '(I2,*(ES25.16E3))') 3, b(1:n, k)
      write (*, '(I2,*(ES25.16E3))') 4, x(1:n)
    end do
  end subroutine run

