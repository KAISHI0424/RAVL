! needs: ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f
!
! Probe for AVL's ENCALC with nonzero design deflections (T265), after
! AVL's own INPUT, one process per file, on the 16 files of probe
! encalc_input that have design variables. SAXFR is 0.25; design n is
! deflected by DELDES(n) = n + 2 (3, 4, 5, ... units; each unit turns a
! section by its DESIGN line's weight in degrees). Strips and vortices
! are printed as in encalc_input.
!
! Output per file:
!   TRY <label>/<name>
!   FILE <label>/<name> <ERROR 0/1> <NSURF> <NSTRIP> <NVOR>
!   SURF <n> <IMAGS> <JFRST> <NJ> <IFRST> <NK> <name>
!   A <j> <IJFRST> <NVSTRP>
!   N <i> <ENC(1:3)> <ENV(1:3)>
!   NG <i> <n> <ENC_G(1:3,i,n)> <ENV_G(1:3,i,n)>   (only when not all zero)
! Other lines are INPUT's own messages.
      PROGRAM PDELDES
      INCLUDE 'AVL.INC'
      INTEGER NF
      PARAMETER (NF=16)
      CHARACTER*40 ENT(2,NF)
      CHARACTER*256 FNAME, LABEL, SELF, CWD, CMD
      LOGICAL ERROR
      INTEGER IERR, K, J, N, I, IV
      DATA ENT /
     &  'runs', 'd81.avl',
     &  'runs', 'd81t.avl',
     &  'runs', 'supra-big.avl',
     &  'runs', 'supra.avl',
     &  'runs', 'supra0.avl',
     &  'runs', 'suprabad.avl',
     &  'runs', 'suprad.avl',
     &  'runs', 'testdes.avl',
     &  'designs', 'd01_both_ends.avl',
     &  'designs', 'd02_one_end.avl',
     &  'designs', 'd03_repeats.avl',
     &  'designs', 'd04_prefix.avl',
     &  'designs', 'd05_ydup.avl',
     &  'designs', 'd06_weights.avl',
     &  'designs', 'd07_scaled.avl',
     &  'designs', 'd08_two_surfaces.avl' /
C
      IF(COMMAND_ARGUMENT_COUNT().EQ.0) THEN
C----- parent: run this program once per file
       CALL GET_COMMAND_ARGUMENT(0, SELF)
       IF(SELF(1:1).NE.'/') THEN
        CALL GETCWD(CWD)
        SELF = TRIM(CWD) // '/' // TRIM(SELF)
       ENDIF
       WRITE(*,'(A)') '# ENCALC of AVL 3.52 after its own '//
     &   'INPUT, DELDES(n) = n + 2 (probe encalc_deldes, T265)'
       DO K = 1, NF
        WRITE(*,'(A,1X,A,A,A)') 'TRY', TRIM(ENT(1,K)), '/',
     &    TRIM(ENT(2,K))
        FLUSH(6)
        IF(ENT(1,K).EQ.'runs') THEN
         CMD = 'cd .'
        ELSE
         CMD = 'cd ../../../tests/data/avl-quirks/' // TRIM(ENT(1,K))
        ENDIF
        CMD = TRIM(CMD) // ' && ' // TRIM(SELF) // ' '
     &        // TRIM(ENT(1,K)) // ' ' // TRIM(ENT(2,K))
        CALL EXECUTE_COMMAND_LINE(TRIM(CMD))
       ENDDO
       STOP
      ENDIF
C
      CALL GET_COMMAND_ARGUMENT(1, LABEL)
      CALL GET_COMMAND_ARGUMENT(2, FNAME)
      PI = 4.0*ATAN(1.0)
      DTR = PI/180.0
      CALL INPUT(4,FNAME,ERROR)
      IERR = 0
      IF(ERROR) IERR = 1
      WRITE(*,'(A,1X,A,A,A,1X,I1,1X,I0,1X,I0,1X,I0)')
     &  'FILE', TRIM(LABEL), '/', TRIM(FNAME), IERR, NSURF, NSTRIP,
     &  NVOR
      IF(.NOT.ERROR) THEN
       SAXFR = 0.25
       DO N = 1, NDESIGN
        DELDES(N) = REAL(N + 2)
       ENDDO
       CALL ENCALC
       DO N = 1, NSURF
        WRITE(*,'(A,6(1X,I0),1X,A)') 'SURF', N,
     &    IMAGS(N), JFRST(N), NJ(N), IFRST(N), NK(N), TRIM(STITLE(N))
       ENDDO
       DO J = 1, NSTRIP
        IF(NSTRIP.GT.40 .AND. J.GT.3 .AND. J.LE.NSTRIP-3
     &     .AND. MOD(J,13).NE.0) CYCLE
        WRITE(*,'(A,3(1X,I0))') 'A', J, IJFRST(J), NVSTRP(J)
        DO IV = 1, NVSTRP(J)
         IF(NVSTRP(J).GT.6 .AND. IV.GT.2 .AND. IV.LE.NVSTRP(J)-2
     &      .AND. MOD(IV,5).NE.0) CYCLE
         I = IJFRST(J) + IV - 1
         WRITE(*,'(A,1X,I0,6ES25.16E3)') 'N', I,
     &     ENC(1,I), ENC(2,I), ENC(3,I), ENV(1,I), ENV(2,I), ENV(3,I)
         DO N = 1, NDESIGN
          IF(ENC_G(1,I,N).NE.0.0 .OR. ENC_G(2,I,N).NE.0.0 .OR.
     &       ENC_G(3,I,N).NE.0.0 .OR. ENV_G(1,I,N).NE.0.0 .OR.
     &       ENV_G(2,I,N).NE.0.0 .OR. ENV_G(3,I,N).NE.0.0)
     &     WRITE(*,'(A,2(1X,I0),6ES25.16E3)') 'NG', I, N,
     &       ENC_G(1,I,N), ENC_G(2,I,N), ENC_G(3,I,N),
     &       ENV_G(1,I,N), ENV_G(2,I,N), ENV_G(3,I,N)
         ENDDO
        ENDDO
       ENDDO
      ENDIF
      FLUSH(6)
      END
