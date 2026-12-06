! needs: userio.f
!
! Probe for the inline coordinates of AVL's AIRFOIL keyword (T173): which
! lines after the keyword AVL takes as x, y points (GETFLT with N = 2 on each
! RDLINE line), where it stops, and the line it then reads as the next
! keyword. The loop between the BEGIN and END markers is copied verbatim from
! ainput.f lines 756-777 (it sits inline in INPUT, which needs most of AVL to
! link), as is RDLINE; a Rust test checks that they still match the pinned
! source.
!
! The input is tools/probes/data/airfoil_blocks.txt: many blocks, each
! starting with a line "@@@@ BLOCK", holding the lines that follow an
! AIRFOIL keyword. Each block is written to a scratch file in
! reference/build/probes/ and read in a child process (this program run
! with argument K), because AVL stops on more than IBX = 300 points and a
! READ can fail at run time. RINPUT starts at -999 in each block, so a null
! field on the first line shows as -999 (AVL would keep a value from an
! earlier keyword there).
!
! Output, per block K:
!   S K                      (before the child runs)
!   R K NB                   (the loop ended with NB points)
!   P K I X Y                (one row per point)
!   T K ILINE [LINE(1:NLINE)] (the line read next as a keyword)
!   E K ILINE                (or: the file ended)
!   D K                      (the child finished)
! No D row means the child stopped (STOP or a runtime error).
      PROGRAM PAIRF
      CHARACTER*(*) INPUT
      PARAMETER (INPUT='../../../tools/probes/data/airfoil_blocks.txt')
      CHARACTER*1000 BIG
      CHARACTER*512 SELF, CMD
      CHARACTER*32 ARG
C
      IF(COMMAND_ARGUMENT_COUNT().EQ.1) THEN
        CALL GET_COMMAND_ARGUMENT(1,ARG)
        READ(ARG,*) K
        CALL ONE(K)
        STOP
      ENDIF
C
      WRITE(*,'(A)') '# AIRFOIL coordinate loop from AVL 3.52 '//
     &  'ainput.f on tools/probes/data/airfoil_blocks.txt'
      WRITE(*,'(A)') '# S K; R K NB; P K I X Y; T K ILINE [LINE]; '//
     &  'E K ILINE; D K (no D: the child stopped)'
      CALL GET_COMMAND_ARGUMENT(0,SELF)
      OPEN(10,FILE=INPUT,STATUS='OLD',ACTION='READ')
      NBLK = 0
 5    READ(10,'(A)',END=6) BIG
      IF(BIG(1:10).EQ.'@@@@ BLOCK') NBLK = NBLK + 1
      GO TO 5
 6    CLOSE(10)
      DO K = 1, NBLK
        WRITE(*,'(A,1X,I0)') 'S', K
        FLUSH(6)
        WRITE(CMD,'(A,1X,I0,A)') TRIM(SELF), K, ' 2>/dev/null'
        CALL EXECUTE_COMMAND_LINE(TRIM(CMD), EXITSTAT=IST)
        CALL SCRNAM(K,CMD)
        OPEN(11,FILE=TRIM(CMD),IOSTAT=IOS)
        IF(IOS.EQ.0) CLOSE(11,STATUS='DELETE')
      ENDDO
      END

      SUBROUTINE SCRNAM(K,FNAME)
      CHARACTER*(*) FNAME
      WRITE(FNAME,'(A,I0,A)') '../../build/probes/airfoil_', K, '.dat'
      END

      SUBROUTINE ONE(K)
      PARAMETER (IBX=300)
      CHARACTER*(*) INPUT
      PARAMETER (INPUT='../../../tools/probes/data/airfoil_blocks.txt')
      CHARACTER*1000 BIG
      CHARACTER*512 FNAME
      CHARACTER*256 LINE
      REAL XB(IBX), YB(IBX), RINPUT(2)
      LOGICAL ERROR
C
C---- copy block K to its scratch file
      CALL SCRNAM(K,FNAME)
      OPEN(10,FILE=INPUT,STATUS='OLD',ACTION='READ')
      OPEN(11,FILE=TRIM(FNAME),STATUS='REPLACE',ACTION='WRITE')
      N = 0
 5    READ(10,'(A)',END=6) BIG
      IF(BIG(1:10).EQ.'@@@@ BLOCK') THEN
        N = N + 1
        IF(N.GT.K) GO TO 6
        GO TO 5
      ENDIF
      IF(N.EQ.K) WRITE(11,'(A)') TRIM(BIG)
      GO TO 5
 6    CLOSE(10)
      CLOSE(11)
C
      LUN = 12
      OPEN(LUN,FILE=TRIM(FNAME),STATUS='OLD',ACTION='READ')
      ILINE = 0
      RINPUT(1) = -999.0
      RINPUT(2) = -999.0
C
C---- BEGIN copied from ainput.f
C------ read airfoil coordinates
        DO I = 1, 123456
          IB = MIN(I,IBX)
C
          CALL RDLINE(LUN,LINE,NLINE,ILINE)
          NINPUT = 2
          CALL GETFLT(LINE,RINPUT,NINPUT,ERROR)
          IF(ERROR .OR. NINPUT.LT.2) THEN
           NB = IB-1
           GO TO 40
          ELSE
           XB(IB) = RINPUT(1)
           YB(IB) = RINPUT(2)
          ENDIF
        ENDDO
C
 40     CONTINUE
        IF(I.GT.IBX) THEN
         WRITE(*,*)
     &    '*** AINPUT: Airfoil array overflow.  Increase IBX to', I
         STOP
        ENDIF
C---- END copied from ainput.f
C
      WRITE(*,'(A,1X,I0,1X,I0)') 'R', K, NB
      DO I = 1, NB
        WRITE(*,'(A,1X,I0,1X,I0,2(1X,ES25.17E3))') 'P', K, I,
     &    XB(I), YB(I)
      ENDDO
      IF(LINE .EQ. 'EOF ') THEN
        WRITE(*,'(A,1X,I0,1X,I0)') 'E', K, ILINE
      ELSE
        WRITE(*,'(A,1X,I0,1X,I0,1X,A)') 'T', K, ILINE,
     &    '['//LINE(1:NLINE)//']'
      ENDIF
      WRITE(*,'(A,1X,I0)') 'D', K
      CLOSE(LUN,STATUS='DELETE')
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
