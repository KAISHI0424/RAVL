! needs: ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f
!
! Geometry dump (T183): loads one .avl file through AVL 3.52's own INPUT
! (which builds the strips and vortices with MAKESURF, the images with
! SDUPL, and the bodies with MAKEBODY/BDUPL) and ENCALC, as AVL's LOAD
! command does, and prints AVL's geometry arrays with 17 significant
! digits (ES25.16E3), every row, for RAVL's geometry comparison (T044).
! SAXFR is 0.25, as AVL's main program sets it.
!
! Usage, from the folder of the file (so AFILE/BFILE names resolve):
!   geomdump <file.avl>
!
! Output (T183: header, surfaces and strips; T184 adds the vortices, T185
! the bodies):
!   # comment lines
!   FILE <ERROR 0/1> <NSURF> <NSTRIP> <NVOR> <NBODY> <NLNODE>
!   SURF <n> <IMAGS> <JFRST> <NJ> <IFRST> <NK> <name>
!   STRIP <j> <LSSURF> <IJFRST> <NVSTRP> <RLE1(1:3)> <RLE2(1:3)> <RLE(1:3)>
!         <CHORD1> <CHORD2> <CHORD> <WSTRIP> <AINC1> <AINC2> <AINC>
! A file AVL stops on prints INPUT's message and no FILE line. Lines that
! do not start with one of the keys above are INPUT's own messages.
      PROGRAM GEOMDUMP
      INCLUDE 'AVL.INC'
      CHARACTER*256 FNAME
      LOGICAL ERROR
      INTEGER IERR, N, J
C
      IF(COMMAND_ARGUMENT_COUNT().NE.1) THEN
       WRITE(*,'(A)') 'usage: geomdump <file.avl>'
       STOP 1
      ENDIF
      CALL GET_COMMAND_ARGUMENT(1, FNAME)
      PI = 4.0*ATAN(1.0)
      DTR = PI/180.0
      WRITE(*,'(A)') '# Geometry of AVL 3.52 after INPUT and ENCALC '//
     &  '(tools/geomdump, T183)'
      WRITE(*,'(A,A)') '# file: ', TRIM(FNAME)
      CALL INPUT(4,FNAME,ERROR)
      IERR = 0
      IF(ERROR) IERR = 1
      WRITE(*,'(A,1X,I1,5(1X,I0))') 'FILE', IERR, NSURF, NSTRIP,
     &  NVOR, NBODY, NLNODE
      IF(ERROR) STOP
      SAXFR = 0.25
      CALL ENCALC
      DO N = 1, NSURF
       WRITE(*,'(A,6(1X,I0),1X,A)') 'SURF', N,
     &   IMAGS(N), JFRST(N), NJ(N), IFRST(N), NK(N), TRIM(STITLE(N))
      ENDDO
      DO J = 1, NSTRIP
       WRITE(*,'(A,4(1X,I0),16ES25.16E3)') 'STRIP', J, LSSURF(J),
     &   IJFRST(J), NVSTRP(J),
     &   RLE1(1,J), RLE1(2,J), RLE1(3,J),
     &   RLE2(1,J), RLE2(2,J), RLE2(3,J),
     &   RLE(1,J), RLE(2,J), RLE(3,J),
     &   CHORD1(J), CHORD2(J), CHORD(J), WSTRIP(J),
     &   AINC1(J), AINC2(J), AINC(J)
      ENDDO
      END
