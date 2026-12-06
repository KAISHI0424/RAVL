! needs: ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f
!
! Probe for the strip lift-slope factor and polar AVL's MAKESURF sets (T243).
!
! Part 1 (the parent, before the files): MAKESURF's CHORD and CLAFC lines,
! copied, on a grid of inputs built from integers: the control point's
! fraction FC, the placed chords CHORDL and CHORDR, and the sections' CLAF
! factors CLAFL and CLAFR. CLAFC is local to MAKESURF, so this checks its
! formula; its use (CSPACER's control points) is checked with the vortices.
!   C <FC> <CHORDL> <CHORDR> <CLAFL> <CLAFR> <CHORDC> <CLAFC>
!
! Part 2: after AVL's own INPUT on every sample file and on the cdcl
! scenario files c01-c06 (tests/data/avl-quirks; c07 and c08 have no CL
! order, and AVL then reads past its arrays), run like probe strips_input
! (one process per file, after a TRY line; a file AVL stops on has no FILE
! line): every strip's CD(CL) polar CLCD(1:6) and its LVISCSTRP flag,
! YDUPLICATE images included.
!   TRY <label>/<name>
!   FILE <label>/<name> <ERROR 0/1> <NSURF> <NSTRIP>
!   SURF <n> <IMAGS> <JFRST> <NJ> <name>
!   P <j> <LVISCSTRP 0/1> <CLCD(1:6)>
! Other lines are INPUT's own messages.
      PROGRAM PSTRIPPOL
      INCLUDE 'AVL.INC'
      INTEGER NF
      PARAMETER (NF=61)
      CHARACTER*40 ENT(2,NF)
      CHARACTER*256 FNAME, LABEL, SELF, CWD, CMD
      LOGICAL ERROR
      INTEGER IERR, K, J, N, IV, I1, I2, I3, I4, I5
      INTEGER IFC(10), ICH(5), ICL(3)
      REAL FC, CHORDL, CHORDR, CLAFL, CLAFR, CHORDC, CLAFC
      DATA IFC / 0, 1, 125, 250, 333, 500, 667, 875, 999, 1000 /
      DATA ICH / 1, 250, 1000, 1700, 31000 /
      DATA ICL / 1, 1370, 1999 /
      DATA ENT /
     &  'runs', 'al.avl',
     &  'runs', 'allegro.avl',
     &  'runs', 'asond.avl',
     &  'runs', 'asondnaca.avl',
     &  'runs', 'b737.avl',
     &  'runs', 'bd.avl',
     &  'runs', 'bd2.avl',
     &  'runs', 'bdc.avl',
     &  'runs', 'btest.avl',
     &  'runs', 'btest2.avl',
     &  'runs', 'circle.avl',
     &  'runs', 'd81.avl',
     &  'runs', 'd81t.avl',
     &  'runs', 'ellip.avl',
     &  'runs', 'ellip2.avl',
     &  'runs', 'ellipg.avl',
     &  'runs', 'gap.avl',
     &  'runs', 'greff.avl',
     &  'runs', 'h.avl',
     &  'runs', 'h0.avl',
     &  'runs', 'h03.avl',
     &  'runs', 'h05.avl',
     &  'runs', 'h10.avl',
     &  'runs', 'h20.avl',
     &  'runs', 'h6.avl',
     &  'runs', 'har.avl',
     &  'runs', 'hers-gp10.avl',
     &  'runs', 'hers-zimg05.avl',
     &  'runs', 'hers-zsym05.avl',
     &  'runs', 'hers.avl',
     &  'runs', 'hershey.avl',
     &  'runs', 'longwing.avl',
     &  'runs', 'ow.avl',
     &  'runs', 'plane.avl',
     &  'runs', 'sample.avl',
     &  'runs', 'square.avl',
     &  'runs', 'sub.avl',
     &  'runs', 'supergee.avl',
     &  'runs', 'supra-big.avl',
     &  'runs', 'supra.avl',
     &  'runs', 'supra0.avl',
     &  'runs', 'suprabad.avl',
     &  'runs', 'suprad.avl',
     &  'runs', 'supraf.avl',
     &  'runs', 'sweeptest.avl',
     &  'runs', 'test.avl',
     &  'runs', 'testcdcl-section.avl',
     &  'runs', 'testcdcl_surface.avl',
     &  'runs', 'testdes.avl',
     &  'runs', 'ttest.avl',
     &  'runs', 'ttest0cam.avl',
     &  'runs', 'vanilla.avl',
     &  'runs', 'vanilla2.avl',
     &  'runs', 'w.avl',
     &  'runs', 'wing.avl',
     &  'cdcl', 'c01_surface_orders.avl',
     &  'cdcl', 'c02_section_orders.avl',
     &  'cdcl', 'c03_ties_surface.avl',
     &  'cdcl', 'c04_ties_section.avl',
     &  'cdcl', 'c05_extremes.avl',
     &  'cdcl', 'c06_no_polar_warning.avl' /
C
      IF(COMMAND_ARGUMENT_COUNT().EQ.0) THEN
C----- parent: the CLAFC grid, then this program once per file
       CALL GET_COMMAND_ARGUMENT(0, SELF)
       IF(SELF(1:1).NE.'/') THEN
        CALL GETCWD(CWD)
        SELF = TRIM(CWD) // '/' // TRIM(SELF)
       ENDIF
       WRITE(*,'(A)') '# MAKESURF strip CLAFC and CLCD of AVL 3.52 '//
     &   '(probe strip_polar, T243)'
C----- CHORD(NSTRIP) as scratch, in the array
       NSTRIP = 1
       DO I1 = 1, 10
       DO I2 = 1, 5
       DO I3 = 1, 5
       DO I4 = 1, 3
       DO I5 = 1, 3
        FC = REAL(IFC(I1))/REAL(1000)
        CHORDL = REAL(ICH(I2))/REAL(1000)
        CHORDR = REAL(ICH(I3))/REAL(1000)
        CLAFL = REAL(ICL(I4))/REAL(1000)
        CLAFR = REAL(ICL(I5))/REAL(1000)
C---- BEGIN copied from amake.f
          CHORD(NSTRIP)  = (1.0-FC)*CHORDL    + FC*CHORDR
C---- END copied from amake.f
        CHORDC = CHORD(NSTRIP)
C---- BEGIN copied from amake.f
          CLAFC =  (1.-FC)*(CHORDL/CHORDC)*CLAFL
     &           +     FC *(CHORDR/CHORDC)*CLAFR
C---- END copied from amake.f
        WRITE(*,'(A,7ES25.16E3)') 'C', FC, CHORDL, CHORDR,
     &    CLAFL, CLAFR, CHORDC, CLAFC
       ENDDO
       ENDDO
       ENDDO
       ENDDO
       ENDDO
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
      WRITE(*,'(A,1X,A,A,A,1X,I1,1X,I0,1X,I0)')
     &  'FILE', TRIM(LABEL), '/', TRIM(FNAME), IERR, NSURF, NSTRIP
      IF(.NOT.ERROR) THEN
       DO N = 1, NSURF
        WRITE(*,'(A,1X,I0,1X,I0,1X,I0,1X,I0,1X,A)') 'SURF', N,
     &    IMAGS(N), JFRST(N), NJ(N), TRIM(STITLE(N))
       ENDDO
       DO J = 1, NSTRIP
        IV = 0
        IF(LVISCSTRP(J)) IV = 1
        WRITE(*,'(A,1X,I0,1X,I1,6ES25.16E3)') 'P', J, IV,
     &    CLCD(1,J), CLCD(2,J), CLCD(3,J), CLCD(4,J), CLCD(5,J),
     &    CLCD(6,J)
       ENDDO
      ENDIF
      FLUSH(6)
      END
