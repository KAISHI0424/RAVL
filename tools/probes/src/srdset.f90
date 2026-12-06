! needs: aic.f
!
! Probe for AVL's SRDSET (aic.f): source and doublet strengths of each
! body-line segment for the 6 unit flow components (3 freestream, 3
! rotations about XYZREF), with AVL's half-area rule for a body on the
! y-symmetry plane (T074).
!
! SRDSET decides "on the plane" from BLEN = |x(L1 + NL) - x(L1)|, where
! L1 + NL is the node one past the body's last: the next body's first node,
! or, after the last body, an unused entry (zero in a fresh AVL, as here).
! The setups make that quirk visible.
!
! Output, per setup S:
!   S s NBODY IYSYM BETM XREF YREF ZREF
!   B s b LFRST NL                      (per body)
!   N s l X Y Z RADL                    (per node, plus the unused one after)
!   Q s l iu SRC_U DBL_U(1) DBL_U(2) DBL_U(3)   (per segment start l)
program probe_srdset
  implicit none
  integer, parameter :: nldim = 30, nu = 6
  real :: rl(3, nldim), radl(nldim), src_u(nldim, nu), dbl_u(3, nldim, nu)
  real :: xyzref(3)
  integer :: lfrst(3), nl(3), nbody, ig, ib, is, s
  integer :: ysyms(3) = [0, 1, -1]
  real :: betms(2) = [1.0, 0.6]
  integer(8) :: seed

  write (*, '(A)') '# SRDSET from AVL 3.52 aic.f'
  write (*, '(A)') '# S s NBODY IYSYM BETM XREF YREF ZREF; B s b LFRST NL; '// &
    'N s l X Y Z RADL; Q s l iu SRC DBLX DBLY DBLZ'
  s = 0
  do ig = 1, 6
    call geometry(ig)
    do ib = 1, 2
      do is = 1, 3
        s = s + 1
        call run(s, ysyms(is), betms(ib))
      end do
    end do
  end do

contains

  real function rnd()
    ! Park-Miller generator (no integer overflow), values in (-1, 1).
    seed = mod(seed * 48271_8, 2147483647_8)
    rnd = 2.0 * real(seed) / 2147483647.0 - 1.0
  end function rnd

  subroutine geometry(ig)
    ! 1: one body on the plane (y = 0), random nodes.
    ! 2: two bodies, the first at y = 0.002 (on the plane only because BLEN
    !    reaches the second body's first node, far aft), the second off it.
    ! 3: three bodies at y = 0, -0.01 and 0.5, with a repeated node
    !    (zero-length segment) and zero end radii.
    ! 4: one body at y = 0.002 that ends at x = 1.5: BLEN is measured to the
    !    unused node at x = 0, so 0.002 > 0.001 * BLEN puts it off the plane.
    ! 5: as 4 but starting at x = -3: BLEN = 3 and the body counts as on it.
    ! 6: one body, two nodes, along y and z as well as x.
    integer, intent(in) :: ig
    integer :: l, i, b
    real :: y0(3), z0(3), x0(3), dx(3)
    seed = 777_8 + ig
    rl = 0.0
    radl = 0.0
    src_u = 999.0
    dbl_u = 999.0
    xyzref = [0.25 * real(ig), -0.1, 0.05 * real(ig)]
    x0 = 0.0
    dx = 0.5
    select case (ig)
    case (1)
      nbody = 1; nl(1) = 7; y0(1) = 0.0; z0(1) = 0.0
    case (2)
      nbody = 2; nl(1) = 5; nl(2) = 4
      y0(1:2) = [0.002, 1.0]; z0(1:2) = [0.0, -0.3]; x0(2) = 9.0
    case (3)
      nbody = 3; nl(1) = 4; nl(2) = 5; nl(3) = 3
      y0 = [0.0, -0.01, 0.5]; z0 = [0.0, 0.2, -0.2]
    case (4)
      nbody = 1; nl(1) = 4; y0(1) = 0.002; z0(1) = 0.0; dx(1) = 0.5
    case (5)
      nbody = 1; nl(1) = 4; y0(1) = 0.002; z0(1) = 0.0; x0(1) = -3.0; dx(1) = 0.5
    case (6)
      nbody = 1; nl(1) = 2; y0(1) = 0.3; z0(1) = 0.1
    end select
    lfrst(1) = 1
    do b = 2, nbody
      lfrst(b) = lfrst(b - 1) + nl(b - 1)
    end do
    do b = 1, nbody
      do i = 1, nl(b)
        l = lfrst(b) + i - 1
        rl(1, l) = x0(b) + dx(b) * real(i - 1) + 0.05 * rnd()
        rl(2, l) = y0(b) + 0.02 * rnd() * real(i - 1)
        rl(3, l) = z0(b) + 0.02 * rnd() * real(i - 1)
        radl(l) = 0.15 + 0.1 * rnd()
      end do
    end do
    if (ig == 3) then
      ! A zero-length segment and zero end radii.
      rl(:, lfrst(2) + 2) = rl(:, lfrst(2) + 1)
      radl(lfrst(1)) = 0.0
      radl(lfrst(1) + nl(1) - 1) = 0.0
    end if
    if (ig == 6) then
      rl(:, 2) = rl(:, 1) + [0.4, 0.3, -0.2]
    end if
  end subroutine geometry

  subroutine run(s, iysym, betm)
    integer, intent(in) :: s, iysym
    real, intent(in) :: betm
    integer :: b, l, iu, last
    real :: src(nldim, nu), dbl(3, nldim, nu)
    src = src_u
    dbl = dbl_u
    call srdset(betm, xyzref, iysym, nbody, lfrst, nldim, nl, rl, radl, src, dbl)
    write (*, '(A,1X,I0,1X,I0,1X,I0,4ES25.16E3)') 'S', s, nbody, iysym, betm, xyzref
    do b = 1, nbody
      write (*, '(A,4(1X,I0))') 'B', s, b, lfrst(b), nl(b)
    end do
    last = lfrst(nbody) + nl(nbody)
    do l = 1, last
      write (*, '(A,2(1X,I0),4ES25.16E3)') 'N', s, l, rl(:, l), radl(l)
    end do
    do b = 1, nbody
      do l = lfrst(b), lfrst(b) + nl(b) - 2
        do iu = 1, nu
          write (*, '(A,3(1X,I0),4ES25.16E3)') 'Q', s, l, iu, src(l, iu), dbl(:, l, iu)
        end do
      end do
    end do
  end subroutine run

end program probe_srdset
