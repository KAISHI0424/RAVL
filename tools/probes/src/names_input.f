! needs: ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f
!
! Probe for the names AVL's INPUT stores (T274): the title (TITLE,
! CHARACTER*80), surface and body names (STITLE, BTITLE, CHARACTER*40) and
! control and design variable names (DNAME, GNAME, CHARACTER*16), as hex
! bytes up to the last non-blank byte, one process per file (fresh arrays),
! on the utf8-names scenario files. AVL counts bytes, so a UTF-8 character
! can be cut inside.
!
! Output per file:
!   TRY utf8-names/<name>
!   FILE utf8-names/<name> <ERROR 0/1> <NSURF> <NBODY> <NCONTROL> <NDESIGN>
!   TITLE <hex>
!   SURF <n> <hex>
!   BODY <n> <hex>
!   DNAME <n> <hex>
!   GNAME <n> <hex>
! Other lines are INPUT's own messages.
      PROGRAM PNAMES
      INCLUDE 'AVL.INC'
      INTEGER NF
      PARAMETER (NF=17)
      CHARACTER*40 ENT(NF)
      CHARACTER*256 FNAME, SELF, CWD, CMD
      LOGICAL ERROR
      INTEGER IERR, K, N
      DATA ENT /
     &  'a01_design_long_ascii.avl',
     &  'l01_latin1.avl',
     &  'u01_title_split.avl',
     &  'u02_title_fits.avl',
     &  'u03_title_4byte.avl',
     &  'u04_surface_split.avl',
     &  'u05_surface_fits.avl',
     &  'u06_surface_3byte.avl',
     &  'u07_body_3byte_keep2.avl',
     &  'u08_body_fits.avl',
     &  'u09_control_split.avl',
     &  'u10_control_16_bytes.avl',
     &  'u11_control_short.avl',
     &  'u12_control_split_then_short.avl',
     &  'u13_design_split.avl',
     &  'u14_design_prefix.avl',
     &  'u15_blank_before_cut.avl' /
C
      IF(COMMAND_ARGUMENT_COUNT().EQ.0) THEN
C----- parent: run this program once per file
       CALL GET_COMMAND_ARGUMENT(0, SELF)
       IF(SELF(1:1).NE.'/') THEN
        CALL GETCWD(CWD)
        SELF = TRIM(CWD) // '/' // TRIM(SELF)
       ENDIF
       WRITE(*,'(A)') '# Names stored by AVL 3.52 INPUT, as hex '//
     &   'bytes, one process per file (probe names_input, T274)'
       DO K = 1, NF
        WRITE(*,'(A,1X,A,A)') 'TRY', 'utf8-names/', TRIM(ENT(K))
        FLUSH(6)
        CMD = 'cd ../../../tests/data/avl-quirks/utf8-names && '
     &        // TRIM(SELF) // ' ' // TRIM(ENT(K))
        CALL EXECUTE_COMMAND_LINE(TRIM(CMD))
       ENDDO
       STOP
      ENDIF
C
      CALL GET_COMMAND_ARGUMENT(1, FNAME)
      PI = 4.0*ATAN(1.0)
      DTR = PI/180.0
      CALL INPUT(4,FNAME,ERROR)
      IERR = 0
      IF(ERROR) IERR = 1
      WRITE(*,'(A,1X,A,A,1X,I1,4(1X,I0))')
     &  'FILE', 'utf8-names/', TRIM(FNAME), IERR, NSURF, NBODY,
     &  NCONTROL, NDESIGN
      IF(.NOT.ERROR) THEN
       CALL PHEX('TITLE', 0, TITLE)
       DO N = 1, NSURF
        CALL PHEX('SURF', N, STITLE(N))
       ENDDO
       DO N = 1, NBODY
        CALL PHEX('BODY', N, BTITLE(N))
       ENDDO
       DO N = 1, NCONTROL
        CALL PHEX('DNAME', N, DNAME(N))
       ENDDO
       DO N = 1, NDESIGN
        CALL PHEX('GNAME', N, GNAME(N))
       ENDDO
      ENDIF
      END

      SUBROUTINE PHEX(TAG, N, S)
C     Print TAG [N] and the bytes of S up to its last non-blank byte, in hex.
      CHARACTER*(*) TAG, S
      INTEGER N, I, L
      CHARACTER*512 H
      L = LEN_TRIM(S)
      H = ' '
      DO I = 1, L
       WRITE(H(2*I-1:2*I),'(Z2.2)') ICHAR(S(I:I))
      ENDDO
      IF(TAG.EQ.'TITLE') THEN
       WRITE(*,'(A,1X,A)') TAG, H(1:2*L)
      ELSE
       WRITE(*,'(A,1X,I0,1X,A)') TAG, N, H(1:2*L)
      ENDIF
      END
