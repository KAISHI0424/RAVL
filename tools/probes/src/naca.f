! needs: sgutil.f
!
! Probe for AVL's NACA 4-digit section (ainput.f, keyword NACA): camber
! slope, thickness and the lower/upper surface points at NASEC stations
! between XFMIN and XFMAX, then NRMLIZ of the stations (T034).
!
! The NACA code sits inline in AVL's INPUT routine (its arrays are local
! there), so the block between the BEGIN and END markers below is copied
! verbatim from ainput.f lines 676-720; a Rust test checks that it still
! matches the pinned source.
!
! Output rows, per section: 1 IDES XFMIN XFMAX NASEC, then one row per
! station I: 2 I XASEC SASEC TASEC XLASEC XUASEC ZLASEC ZUASEC
      PROGRAM PNACA
      PARAMETER (NWRK=1, IBX=300)
      INTEGER NASEC(NWRK)
      REAL XASEC(IBX,NWRK), SASEC(IBX,NWRK), TASEC(IBX,NWRK)
      REAL XLASEC(IBX,NWRK), ZLASEC(IBX,NWRK)
      REAL XUASEC(IBX,NWRK), ZUASEC(IBX,NWRK)
      INTEGER IDS(14)
      REAL RNG(2,5)
      DATA IDS / 12, 2412, 4412, 6409, 2012, 1, 9999, 4415, 23, 8,
     &           5310, 9020, 1408, 7799 /
      DATA RNG / 0.0, 1.0,  0.1, 0.9,  0.0, 0.5,  0.25, 1.0,
     &           0.3, 0.3001 /
C
      WRITE(*,'(A)') '# NACA 4-digit section from AVL 3.52 ainput.f'
      WRITE(*,'(A)') '# 1 IDES XFMIN XFMAX NASEC; '//
     &  '2 I XASEC SASEC TASEC XLASEC XUASEC ZLASEC ZUASEC'
      ISEC = 1
      DO K = 1, 14
        DO J = 1, 5
          IDES = IDS(K)
          XFMIN = RNG(1,J)
          XFMAX = RNG(2,J)
C---- BEGIN copied from ainput.f
C------ parse designator and set camber coordinates
        ICAM = IDES/1000
        IPOS = (IDES-1000*ICAM)/100
        ITHK =  IDES-1000*ICAM-100*IPOS
        C = FLOAT(ICAM) / 100.0
        P = FLOAT(IPOS) / 10.0
        T = FLOAT(ITHK) / 100.0
C
        NASEC(ISEC) = MIN( 50 , IBX )
        DO I = 1, NASEC(ISEC)
          XF = XFMIN + (XFMAX-XFMIN)*FLOAT(I-1)/FLOAT(NASEC(ISEC)-1)
          IF(XF .LT. P) THEN
           SLP = C * 2.0*(P - XF) / P**2
          ELSEIF(XF .GT. P) THEN
           SLP = C * 2.0*(P - XF) / (1.0-P)**2
          ELSE
           SLP = 0
          ENDIF
          THK = (0.29690*SQRT(XF)
     &          - 0.12600*XF
     &          - 0.35160*XF**2
     &          + 0.28430*XF**3
     &          - 0.10150*XF**4) * T * 10.0
C
          XASEC(I,ISEC) = XF
          SASEC(I,ISEC) = SLP
          TASEC(I,ISEC) = THK
cc#ifdef USE_CPOML
c...      lower/upper coordinates (for oml)
          IF(XF .LT. P) THEN
            ZF = C * (2*P*XF - 1)*XF / P**2
          ELSEIF(XF .GT. P) THEN
            ZF = C * ((1 - 2*P) + (2*P - XF)*XF) / (1-P)**2
          ELSE
            ZF = 0
          ENDIF
          TH = ATAN(SLP)
          XLASEC(I,ISEC) = XF + 0.5*THK*SIN(TH)
          XUASEC(I,ISEC) = XF - 0.5*THK*SIN(TH)
          ZLASEC(I,ISEC) = ZF - 0.5*THK*COS(TH)
          ZUASEC(I,ISEC) = ZF + 0.5*THK*COS(TH)
cc#endif
        ENDDO

        CALL NRMLIZ(NASEC(ISEC),XASEC(1,ISEC))
C---- END copied from ainput.f
          WRITE(*,'(I2,1X,I0,2ES25.16E3,1X,I0)') 1, IDES, XFMIN, XFMAX,
     &      NASEC(ISEC)
          DO I = 1, NASEC(ISEC)
            WRITE(*,'(I2,1X,I0,7ES25.16E3)') 2, I, XASEC(I,ISEC),
     &        SASEC(I,ISEC), TASEC(I,ISEC), XLASEC(I,ISEC),
     &        XUASEC(I,ISEC), ZLASEC(I,ISEC), ZUASEC(I,ISEC)
          ENDDO
        ENDDO
      ENDDO
      END
