! needs: userio.f
!
! Probe for AVL's RUNGET (avl.f) on whole .run files (T181, T182): which
! variable, constraint and parameter each line sets, the values read, the
! run-case titles, NRUN and RUNGET's messages ("Ignoring unrecognized ...",
! "Run case array limit NRMAX exceeded", read errors).
!
! RUNGET, PARSET and PARNSET sit in avl.f, which needs all of AVL to link,
! so the three subroutines between the BEGIN and END markers are copied
! verbatim from avl.f; a Rust test checks they still match the pinned
! source. As AVL does at start-up, each file is read by PARSET then RUNGET
! on fresh (zero) arrays, in its own process.
!
! Input: tools/probes/data/runget_files.txt, sections
!   === <name> | <control names>     (a name '@x.run' is a sample file)
! followed by the scenario file's lines, which the parent process writes to
! the scratch file /tmp/ravl-runget-probe.run (a fixed name, since RUNGET
! prints it in its read-error message).
!
! Output per file:
!   TRY <name>
!   (RUNGET's own messages)
!   FILE <name> <ERROR 0/1> <NRUN>
!   CASE <IR> <RTITLE as hex, up to its last non-blank, non-NUL byte>
!   ICON <IR> <IV> <IC>               for IV = 1..NVTOT
!   CONVAL <IR> <IC> <value>          for IC = 1..NCTOT
!   PARVAL <IR> <IP> <value>          for IP = 1..NPTOT
! for every case IR = 1..NRMAX that RUNGET touched (a non-NUL title byte,
! a non-zero ICON, CONVAL or PARVAL). Values are ES25.16E3 (-NaN for a
! negative NaN).
      PROGRAM PRUNGET
      INCLUDE 'AVL.INC'
      CHARACTER*256 SELF, CWD, CMD, FNAME, ARG, TMP
      CHARACTER*256 LINE
      CHARACTER*(*) INPUT
      PARAMETER (INPUT='../../../tools/probes/data/runget_files.txt')
      LOGICAL ERROR, OPEN, TOUCH
      INTEGER K, N, IR, IV, IC, IP, IERR, KBAR
C
      IF(COMMAND_ARGUMENT_COUNT().EQ.0) THEN
C----- parent: one child process per section
       CALL GET_COMMAND_ARGUMENT(0, SELF)
       IF(SELF(1:1).NE.'/') THEN
        CALL GETCWD(CWD)
        SELF = TRIM(CWD) // '/' // TRIM(SELF)
       ENDIF
       TMP = '/tmp/ravl-runget-probe.run'
       WRITE(*,'(A)') '# AVL 3.52 RUNGET (with PARSET) on '//
     &   'tools/probes/data/runget_files.txt, one process per file'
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
         CALL RUNONE(SELF, ' ', ARG)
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
C
C---- child: arguments are the file to read and the control names
      CALL GET_COMMAND_ARGUMENT(1, FNAME)
      NCONTROL = COMMAND_ARGUMENT_COUNT() - 1
      DO N = 1, NCONTROL
       CALL GET_COMMAND_ARGUMENT(N+1, DNAME(N))
      ENDDO
      NDESIGN = 0
      NRUN = 0
      CALL PARSET
      CALL RUNGET(4, FNAME, ERROR)
      FLUSH(6)
      IERR = 0
      IF(ERROR) IERR = 1
      WRITE(*,'(A,1X,I1,1X,I0)') 'FILE', IERR, NRUN
      DO IR = 1, NRMAX
       TOUCH = .FALSE.
       DO K = 1, 40
        IF(RTITLE(IR)(K:K).NE.CHAR(0)) TOUCH = .TRUE.
       ENDDO
       DO IV = 1, NVTOT
        IF(ICON(IV,IR).NE.0) TOUCH = .TRUE.
       ENDDO
       DO IC = 1, NCTOT
        IF(CONVAL(IC,IR).NE.0.0) TOUCH = .TRUE.
       ENDDO
       DO IP = 1, NPTOT
        IF(PARVAL(IP,IR).NE.0.0) TOUCH = .TRUE.
       ENDDO
       IF(TOUCH) THEN
        CALL PHEX(IR, RTITLE(IR))
        DO IV = 1, NVTOT
         WRITE(*,'(A,3(1X,I0))') 'ICON', IR, IV, ICON(IV,IR)
        ENDDO
        DO IC = 1, NCTOT
         CALL PVAL('CONVAL', IR, IC, CONVAL(IC,IR))
        ENDDO
        DO IP = 1, NPTOT
         CALL PVAL('PARVAL', IR, IP, PARVAL(IP,IR))
        ENDDO
       ENDIF
      ENDDO
      END

      SUBROUTINE PVAL(TAG, IR, I, X)
C     One CONVAL or PARVAL row. ES25.16E3 prints a NaN without its sign,
C     so a negative NaN (gfortran reads -NaN as one, T766) is written
C     -NaN in the same field.
      CHARACTER*(*) TAG
      IF(X.NE.X .AND. SIGN(1.0,X).LT.0.0) THEN
       WRITE(*,'(A,2(1X,I0),1X,A25)') TAG, IR, I, '-NaN'
      ELSE
       WRITE(*,'(A,2(1X,I0),1X,ES25.16E3)') TAG, IR, I, X
      ENDIF
      END

      SUBROUTINE RUNONE(SELF, TMP, ARG)
C     Print TRY and run the child on the section's file and control names.
      CHARACTER*(*) SELF, TMP, ARG
      CHARACTER*1024 CMD
      INTEGER KBAR
      KBAR = INDEX(ARG,'|')
      WRITE(*,'(A,1X,A)') 'TRY', TRIM(ARG(1:KBAR-1))
      FLUSH(6)
      IF(ARG(1:1).EQ.'@') THEN
       CMD = TRIM(SELF) // ' ' // TRIM(ARG(2:KBAR-1)) // ' '
     &       // TRIM(ARG(KBAR+1:))
      ELSE
       CMD = TRIM(SELF) // ' ' // TRIM(TMP) // ' '
     &       // TRIM(ARG(KBAR+1:))
      ENDIF
      CALL EXECUTE_COMMAND_LINE(TRIM(CMD))
      END

      SUBROUTINE PHEX(IR, S)
C     Print CASE IR and the bytes of S up to its last byte that is neither
C     a blank nor a NUL, in hex.
      CHARACTER*(*) S
      INTEGER IR, I, L
      CHARACTER*512 H
      L = 0
      DO I = 1, LEN(S)
       IF(S(I:I).NE.' ' .AND. S(I:I).NE.CHAR(0)) L = I
      ENDDO
      H = ' '
      DO I = 1, L
       WRITE(H(2*I-1:2*I),'(Z2.2)') ICHAR(S(I:I))
      ENDDO
      WRITE(*,'(A,1X,I0,1X,A)') 'CASE', IR, H(1:2*L)
      END

C---- BEGIN copied from avl.f
      SUBROUTINE PARSET
      INCLUDE 'AVL.INC'
C
C---- variable names
      VARNAM(IVALFA) = 'alpha '
      VARNAM(IVBETA) = 'beta  '
      VARNAM(IVROTX) = 'pb/2V '
      VARNAM(IVROTY) = 'qc/2V '
      VARNAM(IVROTZ) = 'rb/2V '
C
C---- variable selection keys
      VARKEY(IVALFA) = 'A lpha'
      VARKEY(IVBETA) = 'B eta'
      VARKEY(IVROTX) = 'R oll  rate'
      VARKEY(IVROTY) = 'P itch rate'
      VARKEY(IVROTZ) = 'Y aw   rate'
C
C---- constraint names
CCC                     123456789012
      CONNAM(ICALFA) = 'alpha '
      CONNAM(ICBETA) = 'beta  '
      CONNAM(ICROTX) = 'pb/2V '
      CONNAM(ICROTY) = 'qc/2V '
      CONNAM(ICROTZ) = 'rb/2V '
      CONNAM(ICCL  ) = 'CL    '
      CONNAM(ICCY  ) = 'CY    '
      CONNAM(ICMOMX) = 'Cl roll mom'
      CONNAM(ICMOMY) = 'Cm pitchmom'
      CONNAM(ICMOMZ) = 'Cn yaw  mom'
C
C---- constraint selection keys
      CONKEY(ICALFA) = 'A '
      CONKEY(ICBETA) = 'B '
      CONKEY(ICROTX) = 'R '
      CONKEY(ICROTY) = 'P '
      CONKEY(ICROTZ) = 'Y '
      CONKEY(ICCL  ) = 'C '
      CONKEY(ICCY  ) = 'S '
      CONKEY(ICMOMX) = 'RM'
      CONKEY(ICMOMY) = 'PM'
      CONKEY(ICMOMZ) = 'YM'
C
C------------------------------------------------------------------------
      IZERO = ICHAR('0')
C
C---- add control variables, direct constraints
      DO N = 1, NCONTROL
        ITEN = N/10
        IONE = N - 10*ITEN
C
C------ assign slots in variable ond constraint lists
        IV = IVTOT + N
        IC = ICTOT + N
        VARNAM(IV) = DNAME(N)
        CONNAM(IC) = DNAME(N)
        IF(ITEN.EQ.0) THEN
         VARKEY(IV) = 'D' // CHAR(IZERO+IONE) // ' '
     &             // ' ' // DNAME(N)(1:8)
         CONKEY(IC) = 'D' // CHAR(IZERO+IONE)
        ELSE
         VARKEY(IV) = 'D' // CHAR(IZERO+ITEN) // CHAR(IZERO+IONE)
     &             // ' ' // DNAME(N)(1:8)
         CONKEY(IC) = 'D' // CHAR(IZERO+ITEN) // CHAR(IZERO+IONE)
        ENDIF
C
        LCONDEF(N) = .TRUE.
      ENDDO
C
C---- default design-variable flags, names
      DO N = 1, NDESIGN
        LDESDEF(N) = .TRUE.
      ENDDO
C
C---- total number of variables, constraints
      NVTOT = IVTOT + NCONTROL
      NCTOT = ICTOT + NCONTROL
C
C---- run-case parameter names
      PARNAM(IPALFA) = 'alpha    '
      PARNAM(IPBETA) = 'beta     '
      PARNAM(IPROTX) = 'pb/2V    '
      PARNAM(IPROTY) = 'qc/2V    '
      PARNAM(IPROTZ) = 'rb/2V    '
      PARNAM(IPCL )  = 'CL       '
      PARNAM(IPCD0)  = 'CDo      '
      PARNAM(IPPHI)  = 'bank     '
      PARNAM(IPTHE)  = 'elevation'
      PARNAM(IPPSI)  = 'heading  '
      PARNAM(IPMACH) = 'Mach     '
      PARNAM(IPVEE)  = 'velocity '
      PARNAM(IPRHO)  = 'density  '
      PARNAM(IPGEE)  = 'grav.acc.'
      PARNAM(IPRAD)  = 'turn_rad.'
      PARNAM(IPFAC)  = 'load_fac.'
      PARNAM(IPXCG)  = 'X_cg     '
      PARNAM(IPYCG)  = 'Y_cg     '
      PARNAM(IPZCG)  = 'Z_cg     '
      PARNAM(IPMASS) = 'mass     '
      PARNAM(IPIXX)  = 'Ixx      '
      PARNAM(IPIYY)  = 'Iyy      '
      PARNAM(IPIZZ)  = 'Izz      '
      PARNAM(IPIXY)  = 'Ixy      '
      PARNAM(IPIYZ)  = 'Iyz      '
      PARNAM(IPIZX)  = 'Izx      '
      PARNAM(IPCLA)  = 'visc CL_a'
      PARNAM(IPCLU)  = 'visc CL_u'
      PARNAM(IPCMA)  = 'visc CM_a'
      PARNAM(IPCMU)  = 'visc CM_u'
C
C---- total number of parameters
      NPTOT = IPTOT
C
C---- set default parameter unit names
      CALL PARNSET
C
      RETURN
      END ! PARSET
C---- END copied from avl.f

C---- BEGIN copied from avl.f
      SUBROUTINE PARNSET
      INCLUDE 'AVL.INC'
C
C---- set parameter unit name
      DO IP = 1, IPTOT
        PARUNCH(IP) = ' '
      ENDDO
C
      PARUNCH(IPALFA) = 'deg'
      PARUNCH(IPBETA) = 'deg'
      PARUNCH(IPPHI)  = 'deg'
      PARUNCH(IPTHE)  = 'deg'
      PARUNCH(IPPSI)  = 'deg'
      PARUNCH(IPVEE)  = UNCHV
      PARUNCH(IPRHO)  = UNCHD
      PARUNCH(IPGEE)  = UNCHA
      PARUNCH(IPRAD)  = UNCHL

C---- bug  21 Feb 13   MD
c      PARUNCH(IPXCG)  = UNCHL
c      PARUNCH(IPYCG)  = UNCHL
c      PARUNCH(IPZCG)  = UNCHL
      PARUNCH(IPXCG)  = 'Lunit'
      PARUNCH(IPYCG)  = 'Lunit'
      PARUNCH(IPZCG)  = 'Lunit'

      PARUNCH(IPMASS) = UNCHM
      PARUNCH(IPIXX)  = UNCHI
      PARUNCH(IPIYY)  = UNCHI
      PARUNCH(IPIZZ)  = UNCHI
      PARUNCH(IPIXY)  = UNCHI
      PARUNCH(IPIYZ)  = UNCHI
      PARUNCH(IPIZX)  = UNCHI
C
      RETURN
      END ! PARNSET
C---- END copied from avl.f

C---- BEGIN copied from avl.f
      SUBROUTINE RUNGET(LU,FNAME,ERROR)
C-------------------------------------------------
C     Reads run case file into run case arrays
C-------------------------------------------------
      INCLUDE 'AVL.INC'
      CHARACTER*(*) FNAME
      LOGICAL ERROR
C
      CHARACTER*80 LINE, REST
      CHARACTER*12 VARN, CONN
      CHARACTER*8  PARN
C
      OPEN(LU,FILE=FNAME,STATUS='OLD',ERR=90)
      ILINE = 0
C
      IR = 0
C
C==============================================================
C---- start line-reading loop
 10   CONTINUE
C
      READ(LU,1000,END=50) LINE
 1000 FORMAT(A)
      ILINE = ILINE + 1
C
      KCOL = INDEX(LINE,':' )
      KARR = INDEX(LINE,'->')
      KEQU = INDEX(LINE,'=' )
      IF(KCOL.NE.0) THEN
C----- start of new run case
       READ(LINE(KCOL-3:KCOL-1),*,ERR=80) IR
C
       IF(IR.LT.1 .OR. IR.GT.NRMAX) THEN
        WRITE(*,*) 'RUNGET:  Run case array limit NRMAX exceeded:', IR
        IR = 0
        GO TO 10
       ENDIF
C
       NRUN = MAX(NRUN,IR)
C
       RTITLE(IR) = LINE(KCOL+1:80)
       CALL STRIP(RTITLE(IR),NRT)
C
      ELSEIF(IR.EQ.0) THEN
C----- keep ignoring lines if valid run case index is not set
       GO TO 10
C
      ELSEIF(KARR.NE.0 .AND. KEQU.NE.0) THEN
C----- variable/constraint declaration line
       VARN = LINE(1:KARR-1)
       CONN = LINE(KARR+2:KEQU-1)
       CALL STRIP(VARN,NVARN)
       CALL STRIP(CONN,NCONN)
C
       DO IV = 1, NVTOT
         IF(INDEX(VARNAM(IV),VARN(1:NVARN)).NE.0) GO TO 20
       ENDDO
       WRITE(*,*) 'Ignoring unrecognized variable: ', VARN(1:NVARN)
       GO TO 10
C
 20    CONTINUE
       DO IC = 1, NCTOT
         IF(INDEX(CONNAM(IC),CONN(1:NCONN)).NE.0) GO TO 25
       ENDDO
       WRITE(*,*) 'Ignoring unrecognized constraint: ', CONN(1:NCONN)
       GO TO 10
C
 25    CONTINUE
       READ(LINE(KEQU+1:80),*,ERR=80) CONV
C
       ICON(IV,IR) = IC
       CONVAL(IC,IR) = CONV
C
      ELSEIF(KARR.EQ.0 .AND. KEQU.NE.0) THEN
C----- run case parameter data line
       PARN = LINE(1:KEQU-1)
       CALL STRIP(PARN,NPARN)
       DO IP = 1, NPTOT
         IF(INDEX(PARNAM(IP),PARN(1:NPARN)).NE.0) GO TO 30
       ENDDO
       WRITE(*,*) 'Ignoring unrecognized parameter: ', PARN(1:NPARN)
       GO TO 10
C
 30    CONTINUE
       REST = LINE(KEQU+1:80)
       READ(REST,*,ERR=80) PARV
       PARVAL(IP,IR) = PARV


       if(.false.) then
       CALL STRIP(REST,NREST)
       KBLK = INDEX(REST,' ')
       IF(KBLK .NE. 0) THEN
        REST = REST(KBLK+1:80)
        CALL STRIP(REST,NREST)
        IF(NREST.GT.0) THEN
         PARUNCH(IP) = REST
        ENDIF
       ENDIF
       endif

      ENDIF
C
C---- keep reading lines
      GO TO 10
C
C==============================================================
C
 50   CONTINUE
      CLOSE(LU)
      ERROR = .FALSE.
      RETURN
C
 80   CONTINUE
      CALL STRIP(FNAME,NFN)
      CALL STRIP(LINE ,NLI)
      WRITE(*,8000) FNAME(1:NFN), ILINE, LINE(1:NLI)
 8000 FORMAT(/' Run case file  ',A,'  read error on line', I4,':',A)
      CLOSE(LU)
      ERROR = .TRUE.
      NRUN = 0
      RETURN
C
 90   CONTINUE
      CALL STRIP(FNAME,NFN)
      WRITE(*,9000) FNAME(1:NFN)
 9000 FORMAT(/' Run case file  ',A,'  open error')
      ERROR = .TRUE.
      RETURN
      END ! RUNGET
C---- END copied from avl.f

