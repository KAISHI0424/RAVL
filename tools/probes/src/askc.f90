! needs: userio.f
!
! Probe for AVL's ASKC (userio.f): how it splits a typed line into a
! 4-character upper-case command and the argument text (T926).
!
! The input lines are tools/probes/data/askc_lines.txt, read through
! ASKC's own READ(*,...) with standard input connected to that file. The
! argument variable is CHARACTER*80, as MODE's COMARG and PARMOD's.
! ASKC's prompt ('#   c>  ') goes to standard output too; each result
! follows its prompt on the same line.
!
! Output rows (after the prompt): [COMAND]|[CARGS] with CARGS's 80
! characters in full.
program probe_askc
  implicit none
  character(len=*), parameter :: input = '../../../tools/probes/data/askc_lines.txt'
  character(len=4) :: comand
  character(len=80) :: cargs
  integer :: nlines, ios, i
  character(len=200) :: line

  open (10, file=input, status='old', action='read')
  nlines = 0
  do
    read (10, '(A)', iostat=ios) line
    if (ios /= 0) exit
    nlines = nlines + 1
  end do
  close (10)

  write (*, '(A)') '# ASKC from AVL 3.52 userio.f on tools/probes/data/askc_lines.txt'
  write (*, '(A)') '# each result: prompt "#   c>  ", then [COMAND]|[CARGS] (80 characters)'
  open (5, file=input, status='old', action='read')
  do i = 1, nlines
    call askc('#^', comand, cargs)
    write (*, '(A,A,A,A,A)') '[', comand, ']|[', cargs, ']'
  end do
end program probe_askc
