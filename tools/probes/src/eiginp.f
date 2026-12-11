!
! Probe for AVL's EIGINP (amode.f), the reader of MODE's eigenvalue data
! file (the D command's overlay data), on the sample eig.txt files and
! scenario files (T850): which eigenvalues it stores per run case
! (NEIGENDAT, EVALDAT) and whether it reports an error.
!
! amode.f needs all of AVL to link, so EIGINP between the BEGIN and END
! markers is copied verbatim from amode.f; a Rust test checks it still
! matches the pinned source. Each file is read in its own process, since
! a file of fewer than 3 lines stops AVL with a runtime error.
!
! Input: tools/probes/data/eig_files.txt, sections
!   === <name>          (a name '@<path>' is read from that path)
! followed by the scenario file's lines, which the parent process writes to
! the scratch file /tmp/ravl-eiginp-probe.eig.
!
! Output per file:
!   TRY <name>
!   (EIGINP's own messages)
!   FILE <ERROR 0/1>
!   EIG <IR> <K> <real> <imaginary>   for IR = 1..NRMAX, K = 1..NEIGENDAT(IR)
!   EXIT <exit status of the child>
! Values are ES25.16E3.
      PROGRAM PEIGINP
      INCLUDE 'AVL.INC'
      CHARACTER*256 SELF, CWD, FNAME, ARG, TMP
      CHARACTER*256 LINE
      CHARACTER*(*) INPUT
      PARAMETER (INPUT='../../../tools/probes/data/eig_files.txt')
      LOGICAL ERROR, OPEN
      INTEGER K, IR, IERR
C
      IF(COMMAND_ARGUMENT_COUNT().EQ.0) THEN
C----- parent: one child process per section
       CALL GET_COMMAND_ARGUMENT(0, SELF)
       IF(SELF(1:1).NE.'/') THEN
        CALL GETCWD(CWD)
        SELF = TRIM(CWD) // '/' // TRIM(SELF)
       ENDIF
       TMP = '/tmp/ravl-eiginp-probe.eig'
       WRITE(*,'(A)') '# AVL 3.52 EIGINP on '//
     &   'tools/probes/data/eig_files.txt, one process per file'
       OPEN(10, FILE=INPUT, STATUS='OLD', ACTION='READ')
       OPEN = .FALSE.
 10    READ(10,'(A)',END=20) LINE
       IF(LINE(1:4).EQ.'=== ') THEN
        IF(OPEN) THEN
         CLOSE(11)
         CALL RUNONE(SELF, TMP, ARG)
        ENDIF
        OPEN = .FALSE.
        ARG = LINE(5:)
        IF(ARG(1:1).EQ.'@') THEN
         CALL RUNONE(SELF, ARG(2:), ARG)
        ELSE
         OPEN(11, FILE=TMP, STATUS='REPLACE', ACTION='WRITE')
         OPEN = .TRUE.
        ENDIF
       ELSE
        WRITE(11,'(A)') TRIM(LINE)
       ENDIF
       GO TO 10
 20    IF(OPEN) THEN
        CLOSE(11)
        CALL RUNONE(SELF, TMP, ARG)
       ENDIF
       OPEN(11, FILE=TMP, STATUS='OLD', IOSTAT=IERR)
       IF(IERR.EQ.0) CLOSE(11, STATUS='DELETE')
       STOP
      ENDIF
C---- child: the argument is the file to read
      CALL GET_COMMAND_ARGUMENT(1, FNAME)
      CALL EIGINP(TRIM(FNAME), ERROR)
      FLUSH(6)
      IERR = 0
      IF(ERROR) IERR = 1
      WRITE(*,'(A,1X,I1)') 'FILE', IERR
      DO IR = 1, NRMAX
       DO K = 1, NEIGENDAT(IR)
        WRITE(*,'(A,2(1X,I0),2(1X,ES25.16E3))') 'EIG', IR, K,
     &    REAL(EVALDAT(K,IR)), AIMAG(EVALDAT(K,IR))
       ENDDO
      ENDDO
      END

      SUBROUTINE RUNONE(SELF, FILE, ARG)
C     Print TRY, run the child on FILE and print its exit status.
      CHARACTER*(*) SELF, FILE, ARG
      CHARACTER*1024 CMD
      INTEGER ISTAT
      WRITE(*,'(A,1X,A)') 'TRY', TRIM(ARG)
      FLUSH(6)
      CMD = TRIM(SELF) // ' ' // TRIM(FILE) // ' 2>/dev/null'
      CALL EXECUTE_COMMAND_LINE(TRIM(CMD), EXITSTAT=ISTAT)
      WRITE(*,'(A,1X,I0)') 'EXIT', ISTAT
      FLUSH(6)
      END

C---- BEGIN copied from amode.f
      SUBROUTINE EIGINP(FILNAM, ERROR)
      INCLUDE 'AVL.INC'
C
      CHARACTER*(*) FILNAM
      LOGICAL ERROR
C
      CHARACTER*1 DUMMY
C
C---- assume that read will fail
      ERROR = .TRUE.
C
 1000 FORMAT(A)
C
      DO IR = 1, NRMAX
        NEIGENDAT(IR) = 0
      ENDDO
C
      LU = 2
      OPEN(LU,FILE=FILNAM,STATUS='OLD',ERR=85)
      REWIND(LU)
C
C---- read header
      READ(LU,1000,ERR=90) DUMMY
      READ(LU,1000,ERR=90) DUMMY
      READ(LU,1000,ERR=90) DUMMY
C
C---- find index of forcing parameter of this file
      DO ILINE = 1, 123456
 15     READ(LU,*,END=20,ERR=90) IR, SIGMA, OMEGA
        IF(IR.LT.1 .OR. IR.GT.NRMAX) GO TO 15
C
        KEIG = NEIGENDAT(IR) + 1
        IF(KEIG .LE. JEMAX) THEN
         EVALDAT(KEIG,IR) = CMPLX(SIGMA,OMEGA)
         NEIGENDAT(IR) = KEIG
        ENDIF
      ENDDO
C
 20   CONTINUE
      CLOSE(LU)
      ERROR = .FALSE.
      RETURN
C
 85   CONTINUE
      WRITE(*,*) 'File OPEN error'
      RETURN
C
 90   CONTINUE
      WRITE(*,*) 'File READ error'
      CLOSE(LU)
      RETURN
      END ! EIGINP
C---- END copied from amode.f
