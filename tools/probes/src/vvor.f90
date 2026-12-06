! needs: aic.f
!
! Probe for AVL's VVOR (aic.f): the velocity influence matrix WC_GAM of a set
! of horseshoe vortices at a set of points, with y and z image planes, vortex
! cores and the self-influence test.
!
! Output rows start with a tag:
!   1 case NV NC IYSYM YSYM IZSYM ZSYM VRCOREC VRCOREW BETM LVTEST(0/1)
!   2 case J RV1(1:3) RV2(1:3) NCOMPV CHORDV         (one per vortex)
!   3 case I RC(1:3) NCOMPC                            (one per point)
!   4 case I J WC_GAM(1:3,I,J)                         (one per point and vortex)
program probe_vvor
  implicit none
  integer, parameter :: nmax = 12
  real :: rv1(3, nmax), rv2(3, nmax), chordv(nmax), rc(3, nmax)
  integer :: ncompv(nmax), ncompc(nmax)
  integer :: icase, nv, nc, isy, isz, k
  real :: betas(2) = [1.0, 0.6]
  integer :: ysyms(3) = [0, 1, -1], zsyms(3) = [0, 1, -1]
  integer(8) :: seed

  write (*, '(A)') '# VVOR from AVL 3.52 aic.f'
  write (*, '(A)') '# 1 case NV NC IYSYM YSYM IZSYM ZSYM VRCOREC VRCOREW BETM LVTEST'
  write (*, '(A)') '# 2 case J RV1(1:3) RV2(1:3) NCOMPV CHORDV'
  write (*, '(A)') '# 3 case I RC(1:3) NCOMPC'
  write (*, '(A)') '# 4 case I J WC_GAM(1:3,I,J)'

  icase = 0

  ! A swept, dihedral wing panel: 2 spanwise x 2 chordwise horseshoes, control
  ! points at 3/4 of each element, every combination of image planes, Mach 0
  ! and 0.8, with and without the self-influence test.
  call wing(0.0)
  do isy = 1, 3
    do isz = 1, 3
      do k = 1, 2
        call run(4, 4, ysyms(isy), 0.0, zsyms(isz), -0.3, 0.0, 2.0, betas(k), mod(isy + isz + k, 2) == 0)
      end do
    end do
  end do

  ! A symmetry plane at y = 0.1 and a ground plane at z = -1.5.
  call run(4, 4, 1, 0.1, -1, -1.5, 0.0, 2.0, 1.0, .true.)

  ! Wing (component 1) and a tail (component 2): NC = NV, so vortices of the
  ! other component get the larger core MAX(VRCOREC*chord, VRCOREW*width).
  call wing(0.0)
  call tail()
  ncompc(1:6) = [1, 1, 1, 1, 2, 2]
  call run(6, 6, 1, 0.0, 0, 0.0, 0.0, 2.0, 1.0, .true.)
  call run(6, 6, 1, 0.0, 0, 0.0, 0.25, 2.0, 0.6, .true.)
  call run(6, 6, 0, 0.0, 1, -0.2, 0.25, 0.5, 1.0, .false.)

  ! Off-body points (NC /= NV): no core enlargement. Points at a vortex
  ! midpoint (on its bound leg), on a trailing leg, downstream, at the origin
  ! (on the symmetry plane) and far away.
  call wing(0.0)
  rc(:, 3) = [3.0, 0.2, 0.0]
  rc(:, 4) = [0.0, 0.0, 0.0]
  rc(:, 5) = [50.0, -20.0, 30.0]
  rc(:, 1) = 0.5 * (rv1(:, 1) + rv2(:, 1))
  rc(:, 2) = rv1(:, 3) + [1.0, 0.0, 0.0]
  ncompc(1:5) = 1
  call run(4, 5, 0, 0.0, 0, 0.0, 0.0, 2.0, 1.0, .false.)
  call run(4, 5, 1, 0.0, 1, -0.3, 0.0, 2.0, 0.6, .false.)

  ! A control point exactly at the y-image of a vortex midpoint (IYSYM = 1):
  ! AVL skips the image's bound leg there.
  call wing(0.0)
  rc(:, 1) = 0.5 * (rv1(:, 2) + rv2(:, 2))
  rc(2, 1) = -rc(2, 1)
  rc(:, 2) = [1.0, -0.5, 0.1]
  ncompc(1:2) = 1
  call run(4, 2, 1, 0.0, 0, 0.0, 0.0, 2.0, 1.0, .false.)
  call run(4, 2, -1, 0.0, 0, 0.0, 0.0, 2.0, 1.0, .false.)

  ! A degenerate (zero-width) vortex: DSYZ = 0, so RCORE = 0.
  call wing(0.0)
  rv2(:, 4) = rv1(:, 4)
  call run(4, 4, 0, 0.0, 0, 0.0, 0.0, 2.0, 1.0, .true.)

  ! Pseudo-random lattices (fixed seed, so the output is stable).
  seed = 1414213_8
  do k = 1, 6
    call random_lattice(8, 8)
    call run(8, 8, mod(k, 3) - 1, 0.2 * rnd(), mod(k + 1, 3) - 1, -1.0 + 0.2 * rnd(), &
             0.1 * (1.0 + rnd()), 2.0 * (1.0 + rnd()), betas(mod(k, 2) + 1), mod(k, 2) == 0)
  end do

contains

  real function rnd()
    ! Park-Miller generator (no integer overflow), values in (-1, 1).
    seed = mod(seed * 48271_8, 2147483647_8)
    rnd = 2.0 * real(seed) / 2147483647.0 - 1.0
  end function rnd

  subroutine wing(z0)
    ! 2 strips (y 0.2..0.7..1.2) x 2 chordwise elements; sweep 0.3/unit span,
    ! dihedral 0.1/unit span, root chord 1.0, tip chord 0.6.
    real, intent(in) :: z0
    integer :: is, ic, j
    real :: ya, yb, ca, cb, xa, xb, za, zb
    j = 0
    do is = 1, 2
      ya = 0.2 + 0.5 * (is - 1)
      yb = ya + 0.5
      ca = 1.0 - 0.4 * (ya - 0.2)
      cb = 1.0 - 0.4 * (yb - 0.2)
      xa = 0.3 * ya
      xb = 0.3 * yb
      za = z0 + 0.1 * ya
      zb = z0 + 0.1 * yb
      do ic = 1, 2
        j = j + 1
        rv1(:, j) = [xa + ca * (0.25 + 0.5 * (ic - 1)) * 0.5, ya, za]
        rv2(:, j) = [xb + cb * (0.25 + 0.5 * (ic - 1)) * 0.5, yb, zb]
        rc(:, j) = 0.5 * (rv1(:, j) + rv2(:, j)) + [0.25 * (ca + cb) * 0.5, 0.0, 0.0]
        chordv(j) = 0.5 * (ca + cb)
        ncompv(j) = 1
        ncompc(j) = 1
      end do
    end do
  end subroutine wing

  subroutine tail()
    ! 2 horseshoes on a horizontal tail at x = 3, z = 0.2 (component 2).
    integer :: j
    do j = 5, 6
      rv1(:, j) = [3.1, 0.25 * (j - 5), 0.2]
      rv2(:, j) = [3.1, 0.25 * (j - 4), 0.2]
      rc(:, j) = [3.3, 0.25 * (j - 4.5), 0.2]
      chordv(j) = 0.4
      ncompv(j) = 2
    end do
  end subroutine tail

  subroutine random_lattice(n, m)
    integer, intent(in) :: n, m
    integer :: j
    do j = 1, n
      rv1(:, j) = [rnd(), 1.5 * rnd(), 0.5 * rnd()]
      rv2(:, j) = rv1(:, j) + [0.2 * rnd(), 0.4 + 0.2 * rnd(), 0.1 * rnd()]
      chordv(j) = 0.5 + 0.4 * rnd()
      ncompv(j) = 1 + mod(j, 2)
    end do
    do j = 1, m
      rc(:, j) = 0.5 * (rv1(:, j) + rv2(:, j)) + [0.2 + 0.1 * rnd(), 0.0, 0.0]
      ncompc(j) = 1 + mod(j, 2)
    end do
  end subroutine random_lattice

  subroutine run(nvv, ncc, iysym, ysym, izsym, zsym, vrcorec, vrcorew, betm, lvtest)
    integer, intent(in) :: nvv, ncc, iysym, izsym
    real, intent(in) :: ysym, zsym, vrcorec, vrcorew, betm
    logical, intent(in) :: lvtest
    real :: wc(3, nmax, nmax)
    integer :: i, j
    integer :: flag
    icase = icase + 1
    nv = nvv
    nc = ncc
    wc = 0.0
    call vvor(betm, iysym, ysym, izsym, zsym, vrcorec, vrcorew, &
              nv, rv1, rv2, ncompv, chordv, nc, rc, ncompc, lvtest, wc, nmax)
    flag = 0
    if (lvtest) flag = 1
    write (*, '(I3,I4,2I4,I4,ES25.16E3,I4,ES25.16E3,3ES25.16E3,I4)') &
      1, icase, nv, nc, iysym, ysym, izsym, zsym, vrcorec, vrcorew, betm, flag
    do j = 1, nv
      write (*, '(I3,I4,I4,6ES25.16E3,I4,ES25.16E3)') 2, icase, j, rv1(:, j), rv2(:, j), ncompv(j), chordv(j)
    end do
    do i = 1, nc
      write (*, '(I3,I4,I4,3ES25.16E3,I4)') 3, icase, i, rc(:, i), ncompc(i)
    end do
    do i = 1, nc
      do j = 1, nv
        write (*, '(I3,I4,2I4,3ES25.16E3)') 4, icase, i, j, wc(:, i, j)
      end do
    end do
  end subroutine run

end program probe_vvor
