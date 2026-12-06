! needs: userio.f
!
! Probe for how AVL's MASGET (amass.f) reads a "Lunit = value unit" line of
! a .mass file: STRIP, the first blank, one list-directed READ of the text up
! to that blank, and the 32-character unit name (T157).
!
! The block between the BEGIN and END markers is copied verbatim from amass.f
! lines 165-175 (it sits inline in MASGET); a Rust test checks that it still
! matches the pinned source. The input lines are
! tools/probes/data/mass_unit_lines.txt. UNITL starts at 7777 so a READ that
! leaves it unchanged (a null value) shows as 7777. A READ that runs past the
! end of the text stops AVL with a runtime error, so every line is read in a
! child process (this program run with argument LINE).
!
! Output rows: LINE STATUS UNITL NUL [UNCHL(1:NUL)]
!   STATUS 0 = read, 1 = READ error (AVL's "Bad data line"),
!   2 = runtime error (no other columns).
      PROGRAM PMUNIT
      CHARACTER*(*) INPUT
      PARAMETER (INPUT='../../../tools/probes/data/mass_unit_lines.txt')
      CHARACTER*256 LINE, LINEU
      CHARACTER*32 UNCHL
      CHARACTER*512 SELF, CMD
      CHARACTER*32 ARG
      INTEGER ILINE, NLINES, IOS, ISTAT
C
      IF(COMMAND_ARGUMENT_COUNT() .EQ. 1) THEN
        CALL GET_COMMAND_ARGUMENT(1, ARG)
        READ(ARG,*) ILINE
        OPEN(10, FILE=INPUT, STATUS='OLD', ACTION='READ')
        DO I = 1, ILINE
          READ(10,'(A)') LINE
        ENDDO
        CLOSE(10)
        UNITL = 7777.0
        UNCHL = 'UNSET'
        NUL = 5
        KEQ = INDEX(LINE,'=')
C---- BEGIN copied from amass.f
        K = INDEX(LINE(1:KEQ-1),'Lunit')
        IF(K .NE. 0) THEN
         LINEU = LINE(KEQ+1:256)
         CALL STRIP(LINEU,NLN)
         KB = INDEX(LINEU,' ')
         READ(LINEU(1:KB),*,ERR=40) UNITL
         UNCHL = LINEU(KB+1:256)
         CALL STRIP(UNCHL,NUL)
         NUL = MAX(NUL,1)
         GO TO 10
        ENDIF
C---- END copied from amass.f
 10     WRITE(*,'(I0,1X,I0,ES25.16E3,1X,I0,1X,A)')
     &    ILINE, 0, UNITL, NUL, '['//UNCHL(1:NUL)//']'
        STOP
 40     WRITE(*,'(I0,1X,I0)') ILINE, 1
        STOP
      ENDIF
C
      WRITE(*,'(A)') '# MASGET Lunit line from AVL 3.52 amass.f on '//
     &  'tools/probes/data/mass_unit_lines.txt'
      WRITE(*,'(A)') '# LINE STATUS(0 ok, 1 READ error, 2 runtime '//
     &  'error) UNITL NUL [UNIT]; 7777 = unchanged'
      CALL GET_COMMAND_ARGUMENT(0, SELF)
      OPEN(10, FILE=INPUT, STATUS='OLD', ACTION='READ')
      NLINES = 0
 20   READ(10,'(A)',IOSTAT=IOS) LINE
      IF(IOS .EQ. 0) THEN
        NLINES = NLINES + 1
        GO TO 20
      ENDIF
      CLOSE(10)
      DO ILINE = 1, NLINES
        FLUSH(6)
        WRITE(CMD,'(A,1X,I0,A)') TRIM(SELF), ILINE, ' 2>/dev/null'
        CALL EXECUTE_COMMAND_LINE(TRIM(CMD), EXITSTAT=ISTAT)
        IF(ISTAT .NE. 0) WRITE(*,'(I0,1X,I0)') ILINE, 2
      ENDDO
      END
