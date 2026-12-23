! needs:
! T395: gfortran's list-directed output of a REAL after a character item, as
! OUTVM writes '    2Ymin/Bref = ' and the value with WRITE(LU,*); the reference
! for volar_io::fortran_fmt::fortran_list_real. Each value prints on two lines:
! the value in ES25.16E3 (so Rust reads it back exactly), then a list-directed
! record of the character '|' and the value.
program list_real
  implicit none
  integer :: i, k
  real :: x, z, big
  real :: special(22)
  z = 0.0
  big = huge(1.0)
  special = (/ 0.0, -z, 1.0, -1.0, 0.1, -0.1, 0.099999999999999992, &
               0.09999999999999999, 0.0999999999999999999, 9.9999999999999999, &
               10.0, 99999999999999984.0, 1.0e17, -1.0e17, 1.0e20, 1.0e100, &
               1.0e-100, 0.5, 0.25, tiny(1.0), big, -big /)
  do i = 1, size(special)
    call row(special(i))
  end do
  x = -1.0
  call row(sqrt(x + z))
  call row(big * 10.0)
  call row(-big * 10.0)
  ! 2000 values from integers: mantissas k/1000 over exponents -30 .. 30
  do i = 1, 2000
    k = mod(i * 7919, 100003)
    x = real(k) / real(1000)
    x = x * 10.0**(mod(i * 37, 61) - 30)
    if (mod(i, 2) == 0) x = -x
    call row(x)
  end do
contains
  subroutine row(v)
    real, intent(in) :: v
    write(*, '(ES25.16E3)') v
    write(*, *) '|', v
  end subroutine row
end program list_real
