! needs: ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f
!
! Probe for AVL's whole body chain (T216): INPUT, SRDSET and VSRD (aic.f),
! run like probe srdset_input: without arguments it runs itself once per
! file, in that file's folder. For each file, INPUT, then a set of field
! points around each body (every node on the axis, every second node off
! the axis, a point ahead of the nose and one behind the tail), then for 7
! variants SRDSET and VSRD with NU = 6 at those points:
!   1  the file's own IYSYM, IZSYM, ZSYM and SRCORE, BETM = 1
!   2  BETM = 1,           IYSYM = 0,  IZSYM = 0
!   3  BETM = 1,           IYSYM = 1,  IZSYM = 0
!   4  BETM = SQRT(1-0.64),IYSYM = 0,  IZSYM = 0     (Mach 0.8)
!   5  BETM = SQRT(1-0.64),IYSYM = 1,  IZSYM = 0
!   6  BETM = 1,           IYSYM = -1, IZSYM = 1, ZSYM = -1,   SRCORE = -0.5
!   7  BETM = SQRT(1-0.64),IYSYM = 1,  IZSYM = -1, ZSYM = 0.25, SRCORE = 2
! (variants 2-5 keep the file's SRCORE). YSYM is 0, as INPUT sets it.
!
! Output per file:
!   FILE <label>/<name> <ERROR 0/1> <NBODY> <NLNODE> <NC> <IYSYM> <IZSYM> <ZSYM> <SRCORE> <XYZREF(1:3)>
!   PT <i> <x y z of field point i>
!   VAR <variant> <BETM> <IYSYM> <IZSYM> <ZSYM> <SRCORE>
!   W <i> <iu> <WC_U(1:3,i,iu) from VSRD>
! Other lines are INPUT's own messages.
      PROGRAM PBCHAIN
      INCLUDE 'AVL.INC'
      INTEGER NF
      PARAMETER (NF=14)
      CHARACTER*40 ENT(2,NF)
      CHARACTER*256 FNAME, LABEL, SELF, CWD, CMD
      LOGICAL ERROR
      INTEGER IB, L, IERR, K, IU, IV, ISY0, IZS0, NC, I, ICM
      PARAMETER (ICM=400)
      REAL PC(3,ICM), WP(3,ICM,6), ZSY0, SRC0, BLEN, XD
      REAL BV(7), ZV(7), SV(7)
      INTEGER IYV(7), IZV(7)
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
       WRITE(*,'(A)') '# INPUT, SRDSET and VSRD of AVL 3.52, '//
     &   'one process per file (probe body_chain, T216)'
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
      SRCORE = 1.0
      CALL INPUT(4,FNAME,ERROR)
      IERR = 0
      IF(ERROR) IERR = 1
      ISY0 = IYSYM
      IZS0 = IZSYM
      ZSY0 = ZSYM
      SRC0 = SRCORE
      XYZREF(1) = XYZREF0(1)
      XYZREF(2) = XYZREF0(2)
      XYZREF(3) = XYZREF0(3)
C
C---- field points: built from AVL's own nodes
      NC = 0
      IF(.NOT.ERROR) THEN
       DO IB = 1, NBODY
        L = LFRST(IB)
        K = LFRST(IB) + NL(IB) - 1
        BLEN = SQRT( (RL(1,K)-RL(1,L))**2 + (RL(2,K)-RL(2,L))**2
     &             + (RL(3,K)-RL(3,L))**2 )
        IF(BLEN.EQ.0.0) BLEN = 1.0
        XD = 0.25*BLEN
        NC = NC + 1
        PC(1,NC) = RL(1,L) - XD
        PC(2,NC) = RL(2,L)
        PC(3,NC) = RL(3,L)
        DO L = LFRST(IB), K
         NC = NC + 1
         PC(1,NC) = RL(1,L)
         PC(2,NC) = RL(2,L)
         PC(3,NC) = RL(3,L)
         IF(MOD(L-LFRST(IB),2).EQ.0) THEN
          NC = NC + 1
          PC(1,NC) = RL(1,L) + 0.03*BLEN
          PC(2,NC) = RL(2,L) + 0.7*RADL(L) + 0.05*BLEN
          PC(3,NC) = RL(3,L) - 0.4*RADL(L) - 0.02*BLEN
         ENDIF
        ENDDO
        NC = NC + 1
        PC(1,NC) = RL(1,K) + XD
        PC(2,NC) = RL(2,K)
        PC(3,NC) = RL(3,K)
       ENDDO
      ENDIF
C
      WRITE(*,'(A,1X,A,A,A,1X,I1,1X,I0,1X,I0,1X,I0,1X,I0,1X,I0,'//
     &  '5ES25.16E3)')
     &  'FILE', TRIM(LABEL), '/', TRIM(FNAME), IERR, NBODY, NLNODE, NC,
     &  ISY0, IZS0, ZSY0, SRC0, XYZREF(1), XYZREF(2), XYZREF(3)
      DO I = 1, NC
       WRITE(*,'(A,1X,I0,3ES25.16E3)') 'PT', I, PC(1,I), PC(2,I),
     &   PC(3,I)
      ENDDO
      IF(ERROR) THEN
       FLUSH(6)
       STOP
      ENDIF
C
      BV(1) = 1.0
      IYV(1) = ISY0
      IZV(1) = IZS0
      ZV(1) = ZSY0
      SV(1) = SRC0
      DO IV = 2, 5
       BV(IV) = 1.0
       IF(IV.GE.4) BV(IV) = SQRT(1.0 - 0.64)
       IYV(IV) = MOD(IV,2)
       IZV(IV) = 0
       ZV(IV) = 0.0
       SV(IV) = SRC0
      ENDDO
      BV(6) = 1.0
      IYV(6) = -1
      IZV(6) = 1
      ZV(6) = -1.0
      SV(6) = -0.5
      BV(7) = SQRT(1.0 - 0.64)
      IYV(7) = 1
      IZV(7) = -1
      ZV(7) = 0.25
      SV(7) = 2.0
C
      DO IV = 1, 7
       BETM = BV(IV)
       IYSYM = IYV(IV)
       IZSYM = IZV(IV)
       ZSYM = ZV(IV)
       SRCORE = SV(IV)
       WRITE(*,'(A,1X,I0,ES25.16E3,1X,I0,1X,I0,2ES25.16E3)')
     &  'VAR', IV, BETM, IYSYM, IZSYM, ZSYM, SRCORE
       CALL SRDSET(BETM,XYZREF,IYSYM,
     &             NBODY,LFRST,NLMAX,
     &             NL,RL,RADL,
     &             SRC_U,DBL_U)
       CALL VSRD(BETM,IYSYM,YSYM,IZSYM,ZSYM,SRCORE,
     &           NBODY,LFRST,NLMAX,
     &           NL,RL,RADL,
     &           6,SRC_U,DBL_U,
     &           NC,PC,
     &           WP,ICM)
       DO I = 1, NC
        DO IU = 1, 6
         WRITE(*,'(A,1X,I0,1X,I0,3ES25.16E3)') 'W', I, IU,
     &     WP(1,I,IU), WP(2,I,IU), WP(3,I,IU)
        ENDDO
       ENDDO
      ENDDO
      FLUSH(6)
      END
