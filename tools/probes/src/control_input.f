! needs: ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f
!
! Probe for the control-surface data AVL's MAKESURF builds (T246), after
! AVL's own INPUT, one process per file (fresh arrays, as after starting
! AVL), on every sample file with a CONTROL line and the controls-geom
! scenario files (and the iconx ones, T255, and utf8-lines ones, T278). For each surface, its number, image flag, first strip,
! strip count, first vortex and chordwise count; for each strip printed (all
! of a file with up to 40 strips, else its first and last 3 and every
! 13th), for each control variable, the hinge vector (VHINGE), the hinge
! point (PHINGE) and the duplicate sign (VREFL); and for each vortex of a
! printed strip, DCONTROL for every control variable.
!
! Output per file:
!   TRY <label>/<name>
!   FILE <label>/<name> <ERROR 0/1> <NSURF> <NSTRIP> <NVOR> <NCONTROL>
!   NAME <n> <DNAME>
!   SURF <n> <IMAGS> <JFRST> <NJ> <IFRST> <NK> <name>
!   S <j> <IJFRST> <NVSTRP>
!   H <j> <n> <VHINGE(1:3)> <PHINGE(1:3)> <VREFL>
!   D <i> <DCONTROL(i,1:NCONTROL)>
! Other lines are INPUT's own messages.
      PROGRAM PCONTROL
      INCLUDE 'AVL.INC'
      INTEGER NF
      PARAMETER (NF=68)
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
     &  'runs', 'd81.avl',
     &  'runs', 'd81t.avl',
     &  'runs', 'ellip.avl',
     &  'runs', 'ellip2.avl',
     &  'runs', 'greff.avl',
     &  'runs', 'h.avl',
     &  'runs', 'h0.avl',
     &  'runs', 'h03.avl',
     &  'runs', 'h05.avl',
     &  'runs', 'h10.avl',
     &  'runs', 'h20.avl',
     &  'runs', 'hers-gp10.avl',
     &  'runs', 'hers-zsym05.avl',
     &  'runs', 'hers.avl',
     &  'runs', 'hershey.avl',
     &  'runs', 'longwing.avl',
     &  'runs', 'plane.avl',
     &  'runs', 'sub.avl',
     &  'runs', 'supergee.avl',
     &  'runs', 'supra-big.avl',
     &  'runs', 'supra.avl',
     &  'runs', 'supra0.avl',
     &  'runs', 'suprabad.avl',
     &  'runs', 'suprad.avl',
     &  'runs', 'test.avl',
     &  'runs', 'ttest.avl',
     &  'runs', 'vanilla.avl',
     &  'runs', 'vanilla2.avl',
     &  'runs', 'wing.avl',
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
     &  'iconx', 'c01_controls_20.avl',
     &  'iconx', 'c02_controls_21.avl',
     &  'iconx', 'c03_same_name_21.avl',
     &  'iconx', 'c04_controls_25.avl',
     &  'iconx', 'c05_21_then_none.avl',
     &  'iconx', 'c06_21_then_one.avl',
     &  'iconx', 'c07_middle_21.avl',
     &  'iconx', 'c08_21_gain_last.avl',
     &  'iconx', 'c09_stale_slots.avl',
     &  'iconx', 'c10_alias_same_control.avl',
     &  'utf8-lines', 'w01_xhinge_past_byte_120.avl',
     &  'utf8-lines', 'w02_sgndup_past_byte_120.avl',
     &  'utf8-lines', 'w07_latin1_xhinge_inside.avl' /
C
      IF(COMMAND_ARGUMENT_COUNT().EQ.0) THEN
C----- parent: run this program once per file
       CALL GET_COMMAND_ARGUMENT(0, SELF)
       IF(SELF(1:1).NE.'/') THEN
        CALL GETCWD(CWD)
        SELF = TRIM(CWD) // '/' // TRIM(SELF)
       ENDIF
       WRITE(*,'(A)') '# MAKESURF controls of AVL 3.52 after its own '//
     &   'INPUT, one process per file (probe control_input, T246)'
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
      WRITE(*,'(A,1X,A,A,A,1X,I1,4(1X,I0))')
     &  'FILE', TRIM(LABEL), '/', TRIM(FNAME), IERR, NSURF, NSTRIP,
     &  NVOR, NCONTROL
      IF(.NOT.ERROR) THEN
       DO N = 1, NCONTROL
        WRITE(*,'(A,1X,I0,1X,A)') 'NAME', N, TRIM(DNAME(N))
       ENDDO
       DO N = 1, NSURF
        WRITE(*,'(A,6(1X,I0),1X,A)') 'SURF', N,
     &    IMAGS(N), JFRST(N), NJ(N), IFRST(N), NK(N), TRIM(STITLE(N))
       ENDDO
       DO J = 1, NSTRIP
        IF(NSTRIP.GT.40 .AND. J.GT.3 .AND. J.LE.NSTRIP-3
     &     .AND. MOD(J,13).NE.0) CYCLE
        WRITE(*,'(A,3(1X,I0))') 'S', J, IJFRST(J), NVSTRP(J)
        DO N = 1, NCONTROL
         WRITE(*,'(A,2(1X,I0),7ES25.16E3)') 'H', J, N,
     &     VHINGE(1,J,N), VHINGE(2,J,N), VHINGE(3,J,N),
     &     PHINGE(1,J,N), PHINGE(2,J,N), PHINGE(3,J,N), VREFL(J,N)
        ENDDO
        DO IV = 1, NVSTRP(J)
         I = IJFRST(J) + IV - 1
         WRITE(*,'(A,1X,I0,30ES25.16E3)') 'D', I,
     &     (DCONTROL(I,N), N = 1, NCONTROL)
        ENDDO
       ENDDO
      ENDIF
      FLUSH(6)
      END
