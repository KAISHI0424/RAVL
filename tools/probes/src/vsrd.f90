! needs: aic.f
!
! Probe for AVL's VSRD (aic.f): velocity at control points induced by the
! source and doublet lines of one or more bodies, with y and z images and
! Prandtl-Glauert scaling, per unit apparent-freestream component (T144).
!
! Two body-line geometries (one body of 6 nodes; two bodies of 4 and 5
! nodes), each at BETM = 1 and 0.6 and with every pair of symmetry flags
! (IYSYM, IZSYM) in (0,0) (1,0) (-1,0) (0,1) (0,-1) (1,1) (-1,-1), with
! symmetry planes off the origin (YSYM = 0.3, ZSYM = -0.2), plus two cases
! with core factors SRCORE = 0 and -0.1. Node positions, radii, strengths
! and control points come from a fixed-seed generator, the same for every
! setup of a geometry.
!
! Output, per setup S:
!   S s NBODY IYSYM YSYM IZSYM ZSYM BETM SRCORE NC NU
!   B s b LFRST NL                      (per body)
!   N s l X Y Z RADL                    (per node)
!   Q s l iu SRC_U DBL_U(1) DBL_U(2) DBL_U(3)
!   C s i X Y Z                         (per control point)
!   W s i iu U V W                      (WC_U(1..3,i,iu))
program probe_vsrd
  implicit none
  integer, parameter :: nldim = 20, ncdim = 6, nu = 6
  real :: rl(3, nldim), radl(nldim), src_u(nldim, nu), dbl_u(3, nldim, nu)
  real :: rc(3, ncdim), wc_u(3, ncdim, nu)
  integer :: lfrst(2), nl(2), nbody, nc, ig, ib, is, s
  integer :: sym(2, 7) = reshape([0, 0, 1, 0, -1, 0, 0, 1, 0, -1, 1, 1, -1, -1], [2, 7])
  real :: betms(2) = [1.0, 0.6]
  integer(8) :: seed

  write (*, '(A)') '# VSRD from AVL 3.52 aic.f'
  write (*, '(A)') '# S s NBODY IYSYM YSYM IZSYM ZSYM BETM SRCORE NC NU; B s b LFRST NL; '// &
    'N s l X Y Z RADL; Q s l iu SRC DBLX DBLY DBLZ; C s i X Y Z; W s i iu U V W'
  s = 0
  do ig = 1, 2
    call geometry(ig)
    do ib = 1, 2
      do is = 1, 7
        s = s + 1
        call run(s, sym(1, is), sym(2, is), betms(ib), 0.25)
      end do
    end do
  end do
  call geometry(1)
  s = s + 1
  call run(s, 0, 0, 1.0, 0.0)
  s = s + 1
  call run(s, 1, 1, 0.6, -0.1)

contains

  real function rnd()
    ! Park-Miller generator (no integer overflow), values in (-1, 1).
    seed = mod(seed * 48271_8, 2147483647_8)
    rnd = 2.0 * real(seed) / 2147483647.0 - 1.0
  end function rnd

  subroutine geometry(ig)
    integer, intent(in) :: ig
    integer :: l, k, iu, i, b
    real :: y0(2), z0(2)
    seed = 4242_8 + ig
    if (ig == 1) then
      nbody = 1
      nl(1) = 6
    else
      nbody = 2
      nl(1) = 4
      nl(2) = 5
    end if
    y0 = [0.0, 1.2]
    z0 = [0.0, -0.4]
    lfrst(1) = 1
    if (nbody == 2) lfrst(2) = nl(1) + 1
    do b = 1, nbody
      do i = 1, nl(b)
        l = lfrst(b) + i - 1
        rl(1, l) = 0.8 * real(i - 1) + 0.1 * rnd()
        rl(2, l) = y0(b) + 0.05 * rnd()
        rl(3, l) = z0(b) + 0.05 * rnd()
        radl(l) = 0.1 + 0.05 * rnd()
      end do
    end do
    do l = 1, lfrst(nbody) + nl(nbody) - 1
      do iu = 1, nu
        src_u(l, iu) = rnd()
        do k = 1, 3
          dbl_u(k, l, iu) = rnd()
        end do
      end do
    end do
    nc = 4
    do i = 1, nc
      rc(1, i) = 2.0 + 2.0 * rnd()
      rc(2, i) = 1.0 + rnd()
      rc(3, i) = 0.5 * rnd() + 0.3
    end do
  end subroutine geometry

  subroutine run(s, iysym, izsym, betm, srcore)
    integer, intent(in) :: s, iysym, izsym
    real, intent(in) :: betm, srcore
    real, parameter :: ysym = 0.3, zsym = -0.2
    integer :: b, l, i, iu
    call vsrd(betm, iysym, ysym, izsym, zsym, srcore, nbody, lfrst, nldim, &
              nl, rl, radl, nu, src_u, dbl_u, nc, rc, wc_u, ncdim)
    write (*, '(A,1X,I0,1X,I0,1X,I0,ES25.16E3,1X,I0,3ES25.16E3,1X,I0,1X,I0)') &
      'S', s, nbody, iysym, ysym, izsym, zsym, betm, srcore, nc, nu
    do b = 1, nbody
      write (*, '(A,4(1X,I0))') 'B', s, b, lfrst(b), nl(b)
    end do
    do l = 1, lfrst(nbody) + nl(nbody) - 1
      write (*, '(A,2(1X,I0),4ES25.16E3)') 'N', s, l, rl(:, l), radl(l)
      do iu = 1, nu
        write (*, '(A,3(1X,I0),4ES25.16E3)') 'Q', s, l, iu, src_u(l, iu), dbl_u(:, l, iu)
      end do
    end do
    do i = 1, nc
      write (*, '(A,2(1X,I0),3ES25.16E3)') 'C', s, i, rc(:, i)
    end do
    do i = 1, nc
      do iu = 1, nu
        write (*, '(A,3(1X,I0),3ES25.16E3)') 'W', s, i, iu, wc_u(:, i, iu)
      end do
    end do
  end subroutine run

end program probe_vsrd
