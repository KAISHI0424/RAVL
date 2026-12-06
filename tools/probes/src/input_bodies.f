! needs: ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f
!
! Probe for the bodies AVL's own INPUT (ainput.f) builds from a .avl file
! (T209). Run without arguments (from the AVL sample folder, as run.sh does),
! it runs itself once per file, in that file's folder, so every file starts
! from a fresh process as in AVL: the 10 samples with bodies, and the bfile
! and brange scenarios (and empty-bodies, T259). Run as "input_bodies LABEL FILE", it calls INPUT on
! FILE and prints NBODY, NLNODE and per body its name, LFRST, NL, ELBDY,
! SRFBDY, VOLBDY, then RL(1:3,L), RADL(L) for L = 1 to NLNODE (the stray
! node after an image body included). Fixed-form, for AVL.INC.
!
! Output per file:
!   FILE <label>/<name> <ERROR flag 0/1> <NBODY> <NLNODE>
!   BODY <i> [<BTITLE>] <LFRST> <NL> <ELBDY> <SRFBDY> <VOLBDY>
!   NODE <l> <RL(1,l)> <RL(2,l)> <RL(3,l)> <RADL(l)>
! Other lines are INPUT's own messages.
      PROGRAM PINBOD
      INCLUDE 'AVL.INC'
      INTEGER NF
      PARAMETER (NF=59)
      CHARACTER*40 ENT(2,NF)
      CHARACTER*256 FNAME, LABEL, SELF, CWD, CMD
      LOGICAL ERROR
      INTEGER IB, L, IERR, K
      DATA ENT /
     &  'runs', 'bd.avl',
     &  'runs', 'bdc.avl',
     &  'runs', 'bd2.avl',
     &  'runs', 'sub.avl',
     &  'runs', 'supra-big.avl',
     &  'runs', 'suprad.avl',
     &  'runs', 'supra0.avl',
     &  'runs', 'supraf.avl',
     &  'runs', 'supra.avl',
     &  'runs', 'suprabad.avl',
     &  'bfile', 'b01_good.avl',
     &  'bfile', 'b02_missing_first.avl',
     &  'bfile', 'b03_missing_after_afile.avl',
     &  'bfile', 'b04_missing_after_airfoil2.avl',
     &  'bfile', 'b05_one_point.avl',
     &  'bfile', 'b06_two_points.avl',
     &  'bfile', 'b07_three_points.avl',
     &  'bfile', 'b08_read_error_first.avl',
     &  'bfile', 'b09_read_error_after_afile.avl',
     &  'bfile', 'b10_first_of_two_bad.avl',
     &  'bfile', 'b11_second_of_two_bad.avl',
     &  'bfile', 'b12_bad_then_good.avl',
     &  'bfile', 'b13_good_then_bad.avl',
     &  'bfile', 'b14_good_then_good.avl',
     &  'bfile', 'b15_bad_then_yduplicate.avl',
     &  'bfile', 'b16_yduplicate_then_bad.avl',
     &  'bfile', 'b17_sep999.avl',
     &  'bfile', 'b18_no_name.avl',
     &  'bfile', 'b19_missing_after_good_body.avl',
     &  'bfile', 'b20_middle_of_three_bad.avl',
     &  'bfile', 'b21_quoted_name.avl',
     &  'bfile', 'b22_two_bad_bodies.avl',
     &  'bfile', 'b23_no_bfile.avl',
     &  'bfile', 'b24_no_bfile_after_good_body.avl',
     &  'bfile', 'b25_bad_quotes.avl',
     &  'bfile', 'b26_yduplicate_good.avl',
     &  'bfile', 'b27_on_plane_at_end.avl',
     &  'bfile', 'b28_on_plane_then_surface.avl',
     &  'brange', 'r01_none.avl',
     &  'brange', 'r02_full.avl',
     &  'brange', 'r03_partial.avl',
     &  'brange', 'r04_front.avl',
     &  'brange', 'r05_point.avl',
     &  'brange', 'r06_reversed.avl',
     &  'brange', 'r07_clamped.avl',
     &  'brange', 'r08_one_number.avl',
     &  'brange', 'r09_text.avl',
     &  'brange', 'r10_comment.avl',
     &  'brange', 'r11_two_bfiles.avl',
     &  'empty-bodies', 'e01_nbody0.avl',
     &  'empty-bodies', 'e02_nbody0_ydup.avl',
     &  'empty-bodies', 'e03_nbody0_ydup_after_ydup_body.avl',
     &  'empty-bodies', 'e04_nbody_minus1.avl',
     &  'empty-bodies', 'e05_nbody_minus1_ydup.avl',
     &  'empty-bodies', 'e06_nbody_minus5_ydup.avl',
     &  'empty-bodies', 'e07_nbody0_ydup_then_body.avl',
     &  'empty-bodies', 'e08_nbody1_ydup.avl',
     &  'empty-bodies', 'e09_nbody0_ydup_offset_plane.avl',
     &  'empty-bodies', 'e10_nbody0_no_bfile_ydup.avl' /
C
      IF(COMMAND_ARGUMENT_COUNT().EQ.0) THEN
C----- parent: run this program once per file, in the file's folder
       CALL GET_COMMAND_ARGUMENT(0, SELF)
       IF(SELF(1:1).NE.'/') THEN
        CALL GETCWD(CWD)
        SELF = TRIM(CWD) // '/' // TRIM(SELF)
       ENDIF
       WRITE(*,'(A)') '# Bodies built by AVL 3.52''s own INPUT, '//
     &   'one process per file (probe input_bodies, T209)'
       DO K = 1, NF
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
      DO L = 1, NLMAX
        RL(1,L) = 0.0
        RL(2,L) = 0.0
        RL(3,L) = 0.0
        RADL(L) = 0.0
      ENDDO
      CALL INPUT(4,FNAME,ERROR)
      IERR = 0
      IF(ERROR) IERR = 1
      WRITE(*,'(A,1X,A,A,A,1X,I1,1X,I0,1X,I0)') 'FILE', TRIM(LABEL),
     &  '/', TRIM(FNAME), IERR, NBODY, NLNODE
      IF(.NOT.ERROR) THEN
       DO IB = 1, NBODY
        WRITE(*,'(A,1X,I0,1X,A,A,A,1X,I0,1X,I0,3ES25.16E3)') 'BODY', IB,
     &    '[', TRIM(BTITLE(IB)), ']', LFRST(IB), NL(IB),
     &    ELBDY(IB), SRFBDY(IB), VOLBDY(IB)
       ENDDO
       DO L = 1, NLNODE
        WRITE(*,'(A,1X,I0,4ES25.16E3)') 'NODE', L,
     &    RL(1,L), RL(2,L), RL(3,L), RADL(L)
       ENDDO
      ENDIF
      FLUSH(6)
      END
