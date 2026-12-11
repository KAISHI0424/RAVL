! needs: 
!
! Probe for TRMSET's steady pitch rate (looping) flight setup (AVL's C2
! command, atrim.f; T095): from a run case's CL, turn radius, load factor,
! velocity, density, gravity and mass, the radius, CL, load factor or
! velocity it sets, the elevation, and the CL and pitch-rate constraints
! it imposes.
!
! TRMSET is an interactive menu (it asks for commands with ASKC after the
! setup), so its setup part, from label 100 to the end of the KTRIM = 2
! loop, is copied verbatim from atrim.f between the BEGIN and END markers
! (a Rust test checks it still matches the pinned source).
!
! Output per state K (60 states: radius 0, 120.5 and -5, load factor 0
! and 2.5, CL 0, 0.5 and 1.25, velocity 0 and 42, mass 0, -2 and 1250):
!   STATE <K> <UNITL> <SREF> <CREF> <BREF> <RHO0> <GEE0> <RMASS0>
!   IN <K> <IP> <value>        PARVAL before, for every IP with a nonzero value
!   ICON0 <K> <IV> <IC>        ICON before, for IV = 1..NVTOT
!   CONVAL0 <K> <IC> <value>   CONVAL before, for IC = 1..NCTOT
!   (TRMSET's own messages, as AVL prints them)
!   ICON <K> <IV> <IC>         for IV = 1..NVTOT
!   CONVAL <K> <IC> <value>    for IC = 1..NCTOT
!   PARVAL <K> <IP> <value>    for IP = 1..NPTOT
!   ITRIM <K> <value>
! Values are ES25.16E3.
      PROGRAM TRMSETC2
      INCLUDE 'AVL.INC'
      INTEGER K, IP, IV, IC, IRD, JF, IL, IM, IU, NCON
      REAL RADS(3), FACS(2), CLS(3), VELS(2), MASSES(3), UNITS(2)
      DATA RADS   / 0.0, 120.5, -5.0 /
      DATA FACS   / 0.0, 2.5 /
      DATA CLS    / 0.0, 0.5, 1.25 /
      DATA VELS   / 0.0, 42.0 /
      DATA MASSES / 0.0, -2.0, 1250.0 /
      DATA UNITS  / 1.0, 0.0254 /
C
      PI  = 4.0*ATAN(1.0)
      DTR = PI/180.0
      NCON  = 2
      NVTOT = IVTOT + NCON
      NCTOT = ICTOT + NCON
      NPTOT = IPTOT
C
      K = 0
      DO IRD = 1, 3
       DO JF = 1, 2
        DO IL = 1, 3
         DO IM = 1, 3
          K = K + 1
          IU = 1 + MOD(K,2)
          CALL ONE(K, RADS(IRD), FACS(JF), CLS(IL), VELS(1+MOD(K/2,2)),
     &             MASSES(IM), UNITS(IU), MOD(K,4).EQ.0)
         ENDDO
        ENDDO
       ENDDO
      ENDDO
C---- zero density and gravity (the defaults RHO0, GEE0 come in), and a
C---- CL constraint that sets the trim CL
      DO IRD = 1, 3
       DO JF = 1, 2
        K = K + 1
        CALL ONE(K, RADS(IRD), FACS(JF), 0.0, 0.0, 3.5, 1.0, .TRUE.)
       ENDDO
      ENDDO
      WRITE(*,'(A,I4)') 'STATES', K
      END

      SUBROUTINE ONE(K, RAD, FAC, CL, VEE, RMASS, UNL, CLCON)
      INCLUDE 'AVL.INC'
      INTEGER K, IP, IV, IC
      REAL RAD, FAC, CL, VEE, RMASS, UNL
      LOGICAL CLCON
C
      UNITL = UNL
      SREF = 1.75
      CREF = 0.375
      BREF = 5.25
      RHO0 = 1.225
      GEE0 = 9.81
      RMASS0 = 0.875
      DO IP = 1, IPTOT
        PARVAL(IP,1) = 0.0
      ENDDO
      DO IC = 1, NCTOT
        CONVAL(IC,1) = 0.0
      ENDDO
      DO IV = 1, IVTOT
        ICON(IV,1) = IV
      ENDDO
      DO IV = IVTOT+1, NVTOT
        ICON(IV,1) = ICTOT + IV - IVTOT
      ENDDO
      ITRIM(1) = 0
      PARVAL(IPPHI,1) = 30.0
      PARVAL(IPCL ,1) = CL
      PARVAL(IPVEE,1) = VEE
      PARVAL(IPMASS,1) = RMASS
      PARVAL(IPCD0,1) = 0.0125
      PARVAL(IPTHE,1) = 7.5
      PARVAL(IPRAD,1) = RAD
      PARVAL(IPFAC,1) = FAC
      PARVAL(IPXCG,1) = 0.25
      IF(MOD(K,3).NE.0 .AND. .NOT.CLCON) THEN
        PARVAL(IPRHO,1) = 1.0 + 0.125*MOD(K,5)
        PARVAL(IPGEE,1) = 9.75 - 0.5*MOD(K,3)
      ENDIF
      IF(CLCON) THEN
        ICON(IVALFA,1) = ICCL
        CONVAL(ICCL,1) = 0.625 + 0.0625*MOD(K,4)
      ENDIF
C
      WRITE(*,'(A,I4,7ES25.16E3)') 'STATE', K, UNITL, SREF, CREF,
     &      BREF, RHO0, GEE0, RMASS0
      DO IP = 1, IPTOT
        IF(PARVAL(IP,1) .NE. 0.0)
     &    WRITE(*,'(A,2I4,ES25.16E3)') 'IN', K, IP, PARVAL(IP,1)
      ENDDO
      DO IV = 1, NVTOT
        WRITE(*,'(A,3I4)') 'ICON0', K, IV, ICON(IV,1)
      ENDDO
      DO IC = 1, NCTOT
        WRITE(*,'(A,2I4,ES25.16E3)') 'CONVAL0', K, IC, CONVAL(IC,1)
      ENDDO
      CALL TRM1(1)
      DO IV = 1, NVTOT
        WRITE(*,'(A,3I4)') 'ICON', K, IV, ICON(IV,1)
      ENDDO
      DO IC = 1, NCTOT
        WRITE(*,'(A,2I4,ES25.16E3)') 'CONVAL', K, IC, CONVAL(IC,1)
      ENDDO
      DO IP = 1, IPTOT
        WRITE(*,'(A,2I4,ES25.16E3)') 'PARVAL', K, IP, PARVAL(IP,1)
      ENDDO
      WRITE(*,'(A,2I4)') 'ITRIM', K, ITRIM(1)
      END

      SUBROUTINE TRM1(IR)
      INCLUDE 'AVL.INC'
      KTRIM = 2
C---- BEGIN copied from atrim.f
 100  CONTINUE
C
      IF(KTRIM.EQ.1 .OR.
     &   KTRIM.EQ.2      ) THEN
       IF(PARVAL(IPCL,IR) .EQ. 0.0) THEN
C------ current case has CL=0 ... set it using CL constraint, if it's present
        DO IV = 1, NVTOT
          IF(ICON(IV,IR) .EQ. ICCL) THEN
           WRITE(*,*)
           WRITE(*,*)'       Setting trim CL from current CL constraint'
           PARVAL(IPCL,IR) = CONVAL(ICCL,IR)
           GO TO 101
          ENDIF
        ENDDO
       ENDIF
 101   CONTINUE
      ENDIF
C
      WRITE(*,*)
C
C---- tag this run case with trim type (not converged yet)
      ITRIM(IR) = -KTRIM
C
      IF(PARVAL(IPRHO,IR) .LE. 0.0) PARVAL(IPRHO,IR)  = RHO0
      IF(PARVAL(IPGEE,IR) .LE. 0.0) PARVAL(IPGEE,IR)  = GEE0
      IF(PARVAL(IPMASS,IR).LE. 0.0) PARVAL(IPMASS,IR) = RMASS0
C
      IR1 = IR
      IR2 = IR
C
C----------------------------------------------------------------
C---- jump back here to calculate stuff depending on case
 5    CONTINUE
C
      CREFD = CREF*UNITL
      BREFD = BREF*UNITL
      SREFD = SREF*UNITL**2
C
C- - - - - - - - - - - - - - - - - - - - - - - - 
 7500 FORMAT('     .. setting new ', A,' for run case', I3)
C
      IF    (KTRIM.EQ.1) THEN
C------ Level or banked horizontal flight:    recalculate V or CL, Radius
C
        DO 7 JR = IR1, IR2
          PHI = PARVAL(IPPHI,JR)
          THE = PARVAL(IPTHE,JR)
          CL  = PARVAL(IPCL ,JR)
          CD0 = PARVAL(IPCD0,JR)
          VEE = PARVAL(IPVEE,JR)
          RAD = PARVAL(IPRAD,JR)
          RHO = PARVAL(IPRHO,JR)
          GEE = PARVAL(IPGEE,JR)
          FAC = PARVAL(IPFAC,JR)
          RMASS = PARVAL(IPMASS,JR)
C
          SINP = SIN(PHI*DTR)
          COSP = COS(PHI*DTR)
C
C-------- set velocity ?
          IF(VEE .LE. 0.0 .AND.
     &       CL  .GT. 0.0       ) THEN
           VEE = SQRT( 2.0*RMASS*GEE / (RHO*SREFD*CL*COSP) )
           PARVAL(IPVEE,JR) = VEE
           WRITE(*,7500) 'velocity', JR
          ENDIF
C
C-------- set CL ?
          IF(CL  .LE. 0.0 .AND.
     &       VEE .GT. 0.0       ) THEN
           CL  = 2.0*RMASS*GEE / (RHO*SREFD*VEE**2*COSP)
           PARVAL(IPCL,JR) = CL
           WRITE(*,7500) 'CL', JR
          ENDIF
C
          IF(SINP .EQ. 0.0) THEN
           RAD = 0.
          ELSE
           RAD = VEE**2 * COSP / (GEE * SINP)
          ENDIF
          PARVAL(IPRAD,JR) = RAD
          WRITE(*,7500) 'turn radius', JR
C
          FAC = 1.0/COSP
          PARVAL(IPFAC,JR) = FAC
          WRITE(*,7500) 'load factor', JR
C
          THE = 0.
          PARVAL(IPTHE,JR) = THE
cc        WRITE(*,7500) 'elevation', JR
C
C-------- set up CL and rotation rate constraints
          IF(RAD .GT. 0.0) THEN
           WHX = 0.
           WHY = SINP * CREFD/(2.0*RAD)
           WHZ = COSP * BREFD/(2.0*RAD)
          ELSE
           WHX = 0.
           WHY = 0.
           WHZ = 0.
          ENDIF
C
          CONVAL(ICCL  ,JR) = CL 
          CONVAL(ICROTX,JR) = WHX
          CONVAL(ICROTY,JR) = WHY
          CONVAL(ICROTZ,JR) = WHZ
C 
          ICON(IVALFA,JR) = ICCL
          ICON(IVROTX,JR) = ICROTX
          ICON(IVROTY,JR) = ICROTY
          ICON(IVROTZ,JR) = ICROTZ
 7      CONTINUE
C
C- - - - - - - - - - - - - - - - - - - - - - - - 
      ELSEIF(KTRIM.EQ.2) THEN
C------ Steady pitch rate (looping flight
C
        DO 8 JR = IR1, IR2
          PHI = PARVAL(IPPHI,JR)
          THE = PARVAL(IPTHE,JR)
          CL  = PARVAL(IPCL ,JR)
          CD0 = PARVAL(IPCD0,JR)
          VEE = PARVAL(IPVEE,JR)
          RAD = PARVAL(IPRAD,JR)
          RHO = PARVAL(IPRHO,JR)
          GEE = PARVAL(IPGEE,JR)
          FAC = PARVAL(IPFAC,JR)
          RMASS = PARVAL(IPMASS,JR)
C
          SINP = SIN(PHI*DTR)
          COSP = COS(PHI*DTR)
C
C-------- set radius ?
          IF(RAD .EQ. 0.0 .AND.
     &       CL  .GT. 0.0      ) THEN
           RAD = RMASS / (0.5*RHO * SREFD * CL)
           PARVAL(IPRAD,JR) = RAD
           WRITE(*,7500) 'turn radius', JR
          ENDIF
C
C-------- set CL ?
          IF(RAD .GT. 0.0 .AND.
     &       CL  .EQ. 0.0      ) THEN
           CL = RMASS / (0.5*RHO * SREFD * RAD)
           PARVAL(IPCL,JR) = CL
           WRITE(*,7500) 'CL', JR
          ENDIF
C
C-------- set load factor ?
          IF(FAC .EQ. 0.0 .AND.
     &       CL  .GT. 0.0 .AND. 
     &       VEE .GT. 0.0 .AND. 
     &       GEE .GT. 0.0      ) THEN
           FAC = 0.5*RHO*VEE**2 * SREFD * CL / (RMASS*GEE)
           PARVAL(IPFAC,JR) = FAC
           WRITE(*,7500) 'load factor', JR
          ENDIF
C
C-------- set velocity ?
          IF(FAC .GT. 0.0 .AND.
     &       CL  .GT. 0.0 .AND. 
     &       VEE .EQ. 0.0 .AND. 
     &       GEE .GT. 0.0      ) THEN
           VEE = SQRT( FAC * RMASS*GEE / (0.5*RHO*SREFD*CL) )
           PARVAL(IPVEE,JR) = VEE
           WRITE(*,7500) 'velocity', JR
          ENDIF
C
          THE = 0.
          PARVAL(IPTHE,JR) = THE
cc        WRITE(*,7500) 'elevation', JR
C
C-------- set up CL and rotation rate constraints
          IF(RAD .GT. 0.0) THEN
           WHX = 0.
           WHY = CREFD/(2.0*RAD)
           WHZ = 0.
          ELSE
           WHX = 0.
           WHY = 0.
           WHZ = 0.
          ENDIF
C
          CONVAL(ICCL  ,JR) = CL 
          CONVAL(ICROTX,JR) = WHX
          CONVAL(ICROTY,JR) = WHY
          CONVAL(ICROTZ,JR) = WHZ
C 
          ICON(IVALFA,JR) = ICCL
          ICON(IVROTX,JR) = ICROTX
          ICON(IVROTY,JR) = ICROTY
          ICON(IVROTZ,JR) = ICROTZ
 8      CONTINUE
C---- END copied from atrim.f
      ENDIF
      END
