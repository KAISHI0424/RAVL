! needs: userio.f
!
! Probe for the file-name lines of AVL's AFILE and BFILE keywords (T172):
! the name AVL takes from the line after the keyword (ainput.f lines 839-859
! for AFILE and 940-961 for BFILE: double quotes, LINE(1:NLINE), STRIP, the
! CHARACTER*256 CNAME).
!
! The blocks between the BEGIN and END markers are copied verbatim from
! ainput.f (they sit inline in INPUT, which needs most of AVL to link), as is
! RDLINE (lines 1260-1295); a Rust test checks that they still match the pinned source. Each
! block is wrapped in a subroutine so its "GO TO 10" (bad quotes) has a
! target. The input is tools/probes/data/file_name_lines.txt: every
! significant line is one case. The file is read twice, once through each
! block.
!
! Output rows (other rows are AVL's own messages, which start with a blank):
!   @A ILINE [CNAME(1:NCN)]   name taken by the AFILE block
!   @A ILINE BAD              bad quotes (AVL skips the keyword)
!   @A EOF ILINE              end of the file
! and the same with @B for the BFILE block.
      PROGRAM PFNAME
      CHARACTER*256 LINE, CNAME
      LOGICAL OK
      CHARACTER*(*) INPUT
      PARAMETER (INPUT='../../../tools/probes/data/file_name_lines.txt')
C
      WRITE(*,'(A)') '# AFILE and BFILE file names from AVL 3.52 '//
     &  'ainput.f on tools/probes/data/file_name_lines.txt'
      OPEN(10, FILE=INPUT, STATUS='OLD', ACTION='READ')
      DO 30 IPASS = 1, 2
        REWIND(10)
        ILINE = 0
 20     IF(IPASS.EQ.1) THEN
          CALL AFNAME(10,LINE,NLINE,ILINE,CNAME,NCN,OK)
        ELSE
          CALL BFNAME(10,LINE,NLINE,ILINE,CNAME,NCN,OK)
        ENDIF
        IF(LINE .EQ. 'EOF ') THEN
          WRITE(*,'(A,A,1X,A,1X,I0)') '@', 'AB'(IPASS:IPASS), 'EOF',
     &      ILINE
          GO TO 30
        ENDIF
        IF(OK) THEN
          WRITE(*,'(A,A,1X,I0,1X,A)') '@', 'AB'(IPASS:IPASS), ILINE,
     &      '['//CNAME(1:NCN)//']'
        ELSE
          WRITE(*,'(A,A,1X,I0,1X,A)') '@', 'AB'(IPASS:IPASS), ILINE,
     &      'BAD'
        ENDIF
        GO TO 20
 30   CONTINUE
      END

      SUBROUTINE AFNAME(LUN,LINE,NLINE,ILINE,CNAME,NCN,OK)
      CHARACTER*256 LINE, CNAME
      LOGICAL OK
C---- BEGIN copied from ainput.f
        CALL RDLINE(LUN,LINE,NLINE,ILINE)

C------ parse file name
C       double quotes checked to delimit file name to allow blanks in name
        IDQ1 = INDEX(LINE(1:NLINE),'"')
        IF(IDQ1.NE.0) THEN
         IDQ2 = INDEX(LINE(IDQ1+1:NLINE),'"')
         IF(IDQ2.GT.1) THEN
          CNAME = LINE(IDQ1+1:IDQ2+IDQ1-1)
         ELSE
          WRITE(*,9000) '** Bad quotes in file name ',ILINE,
     &                  LINE(1:NLINE)
          GO TO 10
         ENDIF

        ELSE
         CNAME = LINE(1:NLINE)

        ENDIF
C
        CALL STRIP(CNAME,NCN)
C---- END copied from ainput.f
      OK = .TRUE.
      RETURN
 10   OK = .FALSE.
      RETURN
 9000 FORMAT(/ 1X,A,I5,' ...' / 1X,A)
      END

      SUBROUTINE BFNAME(LUN,LINE,NLINE,ILINE,CNAME,NCN,OK)
      CHARACTER*256 LINE, CNAME
      LOGICAL OK
C---- BEGIN copied from ainput.f
        CALL RDLINE(LUN,LINE,NLINE,ILINE)

C---- parse file name and optional parameters
C     double quotes checked to delimit file name to allow blanks in name
        IDQ1 = INDEX(LINE(1:NLINE),'"')
        IF(IDQ1.NE.0) THEN
         IDQ2 = INDEX(LINE(IDQ1+1:NLINE),'"')
         IF(IDQ2.GT.1) THEN
           CNAME = LINE(IDQ1+1:IDQ2+IDQ1-1)
           IB = IDQ2 + IDQ1 + 1
         ELSE
           WRITE(*,9000) '** Bad quotes in file name ',ILINE,
     &                   LINE(1:NLINE)
           GO TO 10
         ENDIF
        ELSE
         CNAME = LINE(1:NLINE)

        ENDIF


        CALL STRIP(CNAME,NCN)
C---- END copied from ainput.f
      OK = .TRUE.
      RETURN
 10   OK = .FALSE.
      RETURN
 9000 FORMAT(/ 1X,A,I5,' ...' / 1X,A)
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
