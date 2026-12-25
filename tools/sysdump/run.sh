#!/usr/bin/env bash
# System-matrix dump (T374): builds a copy of the pinned AVL whose MODE
# menu prints the matrices of its S (SYSMAT) and SC (APPMAT, with the
# apparent mass) commands at full precision (tools/sysdump/patch.py adds
# only print statements), runs, for each run case i of <case>.run, the
# session "MODE, i, S, SC" after AVL's start-up (which reads <case>.mass and
# <case>.run), and writes reference/outputs/<case>/sys.txt:
#   # comment lines
#   SYS <run case> <NSYS> <NCONTROL>
#   STATE <ALFA> <BETA> <VINF(1:3)> <WROT(1:3)>   (T839: as EXEC left them)
#   REF <UNITL> <SREF> <CREF> <BREF> <XYZREF(1:3)>
#   DELCON <DELCON(1..NCONTROL)>
#   PARVAL <PARVAL(1..IPTOT, run case)>
#   AMASS <k> <AMASS(k,1:3)>,  AINER <k> <AINER(k,1:3)>   (k = 1..3)
#   FTOT <CFTOT(1:3)> <CMTOT(1:3)>
#   FTOTU <iu> <CFTOT_U(1:3,iu)> <CMTOT_U(1:3,iu)>   (iu = 1..6)
#   FTOTD <n> <CFTOT_D(1:3,n)> <CMTOT_D(1:3,n)>     (every control)
#   ASYS <i> <ASYS(i,1..NSYS)>        (SYSMAT, every row)
#   BSYS <i> <BSYS(i,1..NCONTROL)>
#   RSYS <i> <RSYS(i)>
#   APPSTATE, APPREF, ..., APPFTOTD   (T339: the state rows again, as
#                                      SC's own EXEC left them)
#   AAPP <i> ..., BAPP <i> ..., RAPP <i> ...   (the same from APPMAT)
# Values are AVL's own (without SYSSHO's sign changes), ES25.16E3. It also
# writes reference/outputs/<case>/sys-text.txt (T849): for each S and SC
# command, a line "# S run case N" or "# SC run case N", then the text
# SYSSHO printed (a blank line, the column names, NSYS rows) as AVL wrote
# it. A run
# case SYSMAT refuses (no speed, mass or inertia) is listed in a comment
# line, "# run case N skipped: AVL computed no system (<AVL's messages>)",
# and has no rows; a sample whose every run case is refused gets no file.
#
# Usage: tools/sysdump/run.sh [--ver 3.52] [--design "K VALUE"] <case>...
#   --design (T2986): before MODE, OPER sets design variable K (from 1) with
#   its DE command and runs X for each run case; may be given more than
#   once. The output is then tests/data/modedesign/<case>.txt, with the
#   keystrokes in <case>.keys, and no text of SYSSHO.
#   (default: every sample with a .mass file but allegro: plane b737 supra
#   bd bd2 bdc supergee supra0 suprad. allegro has no .run file, so its
#   default run case has no speed: AVL's SYSMAT refuses it and SYSSHO then
#   prints with an undefined NSYS, which crashes AVL or prints garbage.)
# Needs gfortran, make and the X11 headers (tools/build_avl.sh installs
# them). Exit code 1 if the build or a run fails.
set -euo pipefail

VER=3.52
CASES=()
DESIGNS=()
while [ $# -gt 0 ]; do
    case "$1" in
        --ver) VER="$2"; shift 2 ;;
        --design) DESIGNS+=("$2"); shift 2 ;;
        *) CASES+=("$1"); shift ;;
    esac
done
[ ${#CASES[@]} -gt 0 ] || CASES=(plane b737 supra bd bd2 bdc supergee supra0 suprad)

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SRC="$ROOT/reference/avl-$VER"
WORK="$ROOT/reference/build/avl-sys-$VER"
AVL="$WORK/bin/avl"
PATCH="$ROOT/tools/sysdump/patch.py"

if [ ! -x "$AVL" ] || [ "$PATCH" -nt "$AVL" ] || [ "$0" -nt "$AVL" ]; then
    rm -rf "$WORK"
    mkdir -p "$(dirname "$WORK")"
    cp -r "$SRC" "$WORK"
    python3 "$PATCH" "$WORK/src/amode.f"
    LOG="$WORK.log"
    : > "$LOG"
    make -C "$WORK/plotlib" gfortranDP >>"$LOG" 2>&1
    make -C "$WORK/eispack" -f Makefile.gfortran >>"$LOG" 2>&1
    make -C "$WORK/bin" -f Makefile.gfortranDP avl PLTLIB="-lX11" >>"$LOG" 2>&1 \
        || { echo "error: sysdump build failed, see $LOG" >&2; tail -20 "$LOG" >&2; exit 1; }
fi

STATUS=0
for CASE in "${CASES[@]}"; do
    RUN="$(mktemp -d)"
    cp -r "$SRC/runs/." "$RUN/"
    # Without a .run file AVL starts with one default run case.
    NRUN=1
    if [ -f "$RUN/$CASE.run" ]; then
        NRUN=$(grep -c '^ Run case' "$RUN/$CASE.run")
    fi
    {
        if [ ${#DESIGNS[@]} -gt 0 ]; then
            printf 'oper\nde\n'
            printf '%s\n' "${DESIGNS[@]}"
            printf '\n'
            for I in $(seq 1 "$NRUN"); do
                printf '%s\nx\n' "$I"
            done
            printf '\n'
        fi
        printf 'mode\n'
        for I in $(seq 1 "$NRUN"); do
            printf '%s\ns\n\nsc\n\n' "$I"
        done
        printf '\nquit\n'
    } > "$RUN/keys.txt"
    set +e
    (cd "$RUN" && GFORTRAN_UNBUFFERED_ALL=y timeout 300 "$AVL" "$CASE.avl" < keys.txt > avl.log 2>&1)
    RC=$?
    set -e
    N=$(grep -c '^ SYSCASE' "$RUN/avl.log" || true)
    if [ "$RC" -eq 0 ] && [ "$N" -eq $((2 * NRUN)) ]; then
        OUT="$ROOT/reference/outputs/$CASE/sys.txt"
        ABOUT="T374): MODE, S and SC per run case"
        if [ ${#DESIGNS[@]} -gt 0 ]; then
            OUT="$ROOT/tests/data/modedesign/$CASE.txt"
            cp "$RUN/keys.txt" "$ROOT/tests/data/modedesign/$CASE.keys"
            ABOUT="T2986): OPER with DE's design variables ${DESIGNS[*]}, X per run case, then MODE, S and SC per run case"
        fi
        {
            echo "# AVL $VER system matrices of $CASE (tools/sysdump/run.sh, $ABOUT"
            awk '
                # SYSMAT and APPMAT refuse a run case without speed, mass or
                # inertia: AVL prints why, then "Eigenmodes not computed".
                /^ \*\* Zero / { msg = msg "; " substr($0, 5) ; next }
                /^ Eigenmodes not computed for run case/ { refused = 1; next }
                /^ SYSCASE/ {
                    app = ($2 == "SC")
                    skip = refused
                    if (refused && !app) {
                        print "# run case " substr($0, 13, 4) + 0 " skipped: AVL computed no system (" substr(msg, 3) ")"
                    }
                    refused = 0
                    msg = ""
                    if (!app && !skip) print "SYS", $3, $4, $5
                    next
                }
                skip { next }
                /^ SYS(STATE|REF|DELCON|PARVAL|AMASS|AINER|FTOT|FTOTU|FTOTD)( |$)/ {
                    $1 = (app ? "APP" : "") substr($1, 4)
                    print
                    next
                }
                /^ SYS[ABR] / {
                    key = substr($1, 4, 1)
                    $1 = (app ? key "APP" : key "SYS")
                    print
                }' "$RUN/avl.log"
        } > "$OUT"
        if [ ${#DESIGNS[@]} -gt 0 ]; then
            echo "$CASE: $OUT ($NRUN run cases)"
            rm -rf "$RUN"
            continue
        fi
        TEXT="$ROOT/reference/outputs/$CASE/sys-text.txt"
        awk '
            /^ Eigenmodes not computed for run case/ { refused = 1; next }
            /^ SYSCASE/ {
                skip = refused
                refused = 0
                nsys = $4 + 0
                if (!skip) print "# " $2 " run case " $3 + 0
                next
            }
            grab > 0 { print; grab--; next }
            !skip && $1 == "SYSR" && $2 + 0 == nsys { grab = nsys + 2 }
        ' "$RUN/avl.log" > "$TEXT"
        if ! grep -q '^SYS ' "$OUT"; then
            echo "$CASE: no run case has a system, no sys.txt written:" >&2
            grep '^# run case' "$OUT" >&2
            rm -f "$OUT" "$TEXT"
            rm -rf "$RUN"
            continue
        fi
        echo "$CASE: $OUT ($NRUN run cases)"
    else
        echo "$CASE: sysdump failed (exit $RC, $N of $((2 * NRUN)) matrices)" >&2
        tail -5 "$RUN/avl.log" >&2
        STATUS=1
    fi
    rm -rf "$RUN"
done
exit "$STATUS"
