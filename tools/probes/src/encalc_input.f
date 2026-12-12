! needs: ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f
!
! Probe for AVL's ENCALC (T261, T262), after AVL's own INPUT, one process
! per file, on the files of probe vortex_input and the controls-geom
! scenario files. SAXFR is 0.25 (as AVL's main program sets it); control
! and design deflections are zero (DELCON, DELDES start at zero). For each
! surface its number, image flag, first strip, strip count, first vortex
! and chordwise count; for each strip printed (all of a file with up to 40
! strips, else its first and last 3 and every 13th), the spanwise axis
! ESS, the Trefftz-plane normal ENSY, ENSZ and the reference point XSREF,
! YSREF, ZSREF; for each of its vortices printed (all of a strip with up to
! 6, else its first and last 2 and every 5th), the normals at the control
! point (ENC) and at the vortex (ENV). T268 adds each surface's area
! SSURF and mean chord CAVESURF; T267 the surface flags (and the flags
! scenario files); T264 the control derivatives ENC_D, ENV_D; T263 the
! design sensitivities AINC_G, ENC_G, ENV_G (and the designs scenario files, and the iconx ones with designs, T255).
! T608 adds files with a surface of Nchordwise 0 (strips without vortices,
! whose axes ENCALC reads from the vortices around them) or no strips.
!
! Output per file:
!   TRY <label>/<name>
!   FILE <label>/<name> <ERROR 0/1> <NSURF> <NSTRIP> <NVOR>
!   SURF <n> <IMAGS> <JFRST> <NJ> <IFRST> <NK> <name>
!   SS <n> <SSURF> <CAVESURF>   (T268: surface area and mean chord)
!   FL <n> <LNCOMP> <LFWAKE> <LFALBE> <LFLOAD>   (T267: surface flags)
!   A <j> <IJFRST> <NVSTRP> <ESS(1:3)> <ENSY> <ENSZ> <XSREF> <YSREF> <ZSREF>
!   LS <j> <LSSURF>   (T267)
!   N <i> <ENC(1:3)> <ENV(1:3)>
!   NF <i> <LVNC> <LVALBE> <LVCOMP>   (T267)
!   ND <i> <n> <ENC_D(1:3,i,n)> <ENV_D(1:3,i,n)>   (T264; only when not all zero)
!   G <j> <AINC_G(j,1:NDESIGN)>   (T263; files with designs)
!   NG <i> <n> <ENC_G(1:3,i,n)> <ENV_G(1:3,i,n)>   (T263; only when not all zero)
! Other lines are INPUT's own messages.
      PROGRAM PENCALC
      INCLUDE 'AVL.INC'
      INTEGER NF
      PARAMETER (NF=151)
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
     &  'nvmax', 'b16_zero_chord_ydup.avl',
     &  'nvmax', 'b17_negative_chord_ydup.avl',
     &  'nspan-zero', 'z04_all.avl',
     &  'no-bfile', 'n06_zero_strip_surface.avl' /
C
      IF(COMMAND_ARGUMENT_COUNT().EQ.0) THEN
C----- parent: run this program once per file
       CALL GET_COMMAND_ARGUMENT(0, SELF)
       IF(SELF(1:1).NE.'/') THEN
        CALL GETCWD(CWD)
        SELF = TRIM(CWD) // '/' // TRIM(SELF)
       ENDIF
       WRITE(*,'(A)') '# ENCALC of AVL 3.52 after its own '//
     &   'INPUT, one process per file (probe encalc_input, T261)'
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
       SAXFR = 0.25
       CALL ENCALC
       DO N = 1, NSURF
        WRITE(*,'(A,6(1X,I0),1X,A)') 'SURF', N,
     &    IMAGS(N), JFRST(N), NJ(N), IFRST(N), NK(N), TRIM(STITLE(N))
        WRITE(*,'(A,1X,I0,2ES25.16E3)') 'SS', N, SSURF(N), CAVESURF(N)
        WRITE(*,'(A,2(1X,I0),3(1X,L1))') 'FL', N, LNCOMP(N),
     &    LFWAKE(N), LFALBE(N), LFLOAD(N)
       ENDDO
       DO J = 1, NSTRIP
        IF(NSTRIP.GT.40 .AND. J.GT.3 .AND. J.LE.NSTRIP-3
     &     .AND. MOD(J,13).NE.0) CYCLE
        WRITE(*,'(A,3(1X,I0),8ES25.16E3)') 'A', J, IJFRST(J),
     &    NVSTRP(J), ESS(1,J), ESS(2,J), ESS(3,J), ENSY(J), ENSZ(J),
     &    XSREF(J), YSREF(J), ZSREF(J)
        WRITE(*,'(A,2(1X,I0))') 'LS', J, LSSURF(J)
        IF(NDESIGN.GT.0) WRITE(*,'(A,1X,I0,20ES25.16E3)') 'G', J,
     &    (AINC_G(J,N), N = 1, NDESIGN)
        DO IV = 1, NVSTRP(J)
         IF(NVSTRP(J).GT.6 .AND. IV.GT.2 .AND. IV.LE.NVSTRP(J)-2
     &      .AND. MOD(IV,5).NE.0) CYCLE
         I = IJFRST(J) + IV - 1
         WRITE(*,'(A,1X,I0,6ES25.16E3)') 'N', I,
     &     ENC(1,I), ENC(2,I), ENC(3,I), ENV(1,I), ENV(2,I), ENV(3,I)
         WRITE(*,'(A,1X,I0,2(1X,L1),1X,I0)') 'NF', I,
     &     LVNC(I), LVALBE(I), LVCOMP(I)
         DO N = 1, NDESIGN
          IF(ENC_G(1,I,N).NE.0.0 .OR. ENC_G(2,I,N).NE.0.0 .OR.
     &       ENC_G(3,I,N).NE.0.0 .OR. ENV_G(1,I,N).NE.0.0 .OR.
     &       ENV_G(2,I,N).NE.0.0 .OR. ENV_G(3,I,N).NE.0.0)
     &     WRITE(*,'(A,2(1X,I0),6ES25.16E3)') 'NG', I, N,
     &       ENC_G(1,I,N), ENC_G(2,I,N), ENC_G(3,I,N),
     &       ENV_G(1,I,N), ENV_G(2,I,N), ENV_G(3,I,N)
         ENDDO
         DO N = 1, NCONTROL
          IF(ENC_D(1,I,N).NE.0.0 .OR. ENC_D(2,I,N).NE.0.0 .OR.
     &       ENC_D(3,I,N).NE.0.0 .OR. ENV_D(1,I,N).NE.0.0 .OR.
     &       ENV_D(2,I,N).NE.0.0 .OR. ENV_D(3,I,N).NE.0.0)
     &     WRITE(*,'(A,2(1X,I0),6ES25.16E3)') 'ND', I, N,
     &       ENC_D(1,I,N), ENC_D(2,I,N), ENC_D(3,I,N),
     &       ENV_D(1,I,N), ENV_D(2,I,N), ENV_D(3,I,N)
         ENDDO
        ENDDO
       ENDDO
      ENDIF
      FLUSH(6)
      END
