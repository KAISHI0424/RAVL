! needs: ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f
!
! Probe for the vortices AVL's MAKESURF builds (T244), after AVL's own INPUT
! on the files of probe strips_input (every sample file and the kcmax,
! nspan-surface, nspan-sum and strips500 scenario files it covers) and the
! afile scenario files AVL loads (T245: airfoil files, found or not), run the
! same way: one process per file, after a TRY line; a file AVL stops on has
! no FILE line. For each surface, its number, image flag (IMAGS), first
! strip, strip count, first vortex (IFRST) and chordwise count (NK); for each
! strip printed (all of a file with up to 40 strips, else its first and last
! 3 and every 13th), its first vortex (IJFRST) and vortex count (NVSTRP), and
! for each of its vortices printed (all of a strip with up to 6, else its
! first and last 2 and every 5th), the bound leg's ends and middle
! (RV1, RV2, RV), the control point (RC), the source point (RS), DXV,
! CHORDV and the camber slopes at the control point and the vortex
! (SLOPEC, SLOPEV; T245).
!
! Output per file:
!   TRY <label>/<name>
!   FILE <label>/<name> <ERROR 0/1> <NSURF> <NSTRIP> <NVOR>
!   SURF <n> <IMAGS> <JFRST> <NJ> <IFRST> <NK> <name>
!   S <j> <IJFRST> <NVSTRP>
!   V <i> <RV1(1:3)> <RV2(1:3)> <RV(1:3)> <RC(1:3)> <RS(1:3)>
!   W <i> <DXV> <CHORDV> <SLOPEC> <SLOPEV>
! Other lines are INPUT's own messages.
      PROGRAM PVORTEX
      INCLUDE 'AVL.INC'
      INTEGER NF
      PARAMETER (NF=108)
      CHARACTER*40 ENT(2,NF)
      CHARACTER*256 FNAME, LABEL, SELF, CWD, CMD
      LOGICAL ERROR
      INTEGER IERR, K, J, N, I, IV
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
     &  'kcmax', 's01_nchord50.avl',
     &  'kcmax', 's02_nchord51.avl',
     &  'kcmax', 's03_nchord80.avl',
     &  'kcmax', 's04_nspan500.avl',
     &  'kcmax', 's05_nspan501.avl',
     &  'kcmax', 's07_ydup.avl',
     &  'kcmax', 's09_nchord_rounding.avl',
     &  'nspan-surface', 'u_ns1_sec2.avl',
     &  'nspan-surface', 'u_ns1_sec3.avl',
     &  'nspan-surface', 'u_ns1_sec5.avl',
     &  'nspan-surface', 'u_ns2_sec2.avl',
     &  'nspan-surface', 'u_ns2_sec3.avl',
     &  'nspan-surface', 'u_ns2_sec5.avl',
     &  'nspan-surface', 'u_ns4_sec2.avl',
     &  'nspan-surface', 'u_ns4_sec3.avl',
     &  'nspan-surface', 'u_ns4_sec5.avl',
     &  'nspan-surface', 'u_nsm3_sec2.avl',
     &  'nspan-surface', 'u_nsm3_sec3.avl',
     &  'nspan-surface', 'u_nsm3_sec5.avl',
     &  'nspan-surface', 'u_second_surface.avl',
     &  'nspan-surface', 'u_ydup_ns4_sec5.avl',
     &  'nspan-sum', 'n01_sum500.avl',
     &  'nspan-sum', 'n02_sum501.avl',
     &  'nspan-sum', 'n03_sum600.avl',
     &  'nspan-sum', 'n04_ydup.avl',
     &  'nspan-sum', 'n05_surface_nspan.avl',
     &  'nspan-sum', 'n06_surface_nspan_zero.avl',
     &  'nspan-sum', 'n07_last_section.avl',
     &  'nspan-sum', 'n08_then_bad_body.avl',
     &  'nspan-sum', 'n09_second_surface.avl',
     &  'nspan-sum', 'n10_kcmax_then_stop.avl',
     &  'strips500', 's0_500.avl',
     &  'strips500', 's1_499.avl',
     &  'strips500', 's250_250.avl',
     &  'strips500', 's499_1.avl',
     &  'strips500', 's500_0.avl',
     &  'strips500', 'u499_sec3.avl',
     &  'strips500', 'u500_scaled.avl',
     &  'strips500', 'u500_sec3.avl',
     &  'strips500', 'u500_sec3_cos.avl',
     &  'strips500', 'u500_sec5_dihedral.avl',
     &  'strips500', 'u501_sec3.avl',
     &  'afile', 'a01_good.avl',
     &  'afile', 'a02_missing.avl',
     &  'afile', 'a05_two_points.avl',
     &  'afile', 'a06_three_points.avl',
     &  'afile', 'a07_read_error.avl',
     &  'afile', 'a09_plain_two.avl',
     &  'afile', 'a10_missing_then_good.avl',
     &  'afile', 'a11_good_then_missing.avl',
     &  'afile', 'a12_sep999.avl',
     &  'afile', 'a13_domain_only.avl',
     &  'afile', 'a14_two_markers.avl' /
C
      IF(COMMAND_ARGUMENT_COUNT().EQ.0) THEN
C----- parent: run this program once per file
       CALL GET_COMMAND_ARGUMENT(0, SELF)
       IF(SELF(1:1).NE.'/') THEN
        CALL GETCWD(CWD)
        SELF = TRIM(CWD) // '/' // TRIM(SELF)
       ENDIF
       WRITE(*,'(A)') '# MAKESURF vortices of AVL 3.52 after its own '//
     &   'INPUT, one process per file (probe vortex_input, T244)'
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
       DO N = 1, NSURF
        WRITE(*,'(A,6(1X,I0),1X,A)') 'SURF', N,
     &    IMAGS(N), JFRST(N), NJ(N), IFRST(N), NK(N), TRIM(STITLE(N))
       ENDDO
       DO J = 1, NSTRIP
        IF(NSTRIP.GT.40 .AND. J.GT.3 .AND. J.LE.NSTRIP-3
     &     .AND. MOD(J,13).NE.0) CYCLE
        WRITE(*,'(A,3(1X,I0))') 'S', J, IJFRST(J), NVSTRP(J)
        DO IV = 1, NVSTRP(J)
         IF(NVSTRP(J).GT.6 .AND. IV.GT.2 .AND. IV.LE.NVSTRP(J)-2
     &      .AND. MOD(IV,5).NE.0) CYCLE
         I = IJFRST(J) + IV - 1
         WRITE(*,'(A,1X,I0,15ES25.16E3)') 'V', I,
     &     RV1(1,I), RV1(2,I), RV1(3,I), RV2(1,I), RV2(2,I), RV2(3,I),
     &     RV(1,I), RV(2,I), RV(3,I), RC(1,I), RC(2,I), RC(3,I),
     &     RS(1,I), RS(2,I), RS(3,I)
         WRITE(*,'(A,1X,I0,4ES25.16E3)') 'W', I, DXV(I), CHORDV(I),
     &     SLOPEC(I), SLOPEV(I)
        ENDDO
       ENDDO
      ENDIF
      FLUSH(6)
      END
