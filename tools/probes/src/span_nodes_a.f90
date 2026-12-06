! needs: sgutil.f
!
! Probe for MAKESURF's spanwise nodes when the surface gives no Nspanwise
! (amake.f lines 101-150): the sections' y-z arc lengths YZLEN, then for each
! interval its own NSPANS/SSPACES through SPACER: strip edges YPT, control
! points YCP and each section's node IPTLOC. The block is copied from
! amake.f (KSMAX/KPMAX stops left out: every layout here is within them).
!
! Inputs are made from integers (divided by 1000 or 100) so that Rust can
! build them bit for bit. Output, per layout:
!   LAYOUT id nsec
!   SEC isec y z nspan sspace        (the inputs; x does not enter)
!   YZLEN isec value
!   IPT isec iptloc
!   YPT i value                       (i = 1 .. NVS+1)
!   YCP i value                       (i = 1 .. NVS)
program probe_span_nodes_a
  implicit none
  integer, parameter :: ksmax = 500, nsecmax = 12, nfixed = 14, nrand = 40
  real :: xyzles(3, nsecmax), sspaces(nsecmax), yzlen(nsecmax)
  real :: ypt(ksmax + 1), ycp(ksmax)
  integer :: nspans(nsecmax), iptloc(nsecmax)
  integer :: nsec, nvs, il, i, seed

  write (*, '(A)') '# MAKESURF spanwise nodes, no surface Nspanwise (AVL 3.52 amake.f 101-150)'
  seed = 12345
  do il = 1, nfixed + nrand
    call make_layout(il)
    call nodes()
    write (*, '(A, 2I4)') 'LAYOUT', il, nsec
    do i = 1, nsec
      write (*, '(A, I4, 2ES25.16E3, I5, ES25.16E3)') 'SEC', i, xyzles(2, i), xyzles(3, i), &
        nspans(i), sspaces(i)
    end do
    do i = 1, nsec
      write (*, '(A, I4, ES25.16E3)') 'YZLEN', i, yzlen(i)
    end do
    do i = 1, nsec
      write (*, '(A, 2I6)') 'IPT', i, iptloc(i)
    end do
    do i = 1, nvs + 1
      write (*, '(A, I6, ES25.16E3)') 'YPT', i, ypt(i)
    end do
    do i = 1, nvs
      write (*, '(A, I6, ES25.16E3)') 'YCP', i, ycp(i)
    end do
  end do

contains

  integer function rnd(n)
    integer, intent(in) :: n
    seed = mod(seed*1103 + 12345, 65536)
    rnd = mod(seed, n)
  end function rnd

  subroutine set(i, y, z, ns, ss)
    integer, intent(in) :: i, ns
    real, intent(in) :: y, z, ss
    xyzles(1, i) = 0.0
    xyzles(2, i) = y
    xyzles(3, i) = z
    nspans(i) = ns
    sspaces(i) = ss
  end subroutine set

  subroutine make_layout(il)
    integer, intent(in) :: il
    integer :: i
    select case (il)
    case (1) ! straight wing, cosine
      nsec = 2
      call set(1, 0.0, 0.0, 8, 1.0)
      call set(2, 5.0, 0.0, 0, 0.0)
    case (2) ! dihedral
      nsec = 2
      call set(1, 0.0, 0.0, 10, -2.0)
      call set(2, 4.0, real(7)/real(10), 3, 1.0)
    case (3) ! kinked, three intervals
      nsec = 4
      call set(1, 0.0, 0.0, 4, 0.0)
      call set(2, 1.5, 0.0, 6, 1.0)
      call set(3, 3.0, 0.25, 5, -1.5)
      call set(4, 4.5, 1.0, 9, 2.5)
    case (4) ! zero-length interval
      nsec = 3
      call set(1, 0.0, 0.0, 5, 1.0)
      call set(2, 2.0, 0.0, 3, 1.0)
      call set(3, 2.0, 0.0, 0, 0.0)
    case (5) ! Nspan 0 and 1 intervals
      nsec = 4
      call set(1, 0.0, 0.0, 0, 1.0)
      call set(2, 1.0, 0.0, 1, 1.0)
      call set(3, 2.0, 0.0, 1, -3.0)
      call set(4, 3.0, 0.0, 7, 0.0)
    case (6) ! vertical fin (z only)
      nsec = 2
      call set(1, 0.0, 0.0, 6, 1.0)
      call set(2, 0.0, 2.0, 0, 0.0)
    case (7) ! fin pointing down, y going back inward
      nsec = 3
      call set(1, 1.0, 0.0, 4, -1.0)
      call set(2, 0.5, -1.0, 4, 1.0)
      call set(3, 0.0, -2.0, 0, 0.0)
    case (8) ! every spacing parameter class
      nsec = 9
      do i = 1, 9
        call set(i, real(i - 1), 0.0, 3 + i, real(i - 5)/real(2))
      end do
    case (9) ! large spacing values (|Sspace| >= 4)
      nsec = 3
      call set(1, 0.0, 0.0, 6, 4.0)
      call set(2, 1.0, 0.0, 6, -5.5)
      call set(3, 2.0, 0.0, 0, 0.0)
    case (10) ! negative y (left wing given root to tip)
      nsec = 2
      call set(1, 0.0, 0.0, 12, 1.0)
      call set(2, -6.0, 0.5, 0, 0.0)
    case (11) ! sum exactly 500
      nsec = 3
      call set(1, 0.0, 0.0, 250, 1.0)
      call set(2, 10.0, 0.0, 250, -2.0)
      call set(3, 20.0, 0.0, 0, 0.0)
    case (12) ! tiny and huge spans
      nsec = 3
      call set(1, 0.0, 0.0, 3, 1.0)
      call set(2, real(1)/real(1000000), 0.0, 3, 1.0)
      call set(3, 100000.0, 0.0, 0, 0.0)
    case (13) ! many sections, one strip each
      nsec = 12
      do i = 1, 12
        call set(i, real(i*i)/real(10), real(i)/real(7), 1, 0.0)
      end do
    case (14) ! all intervals Nspan 0: no strips at all
      nsec = 3
      call set(1, 0.0, 0.0, 0, 1.0)
      call set(2, 1.0, 0.0, 0, 1.0)
      call set(3, 2.0, 0.0, 0, 1.0)
    case default ! random
      nsec = 2 + rnd(9)
      do i = 1, nsec
        call set(i, real(rnd(20001) - 10000)/real(1000), real(rnd(8001) - 4000)/real(1000), &
          rnd(16), real(rnd(1201) - 600)/real(100))
      end do
    end select
  end subroutine make_layout

  subroutine nodes()
    real :: dy, dz, dyzlen, fspace(2*ksmax + 2)
    integer :: isec, nvint, nspace, n, ivs
    ! amake.f lines 101-107
    yzlen(1) = 0.
    do isec = 2, nsec
      dy = xyzles(2, isec) - xyzles(2, isec - 1)
      dz = xyzles(3, isec) - xyzles(3, isec - 1)
      yzlen(isec) = yzlen(isec - 1) + sqrt(dy*dy + dz*dz)
    end do
    ! amake.f lines 123-149 (NVS1 = 0 branch)
    nvs = 0
    ypt(1) = yzlen(1)
    iptloc(1) = 1
    do isec = 1, nsec - 1
      dyzlen = yzlen(isec + 1) - yzlen(isec)
      nvint = nspans(isec)
      nspace = 2*nvint + 1
      call spacer(nspace, sspaces(isec), fspace)
      do n = 1, nvint
        ivs = nvs + n
        ycp(ivs) = ypt(nvs + 1) + dyzlen*fspace(2*n)
        ypt(ivs + 1) = ypt(nvs + 1) + dyzlen*fspace(2*n + 1)
      end do
      iptloc(isec + 1) = nvs + nvint + 1
      nvs = nvs + nvint
    end do
  end subroutine nodes

end program probe_span_nodes_a
