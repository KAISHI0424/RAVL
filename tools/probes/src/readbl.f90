! needs: airutil.f, userio.f, sgutil.f, spline.f
!
! Probe for AVL's READBL (airutil.f), which reads AFILE airfoil and BFILE body
! coordinate files: the name line, the optional GETFLT domain line, and the
! READ(LU,*) XBT, YBT pairs, a list-directed READ that may span lines (T165).
!
! The input is tools/probes/data/coord_files.txt: many small coordinate files,
! each starting with a line "@@@@ FILE". Every file is written to a scratch
! file in reference/build/probes/ and read by READBL with IBX = 300 and
! NBX = 1, as AVL's INPUT calls it, in a child process (this program run with
! argument K), because READBL stops the program on too many points or
! elements and a READ can fail at run time.
!
! Output, per file K:
!   S K                          (before the child runs)
!   R K NBL NB [NAME]            (READBL returned NBL elements, NB points)
!   P K I X Y                    (one row per point, I = 1..NB, if NBL > 0)
!   D K                          (the child finished)
! READBL's own messages appear between them (" File READ error:  ...").
! No D row means the child stopped (STOP or a runtime error).
program probe_readbl
  implicit none
  character(len=*), parameter :: input = '../../../tools/probes/data/coord_files.txt'
  character(len=*), parameter :: scratch = '../../build/probes/readbl_'
  character(len=400) :: line
  character(len=512) :: self, cmd
  character(len=32) :: arg
  integer :: k, nfiles, ios, stat

  if (command_argument_count() == 1) then
    call get_command_argument(1, arg)
    read (arg, *) k
    call one(k)
    stop
  end if

  write (*, '(A)') '# READBL from AVL 3.52 airutil.f on tools/probes/data/coord_files.txt'
  write (*, '(A)') '# S K; R K NBL NB [NAME]; P K I X Y; D K (no D: the child stopped)'
  call get_command_argument(0, self)
  open (10, file=input, status='old', action='read')
  nfiles = 0
  do
    read (10, '(A)', iostat=ios) line
    if (ios /= 0) exit
    if (line(1:9) == '@@@@ FILE') nfiles = nfiles + 1
  end do
  close (10)
  do k = 1, nfiles
    write (*, '(A,1X,I0)') 'S', k
    flush (6)
    write (cmd, '(A,1X,I0,A)') trim(self), k, ' 2>/dev/null'
    call execute_command_line(trim(cmd), exitstat=stat)
    ! A child that stopped leaves its scratch file behind.
    write (cmd, '(A,I0,A)') scratch, k, '.dat'
    open (11, file=trim(cmd), iostat=ios)
    if (ios == 0) close (11, status='delete')
  end do

contains

  subroutine one(k)
    integer, intent(in) :: k
    integer, parameter :: ibx = 300, nbx = 1
    real :: xb(ibx, nbx), yb(ibx, nbx), xinl, xout, ybot, ytop
    integer :: iib(nbx), nbl, i, n, ios, nl
    character(len=80) :: name
    character(len=64) :: fname
    character(len=100000) :: big
    write (fname, '(A,I0,A)') scratch, k, '.dat'
    ! Copy file K, line by line, keeping every character of each line.
    open (10, file=input, status='old', action='read')
    open (11, file=fname, status='replace', action='write')
    n = 0
    do
      read (10, '(A)', iostat=ios, size=nl, advance='no') big
      if (ios > 0) exit
      if (ios == -1) exit
      if (big(1:9) == '@@@@ FILE') then
        n = n + 1
        if (n > k) exit
      else if (n == k) then
        write (11, '(A)') big(1:nl)
      end if
    end do
    close (10)
    close (11)
    iib = 0
    nbl = -1
    name = '?'
    call readbl(fname, ibx, nbx, xb, yb, iib, nbl, name, xinl, xout, ybot, ytop)
    write (*, '(A,1X,I0,1X,I0,1X,I0,1X,A)') 'R', k, nbl, iib(1), '['//trim(name)//']'
    if (nbl > 0) then
      do i = 1, iib(1)
        write (*, '(A,1X,I0,1X,I0,2ES25.16E3)') 'P', k, i, xb(i, 1), yb(i, 1)
      end do
    end if
    open (11, file=fname)
    close (11, status='delete')
    write (*, '(A,1X,I0)') 'D', k
    flush (6)
  end subroutine one

end program probe_readbl
