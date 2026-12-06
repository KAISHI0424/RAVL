! needs: ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f
!
! Probe for the body velocities AVL's SETUP builds (asetup.f, T240): after
! AVL's own INPUT (MAKESURF and MAKEBODY), SETUP's body block copied
! verbatim: SRDSET for the source and doublet strengths, then VSRD at the
! control points RC (WCSRD_U) and at the bound-vortex midpoints RV
! (WVSRD_U), for the six unit flows. Run like probe srdset_input: without
! arguments it runs itself once per file, in that file's folder. Three
! variants per file: (1) the file's own MACH0 and XYZREF0, as a new run case
! starts; (2) BETM = SQRT(0.75) (Mach 0.5) and XYZREF0 + (0.25, 0, -0.125);
! (3) as (2) with IYSYM = 1 (a y-symmetry plane at y = 0), which also turns
! on SRDSET's half area for a body on the plane.
! SRCORE is avl.f DEFINI's 1.0 unless the file has a CORE line.
!
! Output per file and variant:
!   FILE <label>/<name> <variant> <ERROR 0/1> <NVOR> <NBODY> <NLNODE> <NROWS>
!        <IYSYM> <BETM> <XYZREF(1:3)>
!   WC <i> <iu> <WCSRD_U(1:3,i,iu)>   (sampled vortices, iu = 1..6)
!   WV <i> <iu> <WVSRD_U(1:3,i,iu)>
!   SC <iu> <sum over i = 1..NVOR of WCSRD_U(1:3,i,iu), added in order>
!   SV <iu> <the same for WVSRD_U>
! The sampled vortices: all when NVOR <= 60, else i = 1, 1+K, 1+2K, ... and
! NVOR, with K = (NVOR+39)/40; NROWS counts them. Other lines are INPUT's
! own messages.
      PROGRAM PSETBD
      INCLUDE 'AVL.INC'
      INTEGER NF
      PARAMETER (NF=14)
      CHARACTER*40 ENT(2,NF)
      CHARACTER*256 FNAME, LABEL, SELF, CWD, CMD
      LOGICAL ERROR, ROW
      INTEGER I, K, IU, IV, IERR, NU, NROWS, KS, ISY0
      REAL S(3), T(3)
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
       WRITE(*,'(A)') '# Body velocities of AVL 3.52 SETUP after its '//
     &   'own INPUT, one process per file (probe setup_bodies, T240)'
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
      VRCOREC = 0.00
      VRCOREW = 2.0
      SRCORE  = 1.0
      CALL INPUT(4,FNAME,ERROR)
      IERR = 0
      IF(ERROR) IERR = 1
      KS = (NVOR+39)/40
      NROWS = 0
      DO I = 1, NVOR
       ROW = NVOR.LE.60 .OR. MOD(I-1,KS).EQ.0 .OR. I.EQ.NVOR
       IF(ROW) NROWS = NROWS + 1
      ENDDO
      ISY0 = IYSYM
      DO IV = 1, 3
       IYSYM = ISY0
       IF(IV.EQ.3) IYSYM = 1
       IF(IV.EQ.1) THEN
        BETM = SQRT(1.0 - MACH0**2)
        XYZREF(1) = XYZREF0(1)
        XYZREF(2) = XYZREF0(2)
        XYZREF(3) = XYZREF0(3)
       ELSE
        BETM = SQRT(0.75)
        XYZREF(1) = XYZREF0(1) + 0.25
        XYZREF(2) = XYZREF0(2)
        XYZREF(3) = XYZREF0(3) - 0.125
       ENDIF
       WRITE(*,'(A,1X,A,A,A,1X,I1,1X,I1,5(1X,I0),4ES25.16E3)')
     &  'FILE', TRIM(LABEL), '/', TRIM(FNAME), IV, IERR, NVOR, NBODY,
     &  NLNODE, NROWS, IYSYM, BETM, XYZREF(1), XYZREF(2), XYZREF(3)
       IF(.NOT.ERROR) THEN
C------ asetup.f SETUP, lines 95-122, verbatim
        CALL SRDSET(BETM,XYZREF,IYSYM,
     &              NBODY,LFRST,NLMAX,
     &              NL,RL,RADL,
     &              SRC_U,DBL_U)
        NU = 6
        CALL VSRD(BETM,IYSYM,YSYM,IZSYM,ZSYM,SRCORE,
     &            NBODY,LFRST,NLMAX,
     &            NL,RL,RADL,
     &            NU,SRC_U,DBL_U,
     &            NVOR,RC,
     &            WCSRD_U,NVMAX)
       NU = 6
       CALL VSRD(BETM,IYSYM,YSYM,IZSYM,ZSYM,SRCORE,
     &           NBODY,LFRST,NLMAX,
     &           NL,RL,RADL,
     &           NU,SRC_U,DBL_U,
     &           NVOR,RV ,
     &           WVSRD_U,NVMAX)
        DO I = 1, NVOR
         ROW = NVOR.LE.60 .OR. MOD(I-1,KS).EQ.0 .OR. I.EQ.NVOR
         IF(ROW) THEN
          DO IU = 1, 6
           WRITE(*,'(A,1X,I0,1X,I0,3ES25.16E3)') 'WC', I, IU,
     &       WCSRD_U(1,I,IU), WCSRD_U(2,I,IU), WCSRD_U(3,I,IU)
           WRITE(*,'(A,1X,I0,1X,I0,3ES25.16E3)') 'WV', I, IU,
     &       WVSRD_U(1,I,IU), WVSRD_U(2,I,IU), WVSRD_U(3,I,IU)
          ENDDO
         ENDIF
        ENDDO
        DO IU = 1, 6
         DO K = 1, 3
          S(K) = 0.0
          T(K) = 0.0
         ENDDO
         DO I = 1, NVOR
          DO K = 1, 3
           S(K) = S(K) + WCSRD_U(K,I,IU)
           T(K) = T(K) + WVSRD_U(K,I,IU)
          ENDDO
         ENDDO
         WRITE(*,'(A,1X,I0,3ES25.16E3)') 'SC', IU, S(1), S(2), S(3)
         WRITE(*,'(A,1X,I0,3ES25.16E3)') 'SV', IU, T(1), T(2), T(3)
        ENDDO
       ENDIF
      ENDDO
      FLUSH(6)
      END
