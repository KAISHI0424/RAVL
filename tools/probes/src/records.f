! Probe for how the gfortran-built AVL splits a text file into records
! (lines) (T174): every formatted READ (LUN,'(A)') LINE in AVL, such as
! RDLINE's, reads one record. The input is tools/probes/data/records.txt,
! which mixes Unix (LF), Windows (CR LF) and lone CR line ends, read into a
! CHARACTER*256 LINE as AVL does.
!
! Output rows: "ILINE N HEX", with N = LEN_TRIM(LINE) and HEX the bytes of
! LINE(1:N) in hexadecimal, then a last row "EOF ILINE".
      PROGRAM PRECS
      CHARACTER*256 LINE
      CHARACTER*512 HEX
      CHARACTER*(*) INPUT
      PARAMETER (INPUT='../../../tools/probes/data/records.txt')
C
      WRITE(*,'(A)') '# Records of tools/probes/data/records.txt as '//
     &  'READ(LU,''(A)'') LINE reads them'
      WRITE(*,'(A)') '# ILINE N HEX(LINE(1:N)), N = LEN_TRIM(LINE); '//
     &  'last row: EOF ILINE'
      OPEN(10, FILE=INPUT, STATUS='OLD', ACTION='READ')
      ILINE = 0
 10   READ(10,'(A)',END=90) LINE
      ILINE = ILINE + 1
      N = LEN_TRIM(LINE)
      HEX = ' '
      DO I = 1, N
        WRITE(HEX(2*I-1:2*I),'(Z2.2)') ICHAR(LINE(I:I))
      ENDDO
      WRITE(*,'(I0,1X,I0,1X,A)') ILINE, N, HEX(1:2*N)
      GO TO 10
 90   WRITE(*,'(A,1X,I0)') 'EOF', ILINE
      END
