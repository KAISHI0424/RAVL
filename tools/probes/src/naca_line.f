! needs: userio.f
!
! Probe for the NACA designator line of AVL's NACA keyword (T176):
! READ(LINE,*) IDES reads the whole 256-character LINE that RDLINE returns,
! including an inline '!' comment, with gfortran's list-directed integer
! rules. The lines between the BEGIN and END markers are copied verbatim
! from ainput.f lines 672-674 (they sit inline in INPUT, which needs most of
! AVL to link), as is RDLINE; a Rust test checks that they still match the
! pinned source. The block is wrapped in a subroutine so its ERR=990 has a
! target.
!
! The input is tools/probes/data/naca_lines.txt: every significant line is
! one case. IDES is set to -999 before each READ, so a null value (which
! leaves IDES unchanged) shows as -999.
!
! Output rows: "ILINE IDES", "ILINE BAD" (AVL's read error: it stops
! reading the file), and a last row "EOF ILINE".
      PROGRAM PNACA
      CHARACTER*256 LINE
      LOGICAL OK
      CHARACTER*(*) INPUT
      PARAMETER (INPUT='../../../tools/probes/data/naca_lines.txt')
C
      WRITE(*,'(A)') '# NACA designator READ from AVL 3.52 '//
     &  'ainput.f on tools/probes/data/naca_lines.txt'
      WRITE(*,'(A)') '# ILINE IDES or ILINE BAD; last row: EOF ILINE'
      OPEN(10, FILE=INPUT, STATUS='OLD', ACTION='READ')
      ILINE = 0
 10   IDES = -999
      CALL NACAD(10,LINE,NLINE,ILINE,IDES,OK)
      IF(LINE .EQ. 'EOF ') THEN
        WRITE(*,'(A,1X,I0)') 'EOF', ILINE
        STOP
      ENDIF
      IF(OK) THEN
        WRITE(*,'(I0,1X,I0)') ILINE, IDES
      ELSE
        WRITE(*,'(I0,1X,A)') ILINE, 'BAD'
      ENDIF
      GO TO 10
      END

      SUBROUTINE NACAD(LUN,LINE,NLINE,ILINE,IDES,OK)
      CHARACTER*256 LINE
      LOGICAL OK
C---- BEGIN copied from ainput.f
C------ read NACA 4-digit designator
        CALL RDLINE(LUN,LINE,NLINE,ILINE)
        READ(LINE,*,ERR=990) IDES
C---- END copied from ainput.f
      OK = .TRUE.
      RETURN
 990  OK = .FALSE.
      RETURN
      END

C---- BEGIN copied from ainput.f
      SUBROUTINE RDLINE(LUN,LINE,NLINE,ILINE)
C-----------------------------------------------------------------------
C     Reads next non-comment line from logical unit LU
C     Strips off leading blanks
C     Ignores everything after and including "!"
C
C     LINE returns the line
C     NLINE returns the number of characters in non-blank portion
C
C     If e.o.f. is reached, LINE returns 'EOF'
C     If read error occurs, LINE returns 'ERR'
C-----------------------------------------------------------------------
      CHARACTER*(*) LINE
C
 1000 FORMAT(A)
   20 READ (LUN,1000,END=80,ERR=90) LINE
      ILINE = ILINE + 1
C
C---- skip comment line
      IF(INDEX('!#',LINE(1:1)) .NE. 0) GO TO 20
C
C---- skip blank line
      IF(LINE.EQ.' ') GO TO 20
C
C---- strip off leading blanks and do normal return after significant line
      CALL STRIP(LINE,NLINE)
      KEXL = INDEX(LINE(1:NLINE),'!')
      IF(KEXL.GT.1) NLINE = KEXL-1
      RETURN
C
   80 LINE = 'EOF '
      RETURN
C
   90 LINE = 'ERR '
      RETURN
      END
C---- END copied from ainput.f
