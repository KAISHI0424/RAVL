! needs: ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f
!
! Probe for AVL's APPGET (T293): apparent mass and inertia for unit air
! density, after AVL's own INPUT and ENCALC (SAXFR 0.25), one process per
! file, on the files of probe encalc_input plus the sym-images and
! ydup-iysym scenario files and the degenerate-solve files (zero-width
! strips, coincident vortices). APPGET is run with UNITL 1, 0.3048 and
! 1.609344 (UNITL**3 and UNITL**5 scale the sums). APPGET is copied verbatim
! from amass.f below (amass.f's MASGET needs avl.f's PARNSET, and avl.f
! holds the main program).
!
! Output per file:
!   TRY <label>/<name>
!   FILE <label>/<name> <ERROR 0/1> <NSURF> <NSTRIP> <NVOR>
!   AM <UNITL> <k> <AMASS(k,1:3)>
!   AI <UNITL> <k> <AINER(k,1:3)>
! Other lines are INPUT's own messages.
      PROGRAM PAPPGET
      INCLUDE 'AVL.INC'
      INTEGER NF
      PARAMETER (NF=182)
      CHARACTER*40 ENT(2,NF)
      CHARACTER*256 FNAME, LABEL, SELF, CWD, CMD
      LOGICAL ERROR
      INTEGER IERR, K, L, IU
      REAL UNITS3(3)
      DATA UNITS3 / 1.0, 0.3048, 1.609344 /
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
     &  'afile', 'a14_two_markers.avl',
     &  'controls-geom', 'c01_te_flap.avl',
     &  'controls-geom', 'c02_le_flap.avl',
     &  'controls-geom', 'c03_sign_change.avl',
     &  'controls-geom', 'c04_hinge_vector.avl',
     &  'controls-geom', 'c05_default_hinge_scaled.avl',
     &  'controls-geom', 'c06_one_end_only.avl',
     &  'controls-geom', 'c07_repeat_in_section.avl',
     &  'controls-geom', 'c08_xhinge_outside.avl',
     &  'controls-geom', 'c09_xhinge_zero.avl',
     &  'controls-geom', 'c10_sgndup.avl',
     &  'controls-geom', 'c11_nchord_cspace.avl',
     &  'controls-geom', 'c12_gain_zero.avl',
     &  'controls-geom', 'c13_two_surfaces.avl',
     &  'controls-geom', 'c14_full_names.avl',
     &  'controls-geom', 'c15_zero_hinge.avl',
     &  'controls-geom', 'c16_defaults.avl',
     &  'controls-geom', 'c17_zero_chords.avl',
     &  'controls-geom', 'c18_chord_sign_change.avl',
     &  'flags', 'f01_nowake.avl',
     &  'flags', 'f02_noalbe.avl',
     &  'flags', 'f03_noload.avl',
     &  'flags', 'f04_component.avl',
     &  'flags', 'f05_default_after_ydup.avl',
     &  'flags', 'f06_component_ydup.avl',
     &  'flags', 'f07_all_flags.avl',
     &  'flags', 'f08_component_zero.avl',
     &  'designs', 'd01_both_ends.avl',
     &  'designs', 'd02_one_end.avl',
     &  'designs', 'd03_repeats.avl',
     &  'designs', 'd04_prefix.avl',
     &  'designs', 'd05_ydup.avl',
     &  'designs', 'd06_weights.avl',
     &  'designs', 'd07_scaled.avl',
     &  'designs', 'd08_two_surfaces.avl',
     &  'iconx', 'd01_designs_20.avl',
     &  'iconx', 'd03_same_design_21.avl',
     &  'iconx', 'd05_alias_weight.avl',
     &  'iconx', 'd06_stale_slots.avl',
     &  'utf8-lines', 'w03_weight_past_byte_120.avl',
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
     &  'sym-images', 'z15_body_ydup0_translate_tiny.avl',
     &  'ydup-iysym', 'y01_surface_iysym1.avl',
     &  'ydup-iysym', 'y02_surface_iysym_minus1.avl',
     &  'ydup-iysym', 'y03_surface_iysym3.avl',
     &  'ydup-iysym', 'y04_surface_iysym_minus7.avl',
     &  'ydup-iysym', 'y05_surface_iysym0.avl',
     &  'ydup-iysym', 'y06_surface_nonzero.avl',
     &  'ydup-iysym', 'y07_surface_minus_zero.avl',
     &  'ydup-iysym', 'y08_surface_tiny.avl',
     &  'ydup-iysym', 'y09_surface_comment.avl',
     &  'ydup-iysym', 'y10_surface_exponent.avl',
     &  'ydup-iysym', 'y11_second_surface.avl',
     &  'ydup-iysym', 'y12_body_iysym1.avl',
     &  'ydup-iysym', 'y13_body_iysym0.avl',
     &  'ydup-iysym', 'y14_body_on_plane_iysym1.avl',
     &  'ydup-iysym', 'y15_misplaced.avl',
     &  'ydup-iysym', 'y16_after_dropped_body.avl',
     &  'ydup-iysym', 'y17_surface_iysym1_value_line_number.avl',
     &  'degenerate-solve', 'dup.avl',
     &  'degenerate-solve', 'dup2.avl',
     &  'degenerate-solve', 'zw.avl' /
C
      IF(COMMAND_ARGUMENT_COUNT().EQ.0) THEN
C----- parent: run this program once per file
       CALL GET_COMMAND_ARGUMENT(0, SELF)
       IF(SELF(1:1).NE.'/') THEN
        CALL GETCWD(CWD)
        SELF = TRIM(CWD) // '/' // TRIM(SELF)
       ENDIF
       WRITE(*,'(A)') '# APPGET of AVL 3.52 after its own '//
     &   'INPUT and ENCALC, one process per file '//
     &   '(probe appget_input, T293)'
       DO K = 1, NF
        WRITE(*,'(A,1X,A,A,A)') 'TRY', TRIM(ENT(1,K)), '/',
     &    TRIM(ENT(2,K))
        FLUSH(6)
        IF(ENT(1,K).EQ.'runs') THEN
         CMD = 'cd .'
        ELSEIF(ENT(1,K).EQ.'degenerate-solve') THEN
         CMD = 'cd ../../../tests/data/degenerate-solve'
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
       SAXFR = 0.25
       CALL ENCALC
       DO IU = 1, 3
        UNITL = UNITS3(IU)
        CALL APPGET
        DO K = 1, 3
         WRITE(*,'(A,1X,F8.6,1X,I0,3ES25.16E3)') 'AM', UNITL, K,
     &     (AMASS(K,L), L = 1, 3)
        ENDDO
        DO K = 1, 3
         WRITE(*,'(A,1X,F8.6,1X,I0,3ES25.16E3)') 'AI', UNITL, K,
     &     (AINER(K,L), L = 1, 3)
        ENDDO
       ENDDO
      ENDIF
      FLUSH(6)
      END



C     Copied verbatim from AVL 3.52 amass.f
      SUBROUTINE APPGET
C----------------------------------------------------------------
C     Calculates apparent mass and inertia for unit air density
C----------------------------------------------------------------
      INCLUDE 'AVL.INC'
      REAL UC(3), US(3), UN(3), RM(3), RXUN(3)
C
      DO K = 1, 3
        DO L = 1, 3
          AMASS(K,L) = 0.
          AINER(K,L) = 0.
        ENDDO
      ENDDO
C
      DO 100 J = 1, NSTRIP
        CR = CHORD(J)
        SR = CHORD(J)*WSTRIP(J)
C
C------ strip normal unit vector UN
        UN(1) = 0.0
        UN(2) = ENSY(J)
        UN(3) = ENSZ(J)
C
C------ spanwise unit vector US (along midchord)
        US(1) = RLE2(1,J) - RLE1(1,J) + 0.5*(CHORD2(J) - CHORD1(J))
        US(2) = RLE2(2,J) - RLE1(2,J)
        US(3) = RLE2(3,J) - RLE1(3,J)
        UMAG = SQRT(US(1)*US(1) + US(2)*US(2) + US(3)*US(3))
        IF(UMAG.GT.0.0) THEN
         US(1) = US(1)/UMAG
         US(2) = US(2)/UMAG
         US(3) = US(3)/UMAG
        ENDIF
C
C------ perpendicular-chord unit vector UC
        CALL CROSS(US,UN,UC)
C
C------ use the strip 1/2 chord location for moment arm
        RM(1) = RLE(1,J) + 0.5*CR
        RM(2) = RLE(2,J)
        RM(3) = RLE(3,J)
C
        CALL CROSS(RM,UN,RXUN)
C
C------ perpendicular chord
        CPERP = CR * (US(2)*UN(3) - US(3)*UN(2))
C
C------ apparent mass and spanwise-axis apparent inertia of strip
        APPM = SR * 0.25*PI*CPERP          
        APPI = SR * 0.25*PI*CPERP**3 / 64.0
C
C------ add apparent mass contribution
        DO K = 1, 3
          DO L = 1, 3
            AMASS(K,L) = AMASS(K,L) + APPM*  UN(K)*  UN(L) * UNITL**3
            AINER(K,L) = AINER(K,L) + APPM*RXUN(K)*RXUN(L) * UNITL**5
     &                              + APPI*  US(K)*  US(L) * UNITL**5
          ENDDO
        ENDDO
C
  100 CONTINUE
C
      RETURN
      END ! APPGET
