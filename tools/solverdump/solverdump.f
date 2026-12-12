! needs: avl_heap_inc.f90, avl_heap.f90, ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f, asetup.f, aero.f, atpforc.f, cdcl.f, matrix-lapackdp.f
! needs-nodp: matrix-lapacksubs.f
!
! Solver reference dump (T077): loads one .avl file through AVL 3.52's own
! INPUT and ENCALC (as geomdump does), then prints, with 17 significant
! digits (ES25.16E3):
!  - the normalwash AIC matrix AICN as SETUP assembles it, before LUDCMP
!    factors it (VVOR at the control points dotted with ENC, then the
!    sum(Gamma) = 0 rows of surfaces that shed no wake), and
!  - the unit-solution circulations GAM_U_0(i, 1..6) of GUCALC (unit
!    freestream u, v, w and unit rotations p, q, r about XYZREF), after
!    AVL's real SETUP (AIC, LAPACK LU, bodies' SRDSET and VSRD) and GUCALC,
!    and GUCALC's control sensitivities GAM_U_D(i, 1..6, n) (T080) and
!    design sensitivities GAM_U_G(i, 1..6, n) (T315);
!  - GAMSUM at one flight state (T081): alpha 5 deg, beta -2 deg (VINF as
!    aero.f VINFAB sets it), WROT = (0.12, -0.05, 0.03), DELCON(n) =
!    0.5 n - 1, DELDES(n) = 0.25 n: GAM, GAM_U, GAM_D, GAM_G and the
!    bodies' SRC, DBL;
!  - VELSUM at that state (T082): the velocities WC at the control points
!    and WV at the bound midpoints, the bodies' part WCSRD, WVSRD, and
!    their unit, control and design sensitivities;
!  - GDCALC (T316) at two flight states: the state above, then alpha
!    -3 deg, beta 4 deg, WROT = (-0.07, 0.09, 0.02): the controls'
!    GAM_D and the design variables' GAM_G solved directly from the
!    state's VINF, WROT and the bodies' WCSRD_U (as EXEC calls it);
!  - AERO (T317) back at the first state, after GAMSUM and VELSUM as EXEC
!    calls them: per strip CFSTRP, CMSTRP (body axes, about XYZREF) and
!    CLSTRP, CDSTRP, CYSTRP (stability axes), per surface CFSURF, CMSURF,
!    CLSURF, CDSURF, CYSURF, and SFFORC's per-vortex loading DCP with
!    its unit, control and design sensitivities (T318).
! The flight state is the file's own: MACH = MACH0 (INPUT sets it),
! XYZREF = XYZREF0 (as a new run case starts, avl.f RUNINI), and the core
! radii VRCOREC 0, VRCOREW 2, SRCORE 1 (avl.f DEFINI) unless the file has
! a CORE line. The reference build links the LAPACK solver
! (matrix-lapackdp.f with matrix-lapacksubs.f, bin/Makefile.gfortranDP).
!
! Usage, from the folder of the file (so AFILE/BFILE names resolve):
!   solverdump <file.avl>
!
! Output:
!   # comment lines
!   SOLVER <ERROR 0/1> <NVOR> <NBODY> <NROWS> <NCONTROL> <NDESIGN>
!          <MACH> <BETM> <XYZREF(1:3)>
!   LVNC <i> <T/F>      (every vortex: T if its control point has a V.n
!                        equation, F for a no-wake trailing-edge row)
!   AICS <i> <sum_j AICN(i,j), j = 1..NVOR in order> <AICN(i,i)>
!                       (every row)
!   AIC <i> <j> <AICN(i,j)>  (every column of NROWS sampled rows: all rows
!                        when NVOR <= 100, else rows 1, 1+K, 1+2K, ... and
!                        NVOR, with K = (NVOR+39)/40)
!   GAM <i> <GAM_U_0(i,1..6)>   (every vortex)
!   GAMD <n> <i> <GAM_U_D(i,1..6,n)>   (every control n, every vortex)
!   GAMG <n> <i> <GAM_U_G(i,1..6,n)>   (every design variable n, every
!                        vortex; T315)
!   STATE <ALFA> <BETA> <VINF(1:3)> <WROT(1:3)>   (radians)
!   DELCON <n> <DELCON(n)>         (every control)
!   GAMS <i> <GAM(i)> <GAM_U(i,1..6)>   (every vortex)
!   GAMSD <n> <i> <GAM_D(i,n)>     (every control, every vortex)
!   DELDES <n> <DELDES(n)>         (every design variable; T315)
!   GAMSG <n> <i> <GAM_G(i,n)>     (every design variable, every vortex)
!   SRC <l> <SRC(l)> <DBL(1:3,l)>  (every body node slot, l = 1..NLNODE)
!   VEL <i> <WC(1:3,i)> <WV(1:3,i)>   (VELSUM at that state, T082; every
!                        vortex)
!   VSRD <i> <WCSRD(1:3,i)> <WVSRD(1:3,i)>   (every vortex, only with
!                        bodies)
!   VELU <n> <i> <WC_U(1:3,i,n)> <WV_U(1:3,i,n)>   (n = 1..6, sampled
!                        rows i as for AIC)
!   VELD <n> <i> <WC_D(1:3,i,n)> <WV_D(1:3,i,n)>   (every control,
!                        sampled rows)
!   VELG <n> <i> <WC_G(1:3,i,n)> <WV_G(1:3,i,n)>   (every design
!                        variable, sampled rows)
!   GDSTATE <k> <ALFA> <BETA> <VINF(1:3)> <WROT(1:3)>   (GDCALC's
!                        flight state k = 1, 2; T316)
!   GDD <k> <n> <i> <GAM_D(i,n)>   (GDCALC at state k: every control,
!                        every vortex)
!   GDG <k> <n> <i> <GAM_G(i,n)>   (GDCALC at state k: every design
!                        variable, every vortex)
!   FSTRIP <j> <CFSTRP(1:3,j)> <CMSTRP(1:3,j)> <CLSTRP(j)> <CDSTRP(j)>
!          <CYSTRP(j)>   (AERO at the STATE above; every strip; T317)
!   FSPAN <j> <CNC(j)> <CL_LSTRP(j)> <CD_LSTRP(j)> <CMC4_LSTRP(j)>
!          <CA_LSTRP(j)> <CN_LSTRP(j)> <CLT_LSTRP(j)> <CLA_LSTRP(j)>
!          <CMLE_LSTRP(j)>   (strip-local loading, every strip; T322)
!   FSURF <is> <CFSURF(1:3,is)> <CMSURF(1:3,is)> <CLSURF(is)>
!          <CDSURF(is)> <CYSURF(is)>   (every surface)
!   FSURFL <is> <CF_LSRF(1:3,is)> <CM_LSRF(1:3,is)> <CL_LSRF(is)>
!          <CD_LSRF(is)>   (surface-local loads, every surface; T357)
!   DCP <i> <DCP(i)> <DCP_U(i,1..6)>   (sampled rows i as for AIC)
!   DCPD <n> <i> <DCP_D(i,n)>   (every control, sampled rows)
!   DCPG <n> <i> <DCP_G(i,n)>   (every design variable, sampled rows)
!   FSTRU <n> <j> <CFST_U(1:3,j,n)> <CMST_U(1:3,j,n)> <CLST_U(j,n)>
!          <CDST_U(j,n)> <CYST_U(j,n)> <CNC_U(j,n)>   (n = 1..6, every
!          strip; T323)
!   FSTRD <n> <j> ... _D ...   (every control, every strip)
!   FSTRG <n> <j> ... _G ...   (every design variable, every strip)
!   FSURU <n> <is> <CFS_U(1:3,is,n)> <CMS_U(1:3,is,n)> <CLS_U(is,n)>
!          <CDS_U(is,n)> <CYS_U(is,n)>   (n = 1..6, every surface)
!   FSURD <n> <is> ... _D ...   (every control, every surface)
!   FSURG <n> <is> ... _G ...   (every design variable, every surface)
!   FBODY <ib> <CFBDY(1:3,ib)> <CMBDY(1:3,ib)> <CLBDY(ib)> <CDBDY(ib)>
!          <CYBDY(ib)>   (BDFORC, every body; T324)
!   DCPB <ib> <l> <DCPB(1:3,l)>   (every body segment's first node l)
!   FTOT <CFTOT(1:3)> <CMTOT(1:3)> <CLTOT> <CDTOT> <CYTOT> <CDVTOT>
!          (AERO's totals: surfaces, bodies, IYSYM, CDREF)
!   FTOTU <n> <CFTOT_U(1:3,n)> <CMTOT_U(1:3,n)> <CLTOT_U(n)>
!          <CDTOT_U(n)> <CYTOT_U(n)>   (n = 1..6)
!   FTOTD <n> ... _D ...   (every control)
!   FTOTG <n> ... _G ...   (every design variable)
!   BTOTU <n> ... _U ...   (BDFORC alone from zero totals: the bodies'
!          unit sensitivities summed in body order; only with bodies)
!   TPRT <j> <RT1(1:3,j)> <RT2(1:3,j)> <RTC(1:3,j)> <NY> <NZ>
!          (TPFORC's wake trace of every strip j, from its last vortex,
!          in PGMAT's axes at alpha = beta = 0; NY, NZ its Trefftz-plane
!          normal; T327. TPFORC's own code, copied.)
!   TPV <j> <GAMS(j)> <VY> <VZ> <DWWAKE(j)>   (TPFORC's strip circulation
!          and the crossflow velocity at strip j's trace centre, copied
!          from TPFORC; DWWAKE from AERO's own TPFORC call; T328)
!   TPVU <j> <GAMS_U(j,1:6)> <VY_U(1:6)> <VZ_U(1:6)>   (their unit
!          sensitivities, every strip)
!   TPFF <CLFF> <CYFF> <CDFF> <SPANEF>   (AERO's own TPFORC call; T329)
!   TPFFU <n> <CLFF_U(n)> <CYFF_U(n)> <CDFF_U(n)> <SPANEF_U(n)>   (n = 1..6)
!   TPFFD <n> ... _D ...   (every control)
!   TPFFG <n> ... _G ...   (every design variable)
!   HINGE <l> <CHINGE(l)> <CHINGE_U(l,1:6)>   (SFFORC's hinge moments,
!          every control l, from AERO's call; T099)
!   HINGED <l> <n> <CHINGE_D(l,n)>   (every control l and control n)
!   HINGEG <l> <n> <CHINGE_G(l,n)>   (every control l and design n)
!   DCPN <i> <DCP(i)> <DCP_U(i,1..6)>   (T356, files with bodies only:
!          SFFORC again at the same state with the near-field option
!          LNFLD_WV on (OPER's O menu, N), so the bound-leg forces use the
!          total velocity WV, bodies included; sampled rows as for DCP)
!   S2STATE <ALFA> <BETA> <VINF(1:3)> <WROT(1:3)>   (T353: GAMSUM,
!          VELSUM and AERO again at GDCALC's second state, alpha -3 deg,
!          beta 4 deg, WROT = (-0.07, 0.09, 0.02), same DELCON, DELDES)
!   S2STRIP <j> ... as FSTRIP ...   (every strip)
!   S2TOT ... as FTOT ...
!   S2TOTU <n> ... as FTOTU ...   (n = 1..6)
!   S2DCP <i> <DCP(i)> <DCP_U(i,1..6)>   (sampled rows as for DCP)
!   S2HINGE <l> <CHINGE(l)> <CHINGE_U(l,1:6)>   (every control; T822)
!   S2TPFF <CLFF> <CYFF> <CDFF> <SPANEF>   (AERO's TPFORC call; T823)
!   S2TOTD <n> ... as FTOTD ...   (every control; T825)
!   S2TOTG <n> ... as FTOTG ...   (every design variable)
!   S2FBODY <ib> ... as FBODY ...   (every body; T826)
!   S2SURF <is> ... as FSURF ...   (every surface; T827)
!   S2SPAN <j> ... as FSPAN ...   (every strip; T828)
!   S2CDV <j> <CDV_LSTRP(j)>   (every strip's viscous drag, 0 without
!          a polar; T829)
!   S2CDVS <is> <CDVSURF(is)>   (every surface's viscous drag)
!   S3TOT ... as FTOT ...   (AERO again at the second state with
!          CDREF = 0.02; T830)
!   S3TOTU <n> ... as FTOTU ...   (n = 1..6)
!   S4TOT ... as FTOT ...   (GAMSUM, VELSUM, AERO at alpha 15 deg,
!          beta -10 deg, WROT = (0.2, -0.15, 0.1), CDREF 0; T832)
!   S4TOTU <n> ... as FTOTU ...   (n = 1..6)
! A file AVL stops on prints INPUT's message and SOLVER 1. Lines that do
! not start with one of the keys above are AVL's own messages.
      PROGRAM SOLVERDUMP
      use avl_heap_inc
      INCLUDE 'AVL.INC'
      CHARACTER*256 FNAME
      LOGICAL ERROR, ROW
      INTEGER I, J, K, K40, N, NROWS, J1, JN, I1, IV, JV, L, KS
      REAL S, BETMD
      REAL TP(3,3), TP_M(3,3), TP_A(3,3), TP_B(3,3)
      REAL RT1(3,NSMAX), RT2(3,NSMAX), RTC(3,NSMAX)
      REAL ALFAT, BETAT, DYT, DZT, DST
      REAL GS(NSMAX), GSU(NSMAX,6), HPI, YOFF, ZOFF, TNY, TNZ, YC, ZC,
     &     VY, VZ, VYU(6), VZU(6), DSYZ, RCORE, DY1, DY2, DZ1, DZ2,
     &     RSQ1, RSQ2
      INTEGER JC
C
      IF(COMMAND_ARGUMENT_COUNT().NE.1) THEN
       WRITE(*,'(A)') 'usage: solverdump <file.avl>'
       STOP 1
      ENDIF
      CALL GET_COMMAND_ARGUMENT(1, FNAME)
      CALL AVLHEAP_INIT
      PI = 4.0*ATAN(1.0)
      DTR = PI/180.0
C---- avl.f DEFINI's core radii (a CORE line in the file overrides them)
      VRCOREC = 0.00
      VRCOREW = 2.0
      SRCORE  = 1.0
      WRITE(*,'(A)') '# Solver arrays of AVL 3.52 after INPUT, '//
     &  'ENCALC, SETUP and GUCALC (tools/solverdump, T077)'
      WRITE(*,'(A,A)') '# file: ', TRIM(FNAME)
      CALL INPUT(4,FNAME,ERROR)
      IF(ERROR) THEN
       WRITE(*,'(A)') 'SOLVER 1'
       STOP
      ENDIF
      SAXFR = 0.25
      CALL ENCALC
      XYZREF(1) = XYZREF0(1)
      XYZREF(2) = XYZREF0(2)
      XYZREF(3) = XYZREF0(3)
C
C---- SETUP's AIC assembly, copied verbatim from asetup.f (lines 45-90),
C     to print AICN before LUDCMP overwrites it with its factors.
      AMACH = MACH
      BETM = SQRT(1.0 - AMACH**2)
       CALL VVOR(BETM,IYSYM,YSYM,IZSYM,ZSYM,
     &           VRCOREC,VRCOREW,
     &           NVOR,RV1,RV2,LVCOMP,CHORDV,
     &           NVOR,RC ,    LVCOMP,.FALSE.,
     &           WC_GAM,NVMAX)
C
       DO I = 1, NVOR
         DO J = 1, NVOR
           AICN(I,J) = WC_GAM(1,I,J)*ENC(1,I)
     &               + WC_GAM(2,I,J)*ENC(2,I)
     &               + WC_GAM(3,I,J)*ENC(3,I)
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
 10    CONTINUE
C
      K = (NVOR+39)/40
      K40 = K
      NROWS = 0
      DO I = 1, NVOR
       ROW = NVOR.LE.100 .OR. MOD(I-1,K).EQ.0 .OR. I.EQ.NVOR
       IF(ROW) NROWS = NROWS + 1
      ENDDO
      BETMD = BETM
      WRITE(*,'(A,1X,I1,5(1X,I0),5ES25.16E3)') 'SOLVER', 0, NVOR,
     &  NBODY, NROWS, NCONTROL, NDESIGN, MACH, BETMD,
     &  XYZREF(1), XYZREF(2), XYZREF(3)
      DO I = 1, NVOR
       WRITE(*,'(A,1X,I0,1X,L1)') 'LVNC', I, LVNC(I)
      ENDDO
      DO I = 1, NVOR
       S = 0.0
       DO J = 1, NVOR
        S = S + AICN(I,J)
       ENDDO
       WRITE(*,'(A,1X,I0,2ES25.16E3)') 'AICS', I, S, AICN(I,I)
      ENDDO
      DO I = 1, NVOR
       ROW = NVOR.LE.100 .OR. MOD(I-1,K).EQ.0 .OR. I.EQ.NVOR
       IF(ROW) THEN
        DO J = 1, NVOR
         WRITE(*,'(A,2(1X,I0),ES25.16E3)') 'AIC', I, J, AICN(I,J)
        ENDDO
       ENDIF
      ENDDO
C
C---- AVL's own SETUP (rebuilds and factors the AIC, sets up the bodies)
C     and GUCALC, as EXEC calls them for a new Mach number.
      LAIC = .FALSE.
      LSRD = .FALSE.
      LVEL = .FALSE.
      CALL SETUP
      CALL GUCALC
      DO I = 1, NVOR
       WRITE(*,'(A,1X,I0,6ES25.16E3)') 'GAM', I,
     &   (GAM_U_0(I,N), N = 1, 6)
      ENDDO
      DO N = 1, NCONTROL
       DO I = 1, NVOR
        WRITE(*,'(A,2(1X,I0),6ES25.16E3)') 'GAMD', N, I,
     &    (GAM_U_D(I,K,N), K = 1, 6)
       ENDDO
      ENDDO
      DO N = 1, NDESIGN
       DO I = 1, NVOR
        WRITE(*,'(A,2(1X,I0),6ES25.16E3)') 'GAMG', N, I,
     &    (GAM_U_G(I,K,N), K = 1, 6)
       ENDDO
      ENDDO
C
C---- GAMSUM at one flight state; VINF as aero.f VINFAB sets it
      ALFA = 5.0*DTR
      BETA = -2.0*DTR
      VINF(1) =  COS(ALFA)*COS(BETA)
      VINF(2) =          -SIN(BETA)
      VINF(3) =  SIN(ALFA)*COS(BETA)
      WROT(1) = 0.12
      WROT(2) = -0.05
      WROT(3) = 0.03
      DO N = 1, NCONTROL
       DELCON(N) = 0.5*FLOAT(N) - 1.0
      ENDDO
      DO N = 1, NDESIGN
       DELDES(N) = 0.25*FLOAT(N)
      ENDDO
      CALL GAMSUM
      WRITE(*,'(A,8ES25.16E3)') 'STATE', ALFA, BETA,
     &  VINF(1), VINF(2), VINF(3), WROT(1), WROT(2), WROT(3)
      DO N = 1, NCONTROL
       WRITE(*,'(A,1X,I0,ES25.16E3)') 'DELCON', N, DELCON(N)
      ENDDO
      DO I = 1, NVOR
       WRITE(*,'(A,1X,I0,7ES25.16E3)') 'GAMS', I, GAM(I),
     &   (GAM_U(I,K), K = 1, 6)
      ENDDO
      DO N = 1, NCONTROL
       DO I = 1, NVOR
        WRITE(*,'(A,2(1X,I0),ES25.16E3)') 'GAMSD', N, I, GAM_D(I,N)
       ENDDO
      ENDDO
      DO N = 1, NDESIGN
       WRITE(*,'(A,1X,I0,ES25.16E3)') 'DELDES', N, DELDES(N)
      ENDDO
      DO N = 1, NDESIGN
       DO I = 1, NVOR
        WRITE(*,'(A,2(1X,I0),ES25.16E3)') 'GAMSG', N, I, GAM_G(I,N)
       ENDDO
      ENDDO
      DO L = 1, NLNODE
       WRITE(*,'(A,1X,I0,4ES25.16E3)') 'SRC', L, SRC(L),
     &   DBL(1,L), DBL(2,L), DBL(3,L)
      ENDDO
C
C---- VELSUM at the same state
      CALL VELSUM
      DO I = 1, NVOR
       WRITE(*,'(A,1X,I0,6ES25.16E3)') 'VEL', I,
     &   (WC(K,I), K = 1, 3), (WV(K,I), K = 1, 3)
      ENDDO
      IF(NBODY.GT.0) THEN
       DO I = 1, NVOR
        WRITE(*,'(A,1X,I0,6ES25.16E3)') 'VSRD', I,
     &    (WCSRD(K,I), K = 1, 3), (WVSRD(K,I), K = 1, 3)
       ENDDO
      ENDIF
      DO N = 1, 6
       DO I = 1, NVOR
        ROW = NVOR.LE.100 .OR. MOD(I-1,K40).EQ.0 .OR. I.EQ.NVOR
        IF(ROW) WRITE(*,'(A,2(1X,I0),6ES25.16E3)') 'VELU', N, I,
     &    (WC_U(K,I,N), K = 1, 3), (WV_U(K,I,N), K = 1, 3)
       ENDDO
      ENDDO
      DO N = 1, NCONTROL
       DO I = 1, NVOR
        ROW = NVOR.LE.100 .OR. MOD(I-1,K40).EQ.0 .OR. I.EQ.NVOR
        IF(ROW) WRITE(*,'(A,2(1X,I0),6ES25.16E3)') 'VELD', N, I,
     &    (WC_D(K,I,N), K = 1, 3), (WV_D(K,I,N), K = 1, 3)
       ENDDO
      ENDDO
      DO N = 1, NDESIGN
       DO I = 1, NVOR
        ROW = NVOR.LE.100 .OR. MOD(I-1,K40).EQ.0 .OR. I.EQ.NVOR
        IF(ROW) WRITE(*,'(A,2(1X,I0),6ES25.16E3)') 'VELG', N, I,
     &    (WC_G(K,I,N), K = 1, 3), (WV_G(K,I,N), K = 1, 3)
       ENDDO
      ENDDO
C
C---- GDCALC at two flight states: the state above, then a second one.
C     Every declared control and design variable is defined, as avl.f
C     PARSET sets LCONDEF and LDESDEF after LOAD.
      DO N = 1, NCONTROL
       LCONDEF(N) = .TRUE.
      ENDDO
      DO N = 1, NDESIGN
       LDESDEF(N) = .TRUE.
      ENDDO
      DO KS = 1, 2
       IF(KS.EQ.2) THEN
        ALFA = -3.0*DTR
        BETA = 4.0*DTR
        VINF(1) =  COS(ALFA)*COS(BETA)
        VINF(2) =          -SIN(BETA)
        VINF(3) =  SIN(ALFA)*COS(BETA)
        WROT(1) = -0.07
        WROT(2) = 0.09
        WROT(3) = 0.02
       ENDIF
       CALL GDCALC(NCONTROL,LCONDEF,ENC_D,GAM_D)
       CALL GDCALC(NDESIGN ,LDESDEF,ENC_G,GAM_G)
       WRITE(*,'(A,1X,I0,8ES25.16E3)') 'GDSTATE', KS, ALFA, BETA,
     &   VINF(1), VINF(2), VINF(3), WROT(1), WROT(2), WROT(3)
       DO N = 1, NCONTROL
        DO I = 1, NVOR
         WRITE(*,'(A,3(1X,I0),ES25.16E3)') 'GDD', KS, N, I, GAM_D(I,N)
        ENDDO
       ENDDO
       DO N = 1, NDESIGN
        DO I = 1, NVOR
         WRITE(*,'(A,3(1X,I0),ES25.16E3)') 'GDG', KS, N, I, GAM_G(I,N)
        ENDDO
       ENDDO
      ENDDO
C
C---- AERO back at the first state: EXEC follows GDCALC with GAMSUM,
C     VELSUM and AERO. The force flags are avl.f DEFINI's (LVISC is the
C     file's, as INPUT sets it).
      ALFA = 5.0*DTR
      BETA = -2.0*DTR
      VINF(1) =  COS(ALFA)*COS(BETA)
      VINF(2) =          -SIN(BETA)
      VINF(3) =  SIN(ALFA)*COS(BETA)
      WROT(1) = 0.12
      WROT(2) = -0.05
      WROT(3) = 0.03
      LNFLD_WV = .FALSE.
      LTRFORCE = .FALSE.
      CALL GAMSUM
      CALL VELSUM
      CALL AERO
      DO J = 1, NSTRIP
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'FSTRIP', J,
     &   (CFSTRP(K,J), K = 1, 3), (CMSTRP(K,J), K = 1, 3),
     &   CLSTRP(J), CDSTRP(J), CYSTRP(J)
      ENDDO
      DO J = 1, NSTRIP
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'FSPAN', J, CNC(J),
     &   CL_LSTRP(J), CD_LSTRP(J), CMC4_LSTRP(J), CA_LSTRP(J),
     &   CN_LSTRP(J), CLT_LSTRP(J), CLA_LSTRP(J), CMLE_LSTRP(J)
      ENDDO
      DO J = 1, NSURF
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'FSURF', J,
     &   (CFSURF(K,J), K = 1, 3), (CMSURF(K,J), K = 1, 3),
     &   CLSURF(J), CDSURF(J), CYSURF(J)
      ENDDO
      DO J = 1, NSURF
       WRITE(*,'(A,1X,I0,8ES25.16E3)') 'FSURFL', J,
     &   (CF_LSRF(K,J), K = 1, 3), (CM_LSRF(K,J), K = 1, 3),
     &   CL_LSRF(J), CD_LSRF(J)
      ENDDO
      DO I = 1, NVOR
       ROW = NVOR.LE.100 .OR. MOD(I-1,K40).EQ.0 .OR. I.EQ.NVOR
       IF(ROW) WRITE(*,'(A,1X,I0,7ES25.16E3)') 'DCP', I, DCP(I),
     &   (DCP_U(I,N), N = 1, 6)
      ENDDO
      DO N = 1, NCONTROL
       DO I = 1, NVOR
        ROW = NVOR.LE.100 .OR. MOD(I-1,K40).EQ.0 .OR. I.EQ.NVOR
        IF(ROW) WRITE(*,'(A,2(1X,I0),ES25.16E3)') 'DCPD', N, I,
     &    DCP_D(I,N)
       ENDDO
      ENDDO
      DO N = 1, NDESIGN
       DO I = 1, NVOR
        ROW = NVOR.LE.100 .OR. MOD(I-1,K40).EQ.0 .OR. I.EQ.NVOR
        IF(ROW) WRITE(*,'(A,2(1X,I0),ES25.16E3)') 'DCPG', N, I,
     &    DCP_G(I,N)
       ENDDO
      ENDDO
      DO N = 1, 6
       DO J = 1, NSTRIP
        WRITE(*,'(A,2(1X,I0),10ES25.16E3)') 'FSTRU', N, J,
     &    (CFST_U(K,J,N), K = 1, 3), (CMST_U(K,J,N), K = 1, 3),
     &    CLST_U(J,N), CDST_U(J,N), CYST_U(J,N), CNC_U(J,N)
       ENDDO
      ENDDO
      DO N = 1, NCONTROL
       DO J = 1, NSTRIP
        WRITE(*,'(A,2(1X,I0),10ES25.16E3)') 'FSTRD', N, J,
     &    (CFST_D(K,J,N), K = 1, 3), (CMST_D(K,J,N), K = 1, 3),
     &    CLST_D(J,N), CDST_D(J,N), CYST_D(J,N), CNC_D(J,N)
       ENDDO
      ENDDO
      DO N = 1, NDESIGN
       DO J = 1, NSTRIP
        WRITE(*,'(A,2(1X,I0),10ES25.16E3)') 'FSTRG', N, J,
     &    (CFST_G(K,J,N), K = 1, 3), (CMST_G(K,J,N), K = 1, 3),
     &    CLST_G(J,N), CDST_G(J,N), CYST_G(J,N), CNC_G(J,N)
       ENDDO
      ENDDO
      DO N = 1, 6
       DO J = 1, NSURF
        WRITE(*,'(A,2(1X,I0),9ES25.16E3)') 'FSURU', N, J,
     &    (CFS_U(K,J,N), K = 1, 3), (CMS_U(K,J,N), K = 1, 3),
     &    CLS_U(J,N), CDS_U(J,N), CYS_U(J,N)
       ENDDO
      ENDDO
      DO N = 1, NCONTROL
       DO J = 1, NSURF
        WRITE(*,'(A,2(1X,I0),9ES25.16E3)') 'FSURD', N, J,
     &    (CFS_D(K,J,N), K = 1, 3), (CMS_D(K,J,N), K = 1, 3),
     &    CLS_D(J,N), CDS_D(J,N), CYS_D(J,N)
       ENDDO
      ENDDO
      DO N = 1, NDESIGN
       DO J = 1, NSURF
        WRITE(*,'(A,2(1X,I0),9ES25.16E3)') 'FSURG', N, J,
     &    (CFS_G(K,J,N), K = 1, 3), (CMS_G(K,J,N), K = 1, 3),
     &    CLS_G(J,N), CDS_G(J,N), CYS_G(J,N)
       ENDDO
      ENDDO
      DO J = 1, NBODY
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'FBODY', J,
     &   (CFBDY(K,J), K = 1, 3), (CMBDY(K,J), K = 1, 3),
     &   CLBDY(J), CDBDY(J), CYBDY(J)
      ENDDO
      DO J = 1, NBODY
       DO I = 1, NL(J) - 1
        L = LFRST(J) + I - 1
        WRITE(*,'(A,2(1X,I0),3ES25.16E3)') 'DCPB', J, L,
     &    (DCPB(K,L), K = 1, 3)
       ENDDO
      ENDDO
      WRITE(*,'(A,10ES25.16E3)') 'FTOT', (CFTOT(K), K = 1, 3),
     &  (CMTOT(K), K = 1, 3), CLTOT, CDTOT, CYTOT, CDVTOT
      DO N = 1, 6
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'FTOTU', N,
     &   (CFTOT_U(K,N), K = 1, 3), (CMTOT_U(K,N), K = 1, 3),
     &   CLTOT_U(N), CDTOT_U(N), CYTOT_U(N)
      ENDDO
      DO N = 1, NCONTROL
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'FTOTD', N,
     &   (CFTOT_D(K,N), K = 1, 3), (CMTOT_D(K,N), K = 1, 3),
     &   CLTOT_D(N), CDTOT_D(N), CYTOT_D(N)
      ENDDO
      DO N = 1, NDESIGN
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'FTOTG', N,
     &   (CFTOT_G(K,N), K = 1, 3), (CMTOT_G(K,N), K = 1, 3),
     &   CLTOT_G(N), CDTOT_G(N), CYTOT_G(N)
      ENDDO
      IF(NBODY.GT.0) THEN
       CDTOT = 0.
       CYTOT = 0.
       CLTOT = 0.
       DO K = 1, 3
        CFTOT(K) = 0.
        CMTOT(K) = 0.
       ENDDO
       DO N = 1, 6
        CDTOT_U(N) = 0.
        CYTOT_U(N) = 0.
        CLTOT_U(N) = 0.
        DO K = 1, 3
         CFTOT_U(K,N) = 0.
         CMTOT_U(K,N) = 0.
        ENDDO
       ENDDO
       CALL BDFORC
       DO N = 1, 6
        WRITE(*,'(A,1X,I0,9ES25.16E3)') 'BTOTU', N,
     &    (CFTOT_U(K,N), K = 1, 3), (CMTOT_U(K,N), K = 1, 3),
     &    CLTOT_U(N), CDTOT_U(N), CYTOT_U(N)
       ENDDO
      ENDIF
C---- TPFORC's wake trace (atpforc.f, T327)
      ALFAT = 0.
      BETAT = 0.
      CALL PGMAT(AMACH,ALFAT,BETAT,TP,TP_M,TP_A,TP_B)
      DO J = 1, NSTRIP
       I = IJFRST(J) + NVSTRP(J) - 1
       DO K = 1, 3
        RT1(K,J) = TP(K,1)*RV1(1,I)+TP(K,2)*RV1(2,I)+TP(K,3)*RV1(3,I)
        RT2(K,J) = TP(K,1)*RV2(1,I)+TP(K,2)*RV2(2,I)+TP(K,3)*RV2(3,I)
        RTC(K,J) = TP(K,1)*RC (1,I)+TP(K,2)*RC (2,I)+TP(K,3)*RC (3,I)
       ENDDO
       DYT = RT2(2,J) - RT1(2,J)
       DZT = RT2(3,J) - RT1(3,J)
       DST = SQRT(DYT*DYT + DZT*DZT)
       WRITE(*,'(A,1X,I0,11ES25.16E3)') 'TPRT', J,
     &   (RT1(K,J), K = 1, 3), (RT2(K,J), K = 1, 3),
     &   (RTC(K,J), K = 1, 3), -DZT / DST, DYT / DST
      ENDDO
C---- TPFORC's strip circulations and trace velocities (T328), copied
      HPI = 1.0 / (2.0*PI)
      YOFF = 2.0*YSYM
      ZOFF = 2.0*ZSYM
      DO JC = 1, NSTRIP
       GS(JC) = 0.
       DO N = 1, 6
        GSU(JC,N) = 0.
       ENDDO
       I1 = IJFRST(JC)
       DO I = I1, I1+NVSTRP(JC)-1
        GS(JC) = GS(JC) + GAM(I)
        DO N = 1, 6
         GSU(JC,N) = GSU(JC,N) + GAM_U(I,N)
        ENDDO
       ENDDO
      ENDDO
      DO 340 JC = 1, NSTRIP
       DYT = RT2(2,JC) - RT1(2,JC)
       DZT = RT2(3,JC) - RT1(3,JC)
       YC = RTC(2,JC)
       ZC = RTC(3,JC)
       VY = 0.
       VZ = 0.
       DO N = 1, 6
        VYU(N) = 0.
        VZU(N) = 0.
       ENDDO
       DO 330 JV = 1, NSTRIP
        DSYZ = SQRT(  (RT2(2,JV)-RT1(2,JV))**2
     &              + (RT2(3,JV)-RT1(3,JV))**2 )
        IF(LNCOMP(LSSURF(JC)) .EQ. LNCOMP(LSSURF(JV))) THEN
         RCORE = 0.
        ELSE
         RCORE = MAX( VRCOREC*CHORD(JV) , VRCOREW*DSYZ )
        ENDIF
        DY1 = YC - RT1(2,JV)
        DY2 = YC - RT2(2,JV)
        DZ1 = ZC - RT1(3,JV)
        DZ2 = ZC - RT2(3,JV)
        RSQ1 = SQRT((DY1**2 + DZ1**2)**2 + RCORE**4)
        RSQ2 = SQRT((DY2**2 + DZ2**2)**2 + RCORE**4)
        VY = VY + HPI*GS(JV)*( DZ1/RSQ1 - DZ2/RSQ2)
        VZ = VZ + HPI*GS(JV)*(-DY1/RSQ1 + DY2/RSQ2)
        DO N = 1, 6
         VYU(N) = VYU(N) + HPI*GSU(JV,N)*( DZ1/RSQ1 - DZ2/RSQ2)
         VZU(N) = VZU(N) + HPI*GSU(JV,N)*(-DY1/RSQ1 + DY2/RSQ2)
        ENDDO
        IF(IZSYM.NE.0) THEN
         DY1 = YC -       RT1(2,JV)
         DY2 = YC -       RT2(2,JV)
         DZ1 = ZC - (ZOFF-RT1(3,JV))
         DZ2 = ZC - (ZOFF-RT2(3,JV))
         RSQ1 = DY1*DY1 + DZ1*DZ1
         RSQ2 = DY2*DY2 + DZ2*DZ2
         VY = VY - HPI*GS(JV)*( DZ1/RSQ1 - DZ2/RSQ2)*IZSYM
         VZ = VZ - HPI*GS(JV)*(-DY1/RSQ1 + DY2/RSQ2)*IZSYM
         DO N = 1, 6
          VYU(N) = VYU(N) - HPI*GSU(JV,N)*( DZ1/RSQ1 - DZ2/RSQ2)*IZSYM
          VZU(N) = VZU(N) - HPI*GSU(JV,N)*(-DY1/RSQ1 + DY2/RSQ2)*IZSYM
         ENDDO
        ENDIF
        IF(IYSYM.NE.0) THEN
         DY1 = YC - (YOFF-RT1(2,JV))
         DY2 = YC - (YOFF-RT2(2,JV))
         DZ1 = ZC -       RT1(3,JV)
         DZ2 = ZC -       RT2(3,JV)
         RSQ1 = DY1*DY1 + DZ1*DZ1
         RSQ2 = DY2*DY2 + DZ2*DZ2
         VY = VY - HPI*GS(JV)*( DZ1/RSQ1 - DZ2/RSQ2)*IYSYM
         VZ = VZ - HPI*GS(JV)*(-DY1/RSQ1 + DY2/RSQ2)*IYSYM
         DO N = 1, 6
          VYU(N) = VYU(N) - HPI*GSU(JV,N)*( DZ1/RSQ1 - DZ2/RSQ2)*IYSYM
          VZU(N) = VZU(N) - HPI*GSU(JV,N)*(-DY1/RSQ1 + DY2/RSQ2)*IYSYM
         ENDDO
         IF(IZSYM.NE.0) THEN
          DY1 = YC - (YOFF-RT1(2,JV))
          DY2 = YC - (YOFF-RT2(2,JV))
          DZ1 = ZC - (ZOFF-RT1(3,JV))
          DZ2 = ZC - (ZOFF-RT2(3,JV))
          RSQ1 = DY1*DY1 + DZ1*DZ1
          RSQ2 = DY2*DY2 + DZ2*DZ2
          VY = VY + HPI*GS(JV)*( DZ1/RSQ1 - DZ2/RSQ2)*IYSYM*IZSYM
          VZ = VZ + HPI*GS(JV)*(-DY1/RSQ1 + DY2/RSQ2)*IYSYM*IZSYM
          DO N = 1, 6
           VYU(N) = VYU(N)
     &       - HPI*GSU(JV,N)*( DZ1/RSQ1 - DZ2/RSQ2)*IYSYM*IZSYM
           VZU(N) = VZU(N)
     &       - HPI*GSU(JV,N)*(-DY1/RSQ1 + DY2/RSQ2)*IYSYM*IZSYM
          ENDDO
         ENDIF
        ENDIF
  330  CONTINUE
       WRITE(*,'(A,1X,I0,4ES25.16E3)') 'TPV', JC, GS(JC), VY, VZ,
     &   DWWAKE(JC)
       WRITE(*,'(A,1X,I0,18ES25.16E3)') 'TPVU', JC,
     &   (GSU(JC,N), N = 1, 6), (VYU(N), N = 1, 6), (VZU(N), N = 1, 6)
  340 CONTINUE
      WRITE(*,'(A,4ES25.16E3)') 'TPFF', CLFF, CYFF, CDFF, SPANEF
      DO N = 1, 6
       WRITE(*,'(A,1X,I0,4ES25.16E3)') 'TPFFU', N,
     &   CLFF_U(N), CYFF_U(N), CDFF_U(N), SPANEF_U(N)
      ENDDO
      DO N = 1, NCONTROL
       WRITE(*,'(A,1X,I0,4ES25.16E3)') 'TPFFD', N,
     &   CLFF_D(N), CYFF_D(N), CDFF_D(N), SPANEF_D(N)
      ENDDO
      DO N = 1, NDESIGN
       WRITE(*,'(A,1X,I0,4ES25.16E3)') 'TPFFG', N,
     &   CLFF_G(N), CYFF_G(N), CDFF_G(N), SPANEF_G(N)
      ENDDO
C---- SFFORC's hinge moments from AERO's call (T099)
      DO L = 1, NCONTROL
       WRITE(*,'(A,1X,I0,7ES25.16E3)') 'HINGE', L, CHINGE(L),
     &   (CHINGE_U(L,N), N = 1, 6)
      ENDDO
      DO L = 1, NCONTROL
       DO N = 1, NCONTROL
        WRITE(*,'(A,2(1X,I0),ES25.16E3)') 'HINGED', L, N,
     &    CHINGE_D(L,N)
       ENDDO
      ENDDO
      DO L = 1, NCONTROL
       DO N = 1, NDESIGN
        WRITE(*,'(A,2(1X,I0),ES25.16E3)') 'HINGEG', L, N,
     &    CHINGE_G(L,N)
       ENDDO
      ENDDO
C---- SFFORC with the near-field option on (T356), last, so every row
C---- above is the default's
      IF(NBODY.GT.0) THEN
       LNFLD_WV = .TRUE.
       CALL SFFORC
       DO I = 1, NVOR
        ROW = NVOR.LE.100 .OR. MOD(I-1,K40).EQ.0 .OR. I.EQ.NVOR
        IF(ROW) WRITE(*,'(A,1X,I0,7ES25.16E3)') 'DCPN', I, DCP(I),
     &    (DCP_U(I,N), N = 1, 6)
       ENDDO
       LNFLD_WV = .FALSE.
      ENDIF
C---- AERO at a second flight state (T353), last, so every row above is
C---- the first state's. DELCON and DELDES stay as above.
      ALFA = -3.0*DTR
      BETA = 4.0*DTR
      VINF(1) =  COS(ALFA)*COS(BETA)
      VINF(2) =          -SIN(BETA)
      VINF(3) =  SIN(ALFA)*COS(BETA)
      WROT(1) = -0.07
      WROT(2) = 0.09
      WROT(3) = 0.02
      CALL GAMSUM
      CALL VELSUM
      CALL AERO
      WRITE(*,'(A,8ES25.16E3)') 'S2STATE', ALFA, BETA,
     &  VINF(1), VINF(2), VINF(3), WROT(1), WROT(2), WROT(3)
      DO J = 1, NSTRIP
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'S2STRIP', J,
     &   (CFSTRP(K,J), K = 1, 3), (CMSTRP(K,J), K = 1, 3),
     &   CLSTRP(J), CDSTRP(J), CYSTRP(J)
      ENDDO
      WRITE(*,'(A,10ES25.16E3)') 'S2TOT', (CFTOT(K), K = 1, 3),
     &  (CMTOT(K), K = 1, 3), CLTOT, CDTOT, CYTOT, CDVTOT
      DO N = 1, 6
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'S2TOTU', N,
     &   (CFTOT_U(K,N), K = 1, 3), (CMTOT_U(K,N), K = 1, 3),
     &   CLTOT_U(N), CDTOT_U(N), CYTOT_U(N)
      ENDDO
      DO I = 1, NVOR
       ROW = NVOR.LE.100 .OR. MOD(I-1,K40).EQ.0 .OR. I.EQ.NVOR
       IF(ROW) WRITE(*,'(A,1X,I0,7ES25.16E3)') 'S2DCP', I, DCP(I),
     &   (DCP_U(I,N), N = 1, 6)
      ENDDO
      DO L = 1, NCONTROL
       WRITE(*,'(A,1X,I0,7ES25.16E3)') 'S2HINGE', L, CHINGE(L),
     &   (CHINGE_U(L,N), N = 1, 6)
      ENDDO
      WRITE(*,'(A,4ES25.16E3)') 'S2TPFF', CLFF, CYFF, CDFF, SPANEF
      DO N = 1, NCONTROL
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'S2TOTD', N,
     &   (CFTOT_D(K,N), K = 1, 3), (CMTOT_D(K,N), K = 1, 3),
     &   CLTOT_D(N), CDTOT_D(N), CYTOT_D(N)
      ENDDO
      DO N = 1, NDESIGN
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'S2TOTG', N,
     &   (CFTOT_G(K,N), K = 1, 3), (CMTOT_G(K,N), K = 1, 3),
     &   CLTOT_G(N), CDTOT_G(N), CYTOT_G(N)
      ENDDO
      DO J = 1, NBODY
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'S2FBODY', J,
     &   (CFBDY(K,J), K = 1, 3), (CMBDY(K,J), K = 1, 3),
     &   CLBDY(J), CDBDY(J), CYBDY(J)
      ENDDO
      DO J = 1, NSURF
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'S2SURF', J,
     &   (CFSURF(K,J), K = 1, 3), (CMSURF(K,J), K = 1, 3),
     &   CLSURF(J), CDSURF(J), CYSURF(J)
      ENDDO
      DO J = 1, NSTRIP
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'S2SPAN', J, CNC(J),
     &   CL_LSTRP(J), CD_LSTRP(J), CMC4_LSTRP(J), CA_LSTRP(J),
     &   CN_LSTRP(J), CLT_LSTRP(J), CLA_LSTRP(J), CMLE_LSTRP(J)
      ENDDO
      DO J = 1, NSTRIP
       WRITE(*,'(A,1X,I0,ES25.16E3)') 'S2CDV', J, CDV_LSTRP(J)
      ENDDO
      DO J = 1, NSURF
       WRITE(*,'(A,1X,I0,ES25.16E3)') 'S2CDVS', J, CDVSURF(J)
      ENDDO
C---- AERO once more at the second state with a baseline drag (T830),
C---- as EXEC sets CDREF from the run case's CDo.
      CDREF = 0.02
      CALL AERO
      WRITE(*,'(A,10ES25.16E3)') 'S3TOT', (CFTOT(K), K = 1, 3),
     &  (CMTOT(K), K = 1, 3), CLTOT, CDTOT, CYTOT, CDVTOT
      DO N = 1, 6
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'S3TOTU', N,
     &   (CFTOT_U(K,N), K = 1, 3), (CMTOT_U(K,N), K = 1, 3),
     &   CLTOT_U(N), CDTOT_U(N), CYTOT_U(N)
      ENDDO
      CDREF = 0.
C---- A third flight state far from zero (T832): alpha 15 deg, beta
C---- -10 deg, larger rates; DELCON and DELDES as above, CDREF 0.
      ALFA = 15.0*DTR
      BETA = -10.0*DTR
      VINF(1) =  COS(ALFA)*COS(BETA)
      VINF(2) =          -SIN(BETA)
      VINF(3) =  SIN(ALFA)*COS(BETA)
      WROT(1) = 0.2
      WROT(2) = -0.15
      WROT(3) = 0.1
      CALL GAMSUM
      CALL VELSUM
      CALL AERO
      WRITE(*,'(A,10ES25.16E3)') 'S4TOT', (CFTOT(K), K = 1, 3),
     &  (CMTOT(K), K = 1, 3), CLTOT, CDTOT, CYTOT, CDVTOT
      DO N = 1, 6
       WRITE(*,'(A,1X,I0,9ES25.16E3)') 'S4TOTU', N,
     &   (CFTOT_U(K,N), K = 1, 3), (CMTOT_U(K,N), K = 1, 3),
     &   CLTOT_U(N), CDTOT_U(N), CYTOT_U(N)
      ENDDO
      END
