! needs:
!
! Probe for the list-directed READ (LINE,*) of reals that AVL uses for most
! numeric lines of its input files (for example ainput.f: READ (LINE,*,ERR=990)
! SREF,CREF,BREF), compiled with AVL's flags (T150). No AVL routine is called:
! this records what gfortran's READ itself does with each line.
!
! The input lines are tools/probes/data/getflt_lines.txt, read into a
! CHARACTER*200 variable as AVL reads a line into LINE. Each line is read with
! N = 1, 3 and 6 items into an array filled beforehand with 7777.0, so null
! items (",,", "3*", items after "/") show as 7777.
!
! Output rows: LINE N STATUS A(1:N)
!   STATUS 0 = read, 1 = ERR= (not a number), 3 = END= (the line ended first;
!   AVL has no END= there and stops with a runtime error).
program probe_read_list
  implicit none
  character(len=*), parameter :: input = '../../../tools/probes/data/getflt_lines.txt'
  integer, parameter :: ns(3) = [1, 3, 6]
  character(len=200) :: line
  real :: a(6)
  integer :: iline, k, n, i, ios

  write (*, '(A)') '# READ (LINE,*) of N reals (gfortran -fdefault-real-8) on tools/probes/data/getflt_lines.txt'
  write (*, '(A)') '# LINE N STATUS(0 ok, 1 ERR, 3 END) A(1:N); 7777 = unchanged'
  open (10, file=input, status='old', action='read')
  iline = 0
  do
    read (10, '(A)', iostat=ios) line
    if (ios /= 0) exit
    iline = iline + 1
    do k = 1, 3
      n = ns(k)
      a = 7777.0
      read (line, *, err=10, end=20) (a(i), i=1, n)
      write (*, '(I0,1X,I0,1X,I0,*(ES25.16E3))') iline, n, 0, a(1:n)
      cycle
10    write (*, '(I0,1X,I0,1X,I0)') iline, n, 1
      cycle
20    write (*, '(I0,1X,I0,1X,I0)') iline, n, 3
    end do
  end do
  close (10)
end program probe_read_list
