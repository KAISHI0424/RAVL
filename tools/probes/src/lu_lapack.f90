! needs: matrix-lapackdp.f
! needs-nodp: matrix-lapacksubs.f
!
! Probe for the dense solver that the reference AVL build links
! (bin/Makefile.gfortranDP): LUDCMP and BAKSUB in matrix-lapackdp.f call the
! bundled LAPACK DGETRF and DGETRS (matrix-lapacksubs.f, compiled without
! -fdefault-real-8 as that Makefile does). Same matrices as lu.f90.
program probe_lu_lapack
  implicit none
  character(*), parameter :: solver = 'matrix-lapackdp.f (LAPACK DGETRF/DGETRS)'
  include 'lu_driver.inc'
end program probe_lu_lapack
