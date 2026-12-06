! needs: aero.f, aic.f, cdcl.f, atpforc.f
!
! Probe for AVL's VINFAB (aero.f): the freestream direction VINF and its
! derivatives VINF_A, VINF_B for angle of attack ALFA and sideslip BETA
! (radians), passed through AVL's common blocks (fixed-form, for AVL.INC).
!
! Output: one row per call: ALFA BETA VINF(1:3) VINF_A(1:3) VINF_B(1:3)
      PROGRAM PVINF
      INCLUDE 'AVL.INC'
      REAL AS(13), BS(13)
      INTEGER*8 ISEED
      DATA AS / 0.0, -0.0, 1.0E-300, 1.0E-8, 0.1, -0.1,
     &          0.5235987755982988,
     &          1.5707963267948966, -1.5707963267948966,
     &          3.141592653589793, -3.141592653589793, 10.0, 1.0E6 /
      DATA BS / 0.0, -0.0, -1.0E-300, 1.0E-8, 0.2, -0.2,
     &          0.7853981633974483,
     &          1.5707963267948966, -1.5707963267948966,
     &          3.141592653589793, 2.0, -10.0, 1.0E6 /
C
      WRITE(*,'(A)')
     & '# VINFAB from AVL 3.52 aero.f (ALFA, BETA in radians)'
      WRITE(*,'(A)')
     & '# columns: ALFA BETA VINF(1:3) VINF_A(1:3) VINF_B(1:3)'
C
C---- every pair of the fixed angles
      DO I = 1, 13
        DO J = 1, 13
          CALL OUT(AS(I), BS(J))
        ENDDO
      ENDDO
C
C---- pseudo-random angles within +-pi (fixed seed)
      ISEED = 1732050_8
      DO I = 1, 60
        ISEED = MOD(ISEED*48271_8, 2147483647_8)
        A = 3.141592653589793
     &      *(2.0*REAL(ISEED)/2147483647.0 - 1.0)
        ISEED = MOD(ISEED*48271_8, 2147483647_8)
        B = 3.141592653589793
     &      *(2.0*REAL(ISEED)/2147483647.0 - 1.0)
        CALL OUT(A, B)
      ENDDO
      END
C
      SUBROUTINE OUT(A, B)
      INCLUDE 'AVL.INC'
      ALFA = A
      BETA = B
      CALL VINFAB
      WRITE(*,'(11ES25.16E3)') ALFA, BETA, VINF, VINF_A, VINF_B
      END
