! needs: ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f
!
! Probe for the strips AVL's MAKESURF builds (T221), after AVL's own INPUT
! on every sample file and on the kcmax (but s06 and s08, which repeat
! s05's 500-strip cap), nspan-surface, nspan-sum and strips500 (but
! ydup_500 and two_surfaces_500, over AVL's 500-strip arrays) scenario
! files, and the sym-images files (T272: YDUPLICATE planes off y = 0,
! with symmetry planes) (tests/data/avl-quirks). Run like probe srdset_input: without arguments
! it runs itself once per file, in its folder, after a TRY line; a file
! AVL stops on has no FILE line. For each surface, its number, image flag
! (IMAGS: 1 for a surface from the file, -1 for a YDUPLICATE image), first
! strip and strip count; for each strip, the leading edges at its two edges
! and its control point (RLE1, RLE2, RLE), the chords there (CHORD1,
! CHORD2, CHORD), its width (WSTRIP), TANLE, TANTE, and the incidences
! (AINC1, AINC2, AINC). A file with more than 300 strips prints only its
! first and last 5 strips and every 7th (to keep the output small).
!
! Output per file:
!   TRY <label>/<name>
!   FILE <label>/<name> <ERROR 0/1> <NSURF> <NSTRIP>
!   SURF <n> <IMAGS> <JFRST> <NJ> <name>
!   J <j> <RLE1(1:3)> <RLE2(1:3)> <RLE(1:3)>
!   K <j> <CHORD1> <CHORD2> <CHORD> <WSTRIP> <TANLE> <TANTE> <AINC1> <AINC2> <AINC>
! Other lines are INPUT's own messages.
      PROGRAM PSTRIPS
      INCLUDE 'AVL.INC'
      INTEGER NF
      PARAMETER (NF=112)
      CHARACTER*40 ENT(2,NF)
      CHARACTER*256 FNAME, LABEL, SELF, CWD, CMD
      LOGICAL ERROR
      INTEGER IERR, K, J, N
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
     &  'sym-images', 'z01_izsym1_ydup0.avl',
     &  'sym-images', 'z02_izsym_m1_ydup0_body.avl',
     &  'sym-images', 'z03_iysym1_ydup2.avl',
     &  'sym-images', 'z04_fin_on_ydup_plane.avl',
     &  'sym-images', 'z05_zsym_minus_zero.avl',
     &  'sym-images', 'z06_mach_minus_zero.avl',
     &  'sym-images', 'z07_both_free_surface_ydup1.avl',
     &  'sym-images', 'z08_wing_below_ground.avl',
     &  'sym-images', 'z09_body_on_ydup_plane.avl',
     &  'sym-images', 'z10_zsym_tiny_negative.avl',
     &  'sym-images', 'z11_zsym_huge.avl',
     &  'sym-images', 'z12_zsym_minus_huge.avl',
     &  'sym-images', 'z13_mach_huge.avl',
     &  'sym-images', 'z14_body_ydup0_translate_minus_zero.avl',
     &  'sym-images', 'z15_body_ydup0_translate_tiny.avl' /
C
      IF(COMMAND_ARGUMENT_COUNT().EQ.0) THEN
C----- parent: run this program once per file
       CALL GET_COMMAND_ARGUMENT(0, SELF)
       IF(SELF(1:1).NE.'/') THEN
        CALL GETCWD(CWD)
        SELF = TRIM(CWD) // '/' // TRIM(SELF)
       ENDIF
       WRITE(*,'(A)') '# MAKESURF strips of AVL 3.52 after its own '//
     &   'INPUT, one process per file (probe strips_input, T221)'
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
        IF(NSTRIP.GT.300 .AND. J.GT.5 .AND. J.LE.NSTRIP-5
     &     .AND. MOD(J,7).NE.0) CYCLE
        WRITE(*,'(A,1X,I0,9ES25.16E3)') 'J', J,
     &    RLE1(1,J), RLE1(2,J), RLE1(3,J),
     &    RLE2(1,J), RLE2(2,J), RLE2(3,J),
     &    RLE(1,J), RLE(2,J), RLE(3,J)
        WRITE(*,'(A,1X,I0,9ES25.16E3)') 'K', J,
     &    CHORD1(J), CHORD2(J), CHORD(J), WSTRIP(J), TANLE(J),
     &    TANTE(J), AINC1(J), AINC2(J), AINC(J)
       ENDDO
      ENDIF
      FLUSH(6)
      END
