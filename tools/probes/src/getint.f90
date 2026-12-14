! needs: userio.f
!
! Probe for AVL's GETINT (userio.f): how many fields it counts on a line and
! which values its list-directed READ gives them (T895; same input lines as the GETFLT probe).
!
! The input lines are tools/probes/data/getflt_lines.txt. Each line is parsed
! with N = 0 (all fields) and N = 3, into an array filled beforehand with
! 7777, so fields that READ leaves unchanged (null values such as "1,,2",
! or fields after a "/") show as 7777. Lines on which AVL itself stops with a
! Fortran runtime error (READ runs past the end of the line) cannot be read in
! this process, so every line is parsed in a child process (this program run
! with arguments LINE NINP), and a child that fails is reported as status 2.
!
! Output rows: LINE NINP STATUS N A(1:N)
!   STATUS 0 = parsed, 1 = GETINT returned ERROR (N = 0), 2 = runtime error.
program probe_getint
  implicit none
  character(len=*), parameter :: input = '../../../tools/probes/data/getflt_lines.txt'
  integer, parameter :: ninps(2) = [0, 3]
  character(len=200) :: line
  character(len=512) :: self, cmd
  character(len=32) :: arg
  integer :: iline, nlines, ninp, k, ios, stat

  if (command_argument_count() == 2) then
    call get_command_argument(1, arg)
    read (arg, *) iline
    call get_command_argument(2, arg)
    read (arg, *) ninp
    call one(iline, ninp)
    stop
  end if

  write (*, '(A)') '# GETINT from AVL 3.52 userio.f on tools/probes/data/getflt_lines.txt'
  write (*, '(A)') '# LINE NINP STATUS(0 ok, 1 ERROR, 2 runtime error) N A(1:N); 7777 = unchanged'
  call get_command_argument(0, self)
  open (10, file=input, status='old', action='read')
  nlines = 0
  do
    read (10, '(A)', iostat=ios) line
    if (ios /= 0) exit
    nlines = nlines + 1
  end do
  close (10)

  do iline = 1, nlines
    do k = 1, 2
      flush (6)
      write (cmd, '(A,1X,I0,1X,I0,A)') trim(self), iline, ninps(k), ' 2>/dev/null'
      call execute_command_line(trim(cmd), exitstat=stat)
      if (stat /= 0) write (*, '(I0,1X,I0,1X,I0)') iline, ninps(k), 2
    end do
  end do

contains

  subroutine one(il, ni)
    integer, intent(in) :: il, ni
    integer :: a(130)
    logical :: error
    integer :: n, i
    open (10, file=input, status='old', action='read')
    do i = 1, il
      read (10, '(A)') line
    end do
    close (10)
    a = 7777
    n = ni
    call getint(line, a, n, error)
    if (error) then
      write (*, '(I0,1X,I0,1X,I0,1X,I0)') il, ni, 1, n
    else
      write (*, '(I0,1X,I0,1X,I0,1X,I0,*(1X,I0))') il, ni, 0, n, a(1:n)
    end if
    flush (6)
  end subroutine one

end program probe_getint
