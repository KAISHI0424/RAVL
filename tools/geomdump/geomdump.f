! needs: ainput.f, amake.f, sgutil.f, autil.f, aic.f, userio.f, airutil.f, spline.f
!
! Geometry dump (T183, T184, T299): loads one .avl file through AVL 3.52's own INPUT
! (which builds the strips and vortices with MAKESURF, the images with
! SDUPL, and the bodies with MAKEBODY/BDUPL) and ENCALC, as AVL's LOAD
! command does, and prints AVL's geometry arrays with 17 significant
! digits (ES25.16E3), every row, for VOLAR's geometry comparison (T044).
! SAXFR is 0.25, as AVL's main program sets it.
!
! Usage, from the folder of the file (so AFILE/BFILE names resolve):
!   geomdump <file.avl>
!
! Output (T183: header, surfaces and strips; T184 the vortices, normals
! and control gains; T299 the bodies):
!   # comment lines
!   FILE <ERROR 0/1> <NSURF> <NSTRIP> <NVOR> <NBODY> <NLNODE> <NCONTROL>
!        <NDESIGN>
!   CTRL <n> <DNAME>
!   SURF <n> <IMAGS> <JFRST> <NJ> <IFRST> <NK> <name>
!   STRIP <j> <LSSURF> <IJFRST> <NVSTRP> <RLE1(1:3)> <RLE2(1:3)> <RLE(1:3)>
!         <CHORD1> <CHORD2> <CHORD> <WSTRIP> <AINC1> <AINC2> <AINC>
!   VORT <i> <LVCOMP> <LVNC> <LVALBE> <RV1(1:3)> <RV2(1:3)> <RV(1:3)>
!        <RC(1:3)> <RS(1:3)> <DXV> <CHORDV> <SLOPEC> <SLOPEV>
!   NORM <i> <ENC(1:3)> <ENV(1:3)>
!   GAIN <i> <n> <DCONTROL(i,n)> <ENC_D(1:3,i,n)> <ENV_D(1:3,i,n)>
!        (only when one of the seven is not zero; control deflections are
!        zero, as when AVL starts)
! T303, every file:
!   SS <n> <SSURF> <CAVESURF>                       after SURF n
!   FL <n> <LNCOMP> <LFWAKE> <LFALBE> <LFLOAD>       after SS n
!   A <j> <IJFRST> <NVSTRP> <ESS(1:3)> <ENSY> <ENSZ> <XSREF> <YSREF>
!     <ZSREF>                                        after STRIP j
!   (as the encalc_input probe writes them)
! T302, files with design variables only (other dumps are unchanged):
!   DSGN <n> <GNAME>             after the CTRL rows
!   G <j> <AINC_G(j,1:NDESIGN)>  after STRIP j, when not all zero
!   NG <i> <n> <ENC_G(1:3,i,n)> <ENV_G(1:3,i,n)>
!        after vortex i's NORM and GAIN rows, when not all zero (design
!        values are zero, as when AVL starts); G and NG are written as the
!        encalc_input probe writes them
!   BODY <ib> [<BTITLE>] <LFRST> <NL> <ELBDY> <SRFBDY> <VOLBDY>
!   NODE <l> <RL(1:3,l)> <RADL(l)>   (l = 1 to NLNODE, the stray node
!        after an image body included)
! A file AVL stops on prints INPUT's message and no FILE line. Lines that
! do not start with one of the keys above are INPUT's own messages.
      PROGRAM GEOMDUMP
      INCLUDE 'AVL.INC'
      CHARACTER*256 FNAME
      LOGICAL ERROR
      INTEGER IERR, N, J, I, IB, L
      LOGICAL NZ
C
      IF(COMMAND_ARGUMENT_COUNT().NE.1) THEN
       WRITE(*,'(A)') 'usage: geomdump <file.avl>'
       STOP 1
      ENDIF
      CALL GET_COMMAND_ARGUMENT(1, FNAME)
      PI = 4.0*ATAN(1.0)
      DTR = PI/180.0
      WRITE(*,'(A)') '# Geometry of AVL 3.52 after INPUT and ENCALC '//
     &  '(tools/geomdump, T183-T299)'
      WRITE(*,'(A,A)') '# file: ', TRIM(FNAME)
      CALL INPUT(4,FNAME,ERROR)
      IERR = 0
      IF(ERROR) IERR = 1
      WRITE(*,'(A,1X,I1,7(1X,I0))') 'FILE', IERR, NSURF, NSTRIP,
     &  NVOR, NBODY, NLNODE, NCONTROL, NDESIGN
      IF(ERROR) STOP
      DO N = 1, NCONTROL
       WRITE(*,'(A,1X,I0,1X,A)') 'CTRL', N, TRIM(DNAME(N))
      ENDDO
      DO N = 1, NDESIGN
       WRITE(*,'(A,1X,I0,1X,A)') 'DSGN', N, TRIM(GNAME(N))
      ENDDO
      SAXFR = 0.25
      CALL ENCALC
      DO N = 1, NSURF
       WRITE(*,'(A,6(1X,I0),1X,A)') 'SURF', N,
     &   IMAGS(N), JFRST(N), NJ(N), IFRST(N), NK(N), TRIM(STITLE(N))
       WRITE(*,'(A,1X,I0,2ES25.16E3)') 'SS', N, SSURF(N), CAVESURF(N)
       WRITE(*,'(A,2(1X,I0),3(1X,L1))') 'FL', N, LNCOMP(N),
     &   LFWAKE(N), LFALBE(N), LFLOAD(N)
      ENDDO
      DO J = 1, NSTRIP
       WRITE(*,'(A,4(1X,I0),16ES25.16E3)') 'STRIP', J, LSSURF(J),
     &   IJFRST(J), NVSTRP(J),
     &   RLE1(1,J), RLE1(2,J), RLE1(3,J),
     &   RLE2(1,J), RLE2(2,J), RLE2(3,J),
     &   RLE(1,J), RLE(2,J), RLE(3,J),
     &   CHORD1(J), CHORD2(J), CHORD(J), WSTRIP(J),
     &   AINC1(J), AINC2(J), AINC(J)
       WRITE(*,'(A,3(1X,I0),8ES25.16E3)') 'A', J, IJFRST(J),
     &   NVSTRP(J), ESS(1,J), ESS(2,J), ESS(3,J), ENSY(J), ENSZ(J),
     &   XSREF(J), YSREF(J), ZSREF(J)
       NZ = .FALSE.
       DO N = 1, NDESIGN
        NZ = NZ .OR. AINC_G(J,N).NE.0.0
       ENDDO
       IF(NZ) WRITE(*,'(A,1X,I0,20ES25.16E3)') 'G', J,
     &   (AINC_G(J,N), N = 1, NDESIGN)
      ENDDO
      DO I = 1, NVOR
       WRITE(*,'(A,2(1X,I0),2(1X,L1),19ES25.16E3)') 'VORT', I,
     &   LVCOMP(I), LVNC(I), LVALBE(I),
     &   RV1(1,I), RV1(2,I), RV1(3,I),
     &   RV2(1,I), RV2(2,I), RV2(3,I),
     &   RV(1,I), RV(2,I), RV(3,I),
     &   RC(1,I), RC(2,I), RC(3,I),
     &   RS(1,I), RS(2,I), RS(3,I),
     &   DXV(I), CHORDV(I), SLOPEC(I), SLOPEV(I)
       WRITE(*,'(A,1X,I0,6ES25.16E3)') 'NORM', I,
     &   ENC(1,I), ENC(2,I), ENC(3,I), ENV(1,I), ENV(2,I), ENV(3,I)
       DO N = 1, NCONTROL
        NZ = DCONTROL(I,N).NE.0.0
     &   .OR. ENC_D(1,I,N).NE.0.0 .OR. ENC_D(2,I,N).NE.0.0
     &   .OR. ENC_D(3,I,N).NE.0.0 .OR. ENV_D(1,I,N).NE.0.0
     &   .OR. ENV_D(2,I,N).NE.0.0 .OR. ENV_D(3,I,N).NE.0.0
        IF(NZ) WRITE(*,'(A,2(1X,I0),7ES25.16E3)') 'GAIN', I, N,
     &   DCONTROL(I,N), ENC_D(1,I,N), ENC_D(2,I,N), ENC_D(3,I,N),
     &   ENV_D(1,I,N), ENV_D(2,I,N), ENV_D(3,I,N)
       ENDDO
       DO N = 1, NDESIGN
        IF(ENC_G(1,I,N).NE.0.0 .OR. ENC_G(2,I,N).NE.0.0 .OR.
     &     ENC_G(3,I,N).NE.0.0 .OR. ENV_G(1,I,N).NE.0.0 .OR.
     &     ENV_G(2,I,N).NE.0.0 .OR. ENV_G(3,I,N).NE.0.0)
     &   WRITE(*,'(A,2(1X,I0),6ES25.16E3)') 'NG', I, N,
     &     ENC_G(1,I,N), ENC_G(2,I,N), ENC_G(3,I,N),
     &     ENV_G(1,I,N), ENV_G(2,I,N), ENV_G(3,I,N)
       ENDDO
      ENDDO
      DO IB = 1, NBODY
       WRITE(*,'(A,1X,I0,1X,A,A,A,1X,I0,1X,I0,3ES25.16E3)') 'BODY', IB,
     &   '[', TRIM(BTITLE(IB)), ']', LFRST(IB), NL(IB),
     &   ELBDY(IB), SRFBDY(IB), VOLBDY(IB)
      ENDDO
      DO L = 1, NLNODE
       WRITE(*,'(A,1X,I0,4ES25.16E3)') 'NODE', L,
     &   RL(1,L), RL(2,L), RL(3,L), RADL(L)
      ENDDO
      END
