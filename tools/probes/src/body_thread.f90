! needs: airutil.f spline.f userio.f
!
! Probe for the BFILE thread-line block of AVL's INPUT (ainput.f lines
! 961-977): READBL with NBLDS = 1, then, for more than 2 points, GETCAM with
! LNORM false and NBOD = MIN(50, IBX) points. Run on the sample bodies
! (fuseBD.dat, fuseSupra.dat) and every body shape of the BFILE scenarios in
! tests/data/avl-quirks/bfile/ that AVL builds a body from.
!
! Output: one row per file: file ID, NB, NBOD, XBOD(1..NBOD), YBOD(1..NBOD),
! TBOD(1..NBOD). Messages that LEFIND or SINVRT print come before the row.
program probe_body_thread
  implicit none
  integer, parameter :: ibx = 300, nf = 8
  character(len=48) :: files(nf) = [character(len=48) :: &
    'fuseBD.dat', 'fuseSupra.dat', &
    '../../../tests/data/avl-quirks/bfile/pod.dat', &
    '../../../tests/data/avl-quirks/bfile/pod2.dat', &
    '../../../tests/data/avl-quirks/bfile/p3.dat', &
    '../../../tests/data/avl-quirks/bfile/foil.dat', &
    '../../../tests/data/avl-quirks/bfile/noname.dat', &
    '../../../tests/data/avl-quirks/bfile/sep999.dat']
  real :: xb(ibx), yb(ibx), xbod(ibx), ybod(ibx), tbod(ibx)
  real :: xinl, xout, ybot, ytop
  integer :: nb, nbl, nblds, nbod, k
  character(len=80) :: aname

  write (*, '(A)') '# BFILE thread line of AVL 3.52 INPUT (ainput.f), on the sample and scenario body files'
  write (*, '(A)') '# columns: file ID, NB, NBOD, XBOD(1..NBOD), YBOD(1..NBOD), TBOD(1..NBOD)'
  do k = 1, nf
    nblds = 1
    call readbl(trim(files(k)), ibx, nblds, xb, yb, nb, nbl, aname, xinl, xout, ybot, ytop)
    if (nb .le. 2) then
      write (*, '(A, A)') '# not a body: ', trim(files(k))
      cycle
    end if
    nbod = min(50, ibx)
    call getcam(xb, yb, nb, xbod, ybod, tbod, nbod, .false.)
    write (*, '(I3, I5, I4, 2000ES25.16E3)') k, nb, nbod, xbod(1:nbod), ybod(1:nbod), tbod(1:nbod)
  end do
end program probe_body_thread
