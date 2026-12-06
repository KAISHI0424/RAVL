! needs:
!
! Probe for the list-directed READ (LINE,*) IYSYM, IZSYM, ZSYM of AVL's
! header (ainput.f): two default INTEGERs and a REAL, compiled with AVL's
! flags (T151). No AVL routine is called: this records what gfortran's READ
! itself does with each line of tools/probes/data/getflt_lines.txt.
!
! Output rows: LINE STATUS I1 I2 R, with every variable set to 7777
! beforehand (null items keep it). STATUS 0 = read, 1 = ERR= (not a number
! of the right type), 3 = END= (the line ended first).
program probe_read_ints
  implicit none
  character(len=*), parameter :: input = '../../../tools/probes/data/getflt_lines.txt'
  character(len=200) :: line
  integer :: i1, i2, iline, ios
  real :: r

  write (*, '(A)') '# READ (LINE,*) I1, I2, R (INTEGER, INTEGER, REAL) on tools/probes/data/getflt_lines.txt'
  write (*, '(A)') '# LINE STATUS(0 ok, 1 ERR, 3 END) I1 I2 R; 7777 = unchanged'
  open (10, file=input, status='old', action='read')
  iline = 0
  do
    read (10, '(A)', iostat=ios) line
    if (ios /= 0) exit
    iline = iline + 1
    i1 = 7777
    i2 = 7777
    r = 7777.0
    read (line, *, err=10, end=20) i1, i2, r
    write (*, '(I0,1X,I0,2(1X,I0),ES25.16E3)') iline, 0, i1, i2, r
    cycle
10  write (*, '(I0,1X,I0)') iline, 1
    cycle
20  write (*, '(I0,1X,I0)') iline, 3
  end do
  close (10)
end program probe_read_ints
