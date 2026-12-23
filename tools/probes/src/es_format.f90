! needs:
! T713: gfortran's ES edit descriptor, the reference for volar_io::fortran_fmt::fortran_es.
! Each row: the value in ES25.16E3 (so Rust reads it back exactly), then the value
! in ES23.15, ES12.4 and ES9.2, each field closed by '|'.
program es_format
  implicit none
  integer :: i, k
  real :: x, z, big
  real :: special(17)
  z = 0.0
  big = huge(1.0)
  write(*, '(A)') '# value (ES25.16E3) | ES23.15 | ES12.4 | ES9.2 |'
  special = (/ 0.0, -z, 1.125, -1.125, 0.375, 2.5, 9.995, &
               9.9999999999999995e99, -9.9999999999999995e99, &
               9.99996e99, -9.996e-100, 9.9996e-100, 1.0e-300, &
               tiny(1.0), tiny(1.0)*epsilon(1.0), big, -big /)
  do i = 1, size(special)
    call row(special(i))
  end do
  ! NaN and infinities
  x = -1.0
  call row(sqrt(x + z))
  call row(big * 10.0)
  call row(-big * 10.0)
  ! 2000 values from integers: mantissas k/1000 over exponents -300 .. 300
  do i = 1, 2000
    k = mod(i * 7919, 100003)
    x = real(k) / real(1000)
    x = x * 10.0**(mod(i * 37, 601) - 300)
    if (mod(i, 2) == 0) x = -x
    call row(x)
  end do
contains
  subroutine row(v)
    real, intent(in) :: v
    write(*, '(ES25.16E3," |",ES23.15,"|",ES12.4,"|",ES9.2,"|")') v, v, v, v
  end subroutine row
end program es_format
