! needs: userio.f
!
! Probe for AVL's RDLINE (ainput.f): which lines of a .avl file it returns,
! with their line numbers and text LINE(1:NLINE) (T160).
!
! RDLINE sits in ainput.f next to INPUT, which needs most of AVL to link, so
! the subroutine between the BEGIN and END markers is copied verbatim from
! ainput.f lines 1260-1295; a Rust test checks that it still matches the
! pinned source. The input is tools/probes/data/rdline_lines.txt, read into a
! CHARACTER*256 LINE as INPUT does.
!
! Output rows: ILINE NLINE [LINE(1:NLINE)], one per significant line, then
! a last row "EOF ILINE".
      PROGRAM PRDLINE
      CHARACTER*256 LINE
      CHARACTER*(*) INPUT
      PARAMETER (INPUT='../../../tools/probes/data/rdline_lines.txt')
C
      WRITE(*,'(A)') '# RDLINE from AVL 3.52 ainput.f on '//
     &  'tools/probes/data/rdline_lines.txt'
      WRITE(*,'(A)') '# ILINE NLINE [LINE(1:NLINE)]; '//
     &  'last row: EOF ILINE'
      OPEN(10, FILE=INPUT, STATUS='OLD', ACTION='READ')
      ILINE = 0
 10   CALL RDLINE(10,LINE,NLINE,ILINE)
      IF(LINE .EQ. 'EOF ') THEN
        WRITE(*,'(A,1X,I0)') 'EOF', ILINE
        STOP
      ENDIF
      WRITE(*,'(I0,1X,I0,1X,A)') ILINE, NLINE, '['//LINE(1:NLINE)//']'
      GO TO 10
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
