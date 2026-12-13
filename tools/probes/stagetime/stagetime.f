! needs: avl_heap_inc.f90, avl_heap.f90, ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f, asetup.f, aero.f, atpforc.f, cdcl.f, matrix-lapackdp.f
! needs-nodp: matrix-lapacksubs.f
C***********************************************************************
C     AVL 3.52's time per solver stage (task T996), for docs/: INPUT and
C     ENCALC as avl.f does them, then SETUP's stages copied from
C     asetup.f with a clock around each (AIC build, AIC factoring, body
C     source+doublet setup, bound-vortex velocity matrix), GUCALC (the
C     unit solutions), and GAMSUM, VELSUM and AERO at one flight state,
C     each repeated NREP times. Prints wall-clock seconds (SYSTEM_CLOCK)
C     and CPU seconds (CPU_TIME) per stage. Only timers are added; the
C     arithmetic is AVL's.
C
C     usage: stagetime <file.avl> [nrep]
C***********************************************************************
      PROGRAM STAGETIME
      use avl_heap_inc
      INCLUDE 'AVL.INC'
      CHARACTER*256 FNAME, ARG
      LOGICAL ERROR
      INTEGER I, J, N, J1, JN, I1, IV, JV, NU, NREP, K
      REAL WORK(NVMAX)
      INTEGER*8 C0, C1, RATE
      REAL T0, T1
C
      NREP = 20
      IF(COMMAND_ARGUMENT_COUNT().LT.1) THEN
       WRITE(*,'(A)') 'usage: stagetime <file.avl> [nrep]'
       STOP 1
      ENDIF
      CALL GET_COMMAND_ARGUMENT(1, FNAME)
      IF(COMMAND_ARGUMENT_COUNT().GE.2) THEN
       CALL GET_COMMAND_ARGUMENT(2, ARG)
       READ(ARG,*) NREP
      ENDIF
      CALL AVLHEAP_INIT
      PI = 4.0*ATAN(1.0)
      DTR = PI/180.0
      VRCOREC = 0.00
      VRCOREW = 2.0
      SRCORE  = 1.0
      CALL SYSTEM_CLOCK(C0, RATE)
      CALL CPU_TIME(T0)
      CALL INPUT(4,FNAME,ERROR)
      IF(ERROR) STOP 2
      SAXFR = 0.25
      CALL ENCALC
      XYZREF(1) = XYZREF0(1)
      XYZREF(2) = XYZREF0(2)
      XYZREF(3) = XYZREF0(3)
      CALL LAP('input+encalc', C0, T0, 1)
      WRITE(*,'(A,1X,I0)') '# vortices', NVOR
C
      AMACH = MACH
      BETM = SQRT(1.0 - AMACH**2)
C---- asetup.f SETUP, AIC build (VVOR into WC_GAM, AICN, TE rows)
      CALL SYSTEM_CLOCK(C0)
      CALL CPU_TIME(T0)
      CALL VVOR(BETM,IYSYM,YSYM,IZSYM,ZSYM,
     &          VRCOREC,VRCOREW,
     &          NVOR,RV1,RV2,LVCOMP,CHORDV,
     &          NVOR,RC ,    LVCOMP,.FALSE.,
     &          WC_GAM,NVMAX)
      DO I = 1, NVOR
        DO J = 1, NVOR
          AICN(I,J) = WC_GAM(1,I,J)*ENC(1,I)
     &              + WC_GAM(2,I,J)*ENC(2,I)
     &              + WC_GAM(3,I,J)*ENC(3,I)
          LVNC(I) = .TRUE.
        ENDDO
      ENDDO
      DO 10 N = 1, NSURF
        IF(LFWAKE(N)) GO TO 10
        J1 = JFRST(N)
        JN = JFRST(N) + NJ(N)-1
        DO J = J1, JN
          I1 = IJFRST(J)
          IV = IJFRST(J) + NVSTRP(J) - 1
          DO JV = 1, NVOR
            AICN(IV,JV) = 0.
          ENDDO
          LVNC(IV) = .FALSE.
          DO JV = I1, IV
            AICN(IV,JV) = 1.0
          ENDDO
        ENDDO
 10   CONTINUE
      CALL LAP('aic', C0, T0, 1)
C---- LU factoring
      CALL LUDCMP(NVMAX,NVOR,AICN,IAPIV,WORK)
      LAIC = .TRUE.
      CALL LAP('lu', C0, T0, 1)
C---- body source+doublet setup
      CALL SRDSET(BETM,XYZREF,IYSYM,
     &            NBODY,LFRST,NLMAX,
     &            NL,RL,RADL,
     &            SRC_U,DBL_U)
      NU = 6
      CALL VSRD(BETM,IYSYM,YSYM,IZSYM,ZSYM,SRCORE,
     &          NBODY,LFRST,NLMAX,
     &          NL,RL,RADL,
     &          NU,SRC_U,DBL_U,
     &          NVOR,RC,
     &          WCSRD_U,NVMAX)
      LSRD = .TRUE.
      CALL LAP('bodies', C0, T0, 1)
C---- bound-vortex velocity matrix
      CALL VVOR(BETM,IYSYM,YSYM,IZSYM,ZSYM,
     &          VRCOREC,VRCOREW,
     &          NVOR,RV1,RV2,LVCOMP,CHORDV,
     &          NVOR,RV ,    LVCOMP,.TRUE.,
     &          WV_GAM,NVMAX)
      NU = 6
      CALL VSRD(BETM,IYSYM,YSYM,IZSYM,ZSYM,SRCORE,
     &          NBODY,LFRST,NLMAX,
     &          NL,RL,RADL,
     &          NU,SRC_U,DBL_U,
     &          NVOR,RV ,
     &          WVSRD_U,NVMAX)
      LVEL = .TRUE.
      CALL LAP('velocity-matrix', C0, T0, 1)
C---- unit solutions
      CALL GUCALC
      CALL LAP('unit-solutions', C0, T0, 1)
C---- one flight state, as solverdump sets it
      ALFA = 5.0*DTR
      BETA = 0.0
      VINF(1) = COS(ALFA)
      VINF(2) = 0.0
      VINF(3) = SIN(ALFA)
      WROT(1) = 0.0
      WROT(2) = 0.0
      WROT(3) = 0.0
      DO K = 1, NREP
       CALL GAMSUM
      ENDDO
      CALL LAP('gamsum', C0, T0, NREP)
      DO K = 1, NREP
       CALL VELSUM
      ENDDO
      CALL LAP('velsum', C0, T0, NREP)
      DO K = 1, NREP
       CALL AERO
      ENDDO
      CALL LAP('aero', C0, T0, NREP)
      WRITE(*,'(A,ES14.6)') '# CLTOT', CLTOT
      END


      SUBROUTINE LAP(NAME, C0, T0, NREP)
C---- prints the wall and CPU seconds since C0, T0 per repetition, then
C     restarts both clocks
      CHARACTER*(*) NAME
      INTEGER*8 C0, C1, RATE
      REAL T0, T1
      INTEGER NREP
      CALL SYSTEM_CLOCK(C1, RATE)
      CALL CPU_TIME(T1)
      WRITE(*,'(A,1X,A,2(1X,F12.6))') 'stage', NAME,
     &  DBLE(C1-C0)/DBLE(RATE)/NREP, (T1-T0)/NREP
      CALL SYSTEM_CLOCK(C0)
      CALL CPU_TIME(T0)
      END
