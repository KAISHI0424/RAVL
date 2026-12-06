! needs: userio.f
!
! Probe for the line classes of AVL's RUNGET (avl.f), task T180: which
! lines start a run case (and which case), which are constraint or
! parameter lines, and which are ignored.
!
! RUNGET sits in avl.f, which needs all of AVL to link, so its line loop
! between the BEGIN and END markers is adapted from avl.f lines 1034-1100,
! with these changes, marked CPROBE: the name lookups and value reads
! (tasks T181, T182) print the line's pieces instead; a read error prints
! ERR and goes on with the next line instead of ending the file; and the
! index READ gets END=85, which prints EOF, where AVL stops with a
! runtime error ("End of file") on a blank index field. A Rust test checks
! that the copied lines still match the pinned source.
!
! Input: tools/probes/data/runget_lines.txt, read into CHARACTER*80 LINE.
! Output rows, one per input line:
!   ILINE CASE IR [RTITLE(IR)(1:NRT)]      a run case header
!   ILINE RANGE IR                          index outside 1..NRMAX
!   ILINE ERR IR                            index read error (AVL stops)
!   ILINE EOF IR                            blank index (AVL crashes)
!   ILINE IGN IR                            ignored (no valid case yet)
!   ILINE CON IR [VARN] [CONN] [VALUE]      constraint line
!   ILINE PAR IR [PARN] [VALUE]             parameter line
!   ILINE NONE IR                           none of the above
! where VARN = LINE(1:KARR-1), CONN = LINE(KARR+2:KEQU-1),
! PARN = LINE(1:KEQU-1) and VALUE = LINE(KEQU+1:LEN_TRIM(LINE)).
      PROGRAM PRUNGET
      INCLUDE 'AVL.INC'
      CHARACTER*80 LINE
      CHARACTER*(*) INPUT
      PARAMETER (INPUT='../../../tools/probes/data/runget_lines.txt')
      INTEGER IR
C
      WRITE(*,'(A)') '# RUNGET line classes from AVL 3.52 avl.f on '//
     &  'tools/probes/data/runget_lines.txt'
      WRITE(*,'(A,I0)') '# NRMAX ', NRMAX
      OPEN(10, FILE=INPUT, STATUS='OLD', ACTION='READ')
      ILINE = 0
      IR = 0
C
C---- BEGIN adapted from avl.f
 10   CONTINUE
C
      READ(10,1000,END=50) LINE
 1000 FORMAT(A)
      ILINE = ILINE + 1
C
      KCOL = INDEX(LINE,':' )
      KARR = INDEX(LINE,'->')
      KEQU = INDEX(LINE,'=' )
      IF(KCOL.NE.0) THEN
C----- start of new run case
       READ(LINE(KCOL-3:KCOL-1),*,ERR=80,END=85) IR
C
       IF(IR.LT.1 .OR. IR.GT.NRMAX) THEN
CPROBE  WRITE(*,*) 'RUNGET:  Run case array limit NRMAX exceeded:', IR
        WRITE(*,'(I0,A,I0)') ILINE, ' RANGE ', IR
        IR = 0
        GO TO 10
       ENDIF
C
       NRUN = MAX(NRUN,IR)
C
       RTITLE(IR) = LINE(KCOL+1:80)
       CALL STRIP(RTITLE(IR),NRT)
CPROBE
       WRITE(*,'(I0,A,I0,A)') ILINE, ' CASE ', IR,
     &   ' ['//RTITLE(IR)(1:NRT)//']'
C
      ELSEIF(IR.EQ.0) THEN
C----- keep ignoring lines if valid run case index is not set
CPROBE
       WRITE(*,'(I0,A,I0)') ILINE, ' IGN ', IR
       GO TO 10
C
      ELSEIF(KARR.NE.0 .AND. KEQU.NE.0) THEN
C----- variable/constraint declaration line
CPROBE (VARN, CONN, name lookups and the value read: T181, T182)
       WRITE(*,'(I0,A,I0,A)') ILINE, ' CON ', IR,
     &   ' ['//LINE(1:KARR-1)//'] ['//LINE(KARR+2:KEQU-1)//'] ['
     &   //LINE(KEQU+1:LEN_TRIM(LINE))//']'
C
      ELSEIF(KARR.EQ.0 .AND. KEQU.NE.0) THEN
C----- run case parameter data line
CPROBE (PARN, name lookup and the value read: T181, T182)
       WRITE(*,'(I0,A,I0,A)') ILINE, ' PAR ', IR,
     &   ' ['//LINE(1:KEQU-1)//'] ['
     &   //LINE(KEQU+1:LEN_TRIM(LINE))//']'
CPROBE
      ELSE
       WRITE(*,'(I0,A,I0)') ILINE, ' NONE ', IR
      ENDIF
C
C---- keep reading lines
      GO TO 10
C---- END adapted from avl.f
C
 50   CONTINUE
      WRITE(*,'(A,1X,I0)') 'END', ILINE
      STOP
C
 80   CONTINUE
      WRITE(*,'(I0,A,I0)') ILINE, ' ERR ', IR
      GO TO 10
C
 85   CONTINUE
      WRITE(*,'(I0,A,I0)') ILINE, ' EOF ', IR
      GO TO 10
      END
