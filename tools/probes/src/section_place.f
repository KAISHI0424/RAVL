! needs:
!
! Probe for how AVL's MAKESURF places a section interval (T037): SCALE,
! TRANSLATE and ANGLE applied to the leading edges, chords and incidences
! of two neighbouring sections. The lines between the BEGIN and END markers
! are copied verbatim from amake.f lines 273-298 (they sit inline in
! MAKESURF); a Rust test checks that they still match the pinned source.
! AINCS is the section's Ainc times DTR (ainput.f line 596) and ADDINC the
! ANGLE value times DTR (ainput.f line 506), with DTR = PI/180 and
! PI = 4*ATAN(1) as in avl.f.
!
! Inputs are built from integers: leading edges, chords and angles from a
! fixed pattern, scales from a list with 0, 1, negative, tiny and large
! values, angles from a list with 0, +-90, 180, 360 and large values.
!
! Output rows, one per case:
!   CASE <k> <XYZSCAL(1:3)> <XYZTRAN(1:3)> <ANGLE deg> <XYZLES(1:3,1)>
!        <XYZLES(1:3,2)> <CHORDS(1:2)> <Ainc deg (1:2)>
!   OUT <k> <XYZLEL(1:3)> <XYZLER(1:3)> <WIDTH> <CHORDL> <CHORDR>
!       <AINCL> <AINCR> <CHSINL> <CHSINR> <CHCOSL> <CHCOSR>
      PROGRAM PSPLACE
      REAL XYZSCAL(3), XYZTRAN(3), XYZLES(3,2), CHORDS(2), AINCS(2)
      REAL XYZLEL(3), XYZLER(3), ADDINC, ANGDEG, ADEG(2)
      REAL SLIST(9), ALIST(10)
      INTEGER ISLIST(9), IALIST(10)
      DATA ISLIST / 1000, 0, -1000, 2500, 1, 1000000, -370, 999, 3 /
      DATA IALIST / 0, 90000, -90000, 180000, 360000, 12500, -3750,
     &              10000000, 1, -45000 /
      PI = 4.0*ATAN(1.0)
      DTR = PI/180.0
      DO K = 1, 9
        SLIST(K) = REAL(ISLIST(K))/REAL(1000)
      ENDDO
      DO K = 1, 10
        ALIST(K) = REAL(IALIST(K))/REAL(1000)
      ENDDO
      WRITE(*,'(A)') '# MAKESURF section placement of AVL 3.52 '//
     &  'amake.f lines 273-298 (probe section_place, T037)'
      WRITE(*,'(A,ES25.16E3)') 'DTR', DTR
      ISEC = 1
      DO K = 1, 600
        XYZSCAL(1) = SLIST(MOD(K-1,9)+1)
        XYZSCAL(2) = SLIST(MOD(K/9+K,9)+1)
        XYZSCAL(3) = SLIST(MOD(K/81+2*K,9)+1)
        IF(MOD(K,7).EQ.0) THEN
          XYZSCAL(1) = 1.0
          XYZSCAL(2) = 1.0
          XYZSCAL(3) = 1.0
        ENDIF
        XYZTRAN(1) = REAL(MOD(K*37,2001)-1000)/REAL(100)
        XYZTRAN(2) = REAL(MOD(K*53,1601)-800)/REAL(1000)
        XYZTRAN(3) = REAL(MOD(K*71,301)-150)/REAL(10)
        IF(MOD(K,5).EQ.0) THEN
          XYZTRAN(1) = 0.0
          XYZTRAN(2) = 0.0
          XYZTRAN(3) = 0.0
        ENDIF
        ANGDEG = ALIST(MOD(K*3,10)+1)
        ADDINC = ANGDEG*DTR
        XYZLES(1,1) = REAL(MOD(K*13,801)-400)/REAL(100)
        XYZLES(2,1) = REAL(MOD(K*17,1001))/REAL(100)
        XYZLES(3,1) = REAL(MOD(K*19,201)-100)/REAL(100)
        XYZLES(1,2) = XYZLES(1,1) + REAL(MOD(K*23,301)-50)/REAL(100)
        XYZLES(2,2) = XYZLES(2,1) + REAL(MOD(K*29,1201))/REAL(100)
        XYZLES(3,2) = XYZLES(3,1) + REAL(MOD(K*31,401)-200)/REAL(100)
        IF(MOD(K,11).EQ.0) THEN
C-------- two sections at the same point (zero width)
          XYZLES(1,2) = XYZLES(1,1)
          XYZLES(2,2) = XYZLES(2,1)
          XYZLES(3,2) = XYZLES(3,1)
        ENDIF
        CHORDS(1) = REAL(MOD(K*41,5001))/REAL(1000)
        CHORDS(2) = REAL(MOD(K*43,5001)-1000)/REAL(1000)
        ADEG(1) = ALIST(MOD(K,10)+1)
        ADEG(2) = REAL(MOD(K*47,7201)-3600)/REAL(100)
        AINCS(1) = ADEG(1)*DTR
        AINCS(2) = ADEG(2)*DTR
        CALL PLACE(XYZSCAL,XYZTRAN,ADDINC,XYZLES,CHORDS,AINCS,ISEC,
     &             XYZLEL,XYZLER,WIDTH,CHORDL,CHORDR,AINCL,AINCR,
     &             CHSINL,CHSINR,CHCOSL,CHCOSR)
        WRITE(*,'(A,1X,I0,16ES25.16E3)') 'CASE', K,
     &    XYZSCAL(1), XYZSCAL(2), XYZSCAL(3),
     &    XYZTRAN(1), XYZTRAN(2), XYZTRAN(3), ANGDEG,
     &    XYZLES(1,1), XYZLES(2,1), XYZLES(3,1),
     &    XYZLES(1,2), XYZLES(2,2), XYZLES(3,2),
     &    CHORDS(1), CHORDS(2), ADEG(1)
        WRITE(*,'(A,1X,I0,ES25.16E3)') 'CASE2', K, ADEG(2)
        WRITE(*,'(A,1X,I0,15ES25.16E3)') 'OUT', K,
     &    XYZLEL(1), XYZLEL(2), XYZLEL(3),
     &    XYZLER(1), XYZLER(2), XYZLER(3), WIDTH, CHORDL, CHORDR,
     &    AINCL, AINCR, CHSINL, CHSINR, CHCOSL, CHCOSR
      ENDDO
      END

      SUBROUTINE PLACE(XYZSCAL,XYZTRAN,ADDINC,XYZLES,CHORDS,AINCS,ISEC,
     &                 XYZLEL,XYZLER,WIDTH,CHORDL,CHORDR,AINCL,AINCR,
     &                 CHSINL,CHSINR,CHCOSL,CHCOSR)
      REAL XYZSCAL(3), XYZTRAN(3), XYZLES(3,*), CHORDS(*), AINCS(*)
      REAL XYZLEL(3), XYZLER(3), CLAF(2)
      CLAF(1) = 1.0
      CLAF(2) = 1.0
C---- BEGIN copied from amake.f
        XYZLEL(1) = XYZSCAL(1)*XYZLES(1,ISEC)    + XYZTRAN(1)
        XYZLEL(2) = XYZSCAL(2)*XYZLES(2,ISEC)    + XYZTRAN(2)
        XYZLEL(3) = XYZSCAL(3)*XYZLES(3,ISEC)    + XYZTRAN(3)
        XYZLER(1) = XYZSCAL(1)*XYZLES(1,ISEC+1)  + XYZTRAN(1)
        XYZLER(2) = XYZSCAL(2)*XYZLES(2,ISEC+1)  + XYZTRAN(2)
        XYZLER(3) = XYZSCAL(3)*XYZLES(3,ISEC+1)  + XYZTRAN(3)
C
        WIDTH = SQRT(  (XYZLER(2)-XYZLEL(2))**2
     &               + (XYZLER(3)-XYZLEL(3))**2 )
C
        CHORDL = XYZSCAL(1)*CHORDS(ISEC)
        CHORDR = XYZSCAL(1)*CHORDS(ISEC+1)
C
        CLAFL = CLAF(ISEC)
        CLAFR = CLAF(ISEC+1)
C
C------ removed CLAF influence on zero-lift angle  (MD  21 Mar 08)
        AINCL = AINCS(ISEC)   + ADDINC
        AINCR = AINCS(ISEC+1) + ADDINC
cc      AINCL = AINCS(ISEC)   + ADDINC - 4.0*DTR*(CLAFL-1.0)
cc      AINCR = AINCS(ISEC+1) + ADDINC - 4.0*DTR*(CLAFR-1.0)
C
        CHSINL = CHORDL*SIN(AINCL)
        CHSINR = CHORDR*SIN(AINCR)
        CHCOSL = CHORDL*COS(AINCL)
        CHCOSR = CHORDR*COS(AINCR)
C---- END copied from amake.f
      END
