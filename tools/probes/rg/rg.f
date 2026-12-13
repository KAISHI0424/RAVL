C     T1018: EISPACK's RG (AVL 3.52's eispack/eispack.f, compiled as the
C     reference build compiles it: gfortran -O2 -fomit-frame-pointer, no
C     -fdefault-real-8) on 12 by 12 matrices read from standard input,
C     one row per line; prints each matrix's WR, WI in RG's order.
C     Run with tools/probes/rg/run.sh.
      PROGRAM RGP
      INTEGER N, K, I, J, IERR
      PARAMETER (N=12)
      DOUBLE PRECISION A(N,N), WR(N), WI(N), Z(N,N), FV1(N)
      INTEGER IV1(N)
      DO K = 1, 1000
        DO I = 1, N
          READ(*,*,END=99) (A(I,J), J=1,N)
        ENDDO
        CALL RG(N,N,A,WR,WI,1,Z,IV1,FV1,IERR)
        WRITE(*,'(A,I3,A,I3)') 'listing', K, ' ierr', IERR
        DO I = 1, N
          WRITE(*,'(2ES26.17)') WR(I), WI(I)
        ENDDO
      ENDDO
   99 CONTINUE
      END
