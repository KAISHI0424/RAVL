! needs: amake.f, sgutil.f, autil.f, aic.f, userio.f
!
! Probe for AVL's BDUPL (amake.f): the YDUPLICATE image of a body, built in
! AVL's common blocks (fixed-form, for AVL.INC). Each case puts one body
! (name, NVB nodes RL and radii RADL, length, area, volume) in the arrays,
! with NLNODE = NVB, then calls BDUPL(1, YDUPL, 'YDUP').
!
! Output, per case:
!   a row: case, NBODY, NLNODE, LFRST(2), NL(2), ELBDY(2), SRFBDY(2),
!          VOLBDY(2), then RL(1:3,L) and RADL(L) for L = LFRST(2) to NLNODE
!   a line "NAME <case> [<BTITLE(2)>]"
! BDUPL's own messages come first.
      PROGRAM PBDUPL
      INCLUDE 'AVL.INC'
      INTEGER NC, IC, NVB, L, K
      PARAMETER (NC=7)
      INTEGER NVBS(NC)
      REAL YDS(NC)
      CHARACTER*40 NAMES(NC)
      INTEGER*8 ISEED
      DATA NVBS / 5, 12, 1, 2, 7, 5, 9 /
      DATA YDS / 0.0, 0.5, -1.25, 0.0, 3.0, 1.0E-3, -0.4 /
      DATA NAMES / 'Pod', 'Fuselage', 'Nacelle left  ',
     &  '', 'A body name of thirty-nine characters..',
     &  'A name of thirty-three characters', 'x' /
C
      ISEED = 12345
      WRITE(*,'(A)') '# BDUPL from AVL 3.52 amake.f'
      DO IC = 1, NC
        NBODY = 1
        NVB = NVBS(IC)
        NLNODE = NVB
        LFRST(1) = 1
        NL(1) = NVB
        BTITLE(1) = NAMES(IC)
        ELBDY(1) = 4.0 + IC
        SRFBDY(1) = 10.0 + IC
        VOLBDY(1) = 1.0 + 0.1*IC
        DO L = 1, NVB
          DO K = 1, 3
            ISEED = MOD(ISEED*48271, 2147483647_8)
            RL(K,L) = 4.0*REAL(ISEED)/2147483647.0 - 2.0
          ENDDO
          ISEED = MOD(ISEED*48271, 2147483647_8)
          RADL(L) = 0.5*REAL(ISEED)/2147483647.0
        ENDDO
C------ the entry after the body, which BDUPL also writes
        DO K = 1, 3
          RL(K,NVB+1) = 99.0
          RL(K,2*NVB+1) = 77.0
        ENDDO
        RADL(NVB+1) = 99.0
        RADL(2*NVB+1) = 77.0
        CALL BDUPL(1, YDS(IC), 'YDUP')
        WRITE(*,'(I3,I3,I5,I5,I5,1000ES25.16E3)') IC, NBODY, NLNODE,
     &    LFRST(2), NL(2), ELBDY(2), SRFBDY(2), VOLBDY(2),
     &    ((RL(K,L),K=1,3), RADL(L), L=LFRST(2), NLNODE)
        WRITE(*,'(A,I3,A,A,A)') 'NAME', IC, ' [', BTITLE(2), ']'
      ENDDO
      END
