! needs: ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f
!
! Probe for AVL's SRDSET (aic.f) on the bodies AVL's own INPUT builds (T210),
! run like probe input_bodies: without arguments it runs itself once per
! file, in that file's folder. For each file, INPUT, then SRDSET twice: with
! BETM = 1 and the file's IYSYM, and with BETM = SQRT(0.75) and IYSYM = 1.
! The strengths of every node slot up to NLNODE are printed (the last node of
! each body, and the stray node after an image, stay 0).
!
! Output per file and variant:
!   FILE <label>/<name> <variant> <ERROR 0/1> <NBODY> <NLNODE> <IYSYM> <BETM> <XYZREF(1:3)>
!   SRD <l> <iu> <SRC_U(l,iu)> <DBL_U(1:3,l,iu)>
! Other lines are INPUT's own messages.
      PROGRAM PSRDIN
      INCLUDE 'AVL.INC'
      INTEGER NF
      PARAMETER (NF=14)
      CHARACTER*40 ENT(2,NF)
      CHARACTER*256 FNAME, LABEL, SELF, CWD, CMD
      LOGICAL ERROR
      INTEGER IB, L, IERR, K, IU, IV, ISY0
      DATA ENT /
     &  'runs', 'bd.avl',
     &  'runs', 'bdc.avl',
     &  'runs', 'bd2.avl',
     &  'runs', 'sub.avl',
     &  'runs', 'supra.avl',
     &  'runs', 'suprad.avl',
     &  'runs', 'supra-big.avl',
     &  'bfile', 'b01_good.avl',
     &  'bfile', 'b14_good_then_good.avl',
     &  'bfile', 'b16_yduplicate_then_bad.avl',
     &  'bfile', 'b24_no_bfile_after_good_body.avl',
     &  'bfile', 'b26_yduplicate_good.avl',
     &  'bfile', 'b28_on_plane_then_surface.avl',
     &  'brange', 'r11_two_bfiles.avl' /
C
      IF(COMMAND_ARGUMENT_COUNT().EQ.0) THEN
C----- parent: run this program once per file, in the file's folder
       CALL GET_COMMAND_ARGUMENT(0, SELF)
       IF(SELF(1:1).NE.'/') THEN
        CALL GETCWD(CWD)
        SELF = TRIM(CWD) // '/' // TRIM(SELF)
       ENDIF
       WRITE(*,'(A)') '# SRDSET of AVL 3.52 after its own INPUT, '//
     &   'one process per file (probe srdset_input, T210)'
       DO K = 1, NF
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
      DO L = 1, NLMAX
        RL(1,L) = 0.0
        RL(2,L) = 0.0
        RL(3,L) = 0.0
        RADL(L) = 0.0
      ENDDO
      DO L = 1, NLMAX
        DO IU = 1, NUMAX
          SRC_U(L,IU) = 0.0
          DBL_U(1,L,IU) = 0.0
          DBL_U(2,L,IU) = 0.0
          DBL_U(3,L,IU) = 0.0
        ENDDO
      ENDDO
      CALL INPUT(4,FNAME,ERROR)
      IERR = 0
      IF(ERROR) IERR = 1
      ISY0 = IYSYM
      XYZREF(1) = XYZREF0(1)
      XYZREF(2) = XYZREF0(2)
      XYZREF(3) = XYZREF0(3)
      DO IV = 1, 2
       IF(IV.EQ.1) THEN
        BETM = 1.0
        IYSYM = ISY0
       ELSE
        BETM = SQRT(0.75)
        IYSYM = 1
       ENDIF
       WRITE(*,'(A,1X,A,A,A,1X,I1,1X,I1,1X,I0,1X,I0,1X,I0,4ES25.16E3)')
     &  'FILE', TRIM(LABEL), '/', TRIM(FNAME), IV, IERR, NBODY, NLNODE,
     &  IYSYM, BETM, XYZREF(1), XYZREF(2), XYZREF(3)
       IF(.NOT.ERROR) THEN
        CALL SRDSET(BETM,XYZREF,IYSYM,
     &              NBODY,LFRST,NLMAX,
     &              NL,RL,RADL,
     &              SRC_U,DBL_U)
        DO L = 1, NLNODE
         DO IU = 1, 6
          WRITE(*,'(A,1X,I0,1X,I0,4ES25.16E3)') 'SRD', L, IU,
     &      SRC_U(L,IU), DBL_U(1,L,IU), DBL_U(2,L,IU), DBL_U(3,L,IU)
         ENDDO
        ENDDO
       ENDIF
      ENDDO
      FLUSH(6)
      END
