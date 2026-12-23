! needs: matrix.f
!
! Probe for AVL's original dense solver (matrix.f): LUDCMP factors a matrix
! (Crout LU with implicit row scaling, from Numerical Recipes) and BAKSUB solves
! one right-hand side at a time. VOLAR replaces both with an LU solve on faer
! (T076). The matrices and output format are in lu_driver.inc.
program probe_lu
  implicit none
  character(*), parameter :: solver = 'matrix.f'
  include 'lu_driver.inc'
end program probe_lu
