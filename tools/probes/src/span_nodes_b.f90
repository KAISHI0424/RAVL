! needs: sgutil.f
!
! Probe for MAKESURF's spanwise nodes when the surface gives Nspanwise
! (NVS1 not 0; amake.f lines 101-107 and 152-226): SPACER over the whole
! span, each interior section's nearest node IPTLOC, the fudge that moves the
! nodes onto the sections, and AVL's stop when two sections share a node
! ("Cannot adjust spanwise spacing at section ISEC"). The block is copied from
! amake.f, with the STOP replaced by recording ISEC (the KPMAX stop is left
! out: every layout here is within it).
!
! Inputs are made from integers so that Rust can build them bit for bit.
! Output, per layout:
!   LAYOUT id nsec nvs sspace
!   SEC isec y z
!   STOP isec                         (AVL stops; nothing else follows)
!   or: IPT isec iptloc, YPT i value (i = 1 .. NVS+1), YCP i value (1 .. NVS)
program probe_span_nodes_b
  implicit none
  integer, parameter :: ksmax = 500, nsecmax = 12, nfixed = 16, nrand = 60
  real :: xyzles(3, nsecmax), yzlen(nsecmax), sspace
  real :: ypt(ksmax + 1), ycp(ksmax)
  integer :: iptloc(nsecmax)
  integer :: nsec, nvs, il, i, seed, istop

  write (*, '(A)') '# MAKESURF spanwise nodes from the surface Nspanwise (AVL 3.52 amake.f 101-107, 152-226)'
  seed = 4321
  do il = 1, nfixed + nrand
    call make_layout(il)
    write (*, '(A, 3I5, ES25.16E3)') 'LAYOUT', il, nsec, nvs, sspace
    do i = 1, nsec
      write (*, '(A, I4, 2ES25.16E3)') 'SEC', i, xyzles(2, i), xyzles(3, i)
    end do
    call nodes()
    if (istop > 0) then
      write (*, '(A, I4)') 'STOP', istop
      cycle
    end if
    do i = 1, nsec
      write (*, '(A, 2I6)') 'IPT', i, iptloc(i)
    end do
    do i = 1, max(nvs, 0) + 1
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

  subroutine set(i, y, z)
    integer, intent(in) :: i
    real, intent(in) :: y, z
    xyzles(1, i) = 0.0
    xyzles(2, i) = y
    xyzles(3, i) = z
  end subroutine set

  subroutine make_layout(il)
    integer, intent(in) :: il
    integer :: i
    select case (il)
    case (1) ! two sections, cosine
      nsec = 2; nvs = 8; sspace = 1.0
      call set(1, 0.0, 0.0); call set(2, 5.0, 0.0)
    case (2) ! kinked, enough strips
      nsec = 3; nvs = 12; sspace = 1.0
      call set(1, 0.0, 0.0); call set(2, 2.0, 0.0); call set(3, 5.0, 1.0)
    case (3) ! too few strips: 1 strip, 3 sections
      nsec = 3; nvs = 1; sspace = 0.0
      call set(1, 0.0, 0.0); call set(2, 1.0, 0.0); call set(3, 2.0, 0.0)
    case (4) ! 2 strips, 5 sections
      nsec = 5; nvs = 2; sspace = 1.0
      do i = 1, 5
        call set(i, real(i - 1), 0.0)
      end do
    case (5) ! 4 strips, 3 sections, equal
      nsec = 3; nvs = 4; sspace = 0.0
      call set(1, 0.0, 0.0); call set(2, 1.0, 0.0); call set(3, 2.0, 0.0)
    case (6) ! negative Nspanwise, 3 sections: stops
      nsec = 3; nvs = -3; sspace = 1.0
      call set(1, 0.0, 0.0); call set(2, 1.0, 0.0); call set(3, 2.0, 0.0)
    case (7) ! negative Nspanwise, 2 sections: loads with no strips
      nsec = 2; nvs = -3; sspace = 1.0
      call set(1, 0.0, 0.0); call set(2, 2.0, 0.0)
    case (8) ! sine spacing, sections close to the root
      nsec = 4; nvs = 20; sspace = 2.0
      call set(1, 0.0, 0.0); call set(2, 0.5, 0.0); call set(3, 1.0, 0.0); call set(4, 10.0, 0.0)
    case (9) ! negative sine, sections close to the tip
      nsec = 4; nvs = 20; sspace = -2.0
      call set(1, 0.0, 0.0); call set(2, 9.0, 0.0); call set(3, 9.5, 0.0); call set(4, 10.0, 0.0)
    case (10) ! node exactly halfway between two sections (tie goes to the first)
      nsec = 3; nvs = 2; sspace = 0.0
      call set(1, 0.0, 0.0); call set(2, real(1)/real(4), 0.0); call set(3, 1.0, 0.0)
    case (11) ! dihedral fin
      nsec = 3; nvs = 9; sspace = -1.5
      call set(1, 0.0, 0.0); call set(2, 1.0, 1.0); call set(3, 1.0, 3.0)
    case (12) ! zero-length interval: two sections on top of each other
      nsec = 3; nvs = 10; sspace = 1.0
      call set(1, 0.0, 0.0); call set(2, 2.0, 0.0); call set(3, 2.0, 0.0)
    case (13) ! 500 strips, 6 sections
      nsec = 6; nvs = 500; sspace = 1.0
      do i = 1, 6
        call set(i, real((i - 1)*(i - 1)), real(i)/real(3))
      end do
    case (14) ! |Sspace| >= 4
      nsec = 3; nvs = 10; sspace = 4.5
      call set(1, 0.0, 0.0); call set(2, 1.0, 0.0); call set(3, 3.0, 0.0)
    case (15) ! 12 sections, 11 strips: one per interval if they land right
      nsec = 12; nvs = 11; sspace = 0.0
      do i = 1, 12
        call set(i, real(i - 1), 0.0)
      end do
    case (16) ! 12 uneven sections, 11 strips
      nsec = 12; nvs = 11; sspace = 1.0
      do i = 1, 12
        call set(i, real(i*i)/real(10), 0.0)
      end do
    case default ! random
      nsec = 2 + rnd(7)
      nvs = 1 + rnd(30)
      sspace = real(rnd(801) - 400)/real(100)
      do i = 1, nsec
        call set(i, real(rnd(20001) - 10000)/real(1000), real(rnd(8001) - 4000)/real(1000))
      end do
    end select
  end subroutine make_layout

  subroutine nodes()
    real :: dy, dz, fspace(2*ksmax + 2), yptloc, yptdel, ypt1, yscale
    integer :: isec, nspace, ivs, npt, ipt, ipt1, ipt2
    istop = 0
    ! amake.f lines 101-107
    yzlen(1) = 0.
    do isec = 2, nsec
      dy = xyzles(2, isec) - xyzles(2, isec - 1)
      dz = xyzles(3, isec) - xyzles(3, isec - 1)
      yzlen(isec) = yzlen(isec - 1) + sqrt(dy*dy + dz*dz)
    end do
    ! amake.f lines 157-226 (NVS1 not 0)
    nspace = 2*nvs + 1
    call spacer(nspace, sspace, fspace)
    ypt(1) = yzlen(1)
    do ivs = 1, nvs
      ycp(ivs) = yzlen(1) + (yzlen(nsec) - yzlen(1))*fspace(2*ivs)
      ypt(ivs + 1) = yzlen(1) + (yzlen(nsec) - yzlen(1))*fspace(2*ivs + 1)
    end do
    npt = nvs + 1
    do isec = 2, nsec - 1
      yptloc = 1.0e9
      iptloc(isec) = 1
      do ipt = 1, npt
        yptdel = abs(yzlen(isec) - ypt(ipt))
        if (yptdel .lt. yptloc) then
          yptloc = yptdel
          iptloc(isec) = ipt
        end if
      end do
    end do
    iptloc(1) = 1
    iptloc(nsec) = npt
    do isec = 2, nsec - 1
      ipt1 = iptloc(isec - 1)
      ipt2 = iptloc(isec)
      if (ipt1 .eq. ipt2) then
        istop = isec
        return
      end if
      ypt1 = ypt(ipt1)
      yscale = (yzlen(isec) - yzlen(isec - 1))/(ypt(ipt2) - ypt(ipt1))
      do ipt = ipt1, ipt2 - 1
        ypt(ipt) = yzlen(isec - 1) + yscale*(ypt(ipt) - ypt1)
      end do
      do ivs = ipt1, ipt2 - 1
        ycp(ivs) = yzlen(isec - 1) + yscale*(ycp(ivs) - ypt1)
      end do
      ipt1 = iptloc(isec)
      ipt2 = iptloc(isec + 1)
      if (ipt1 .eq. ipt2) then
        istop = isec
        return
      end if
      ypt1 = ypt(ipt1)
      yscale = (ypt(ipt2) - yzlen(isec))/(ypt(ipt2) - ypt(ipt1))
      do ipt = ipt1, ipt2 - 1
        ypt(ipt) = yzlen(isec) + yscale*(ypt(ipt) - ypt1)
      end do
      do ivs = ipt1, ipt2 - 1
        ycp(ivs) = yzlen(isec) + yscale*(ycp(ivs) - ypt1)
      end do
    end do
  end subroutine nodes

end program probe_span_nodes_b
