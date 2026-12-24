#!/usr/bin/env bash
# T2841: record the plots AVL itself draws, as its PostScript hardcopies, into
# tests/data/plots/<sample>/, for the tests of the VS Code extension's plots:
#   trefftz-y.ps, trefftz-z.ps, trefftz-trace.ps  OPER's T (aplottp.f PLOTTP)
#   trefftz-numbers.ps, trefftz-trace-numbers.ps  the same with the surface numbers (N)
#   trefftz-limits.ps                             without cl_perp and downwash (P, D),
#                                                 with limits typed (L)
#   trefftz-limits-ai.ps                          the same limits with both curves
#   roots.ps                                      MODE's P (aplotmd.f PLEMAP)
#   roots-overlay.ps                              the same with the roots of
#                                                 tests/data/plots/plane/overlay.eig (D)
#   geometry-<item>.ps                            OPER's G (aplotvl.f PLOTGEOM)
#                                                 with that item alone switched on
#   whole-<item>.ps                               the same without the hidden-line
#                                                 removal (O, H); -legs has the chord
#                                                 lines, bound and trailing legs from
#                                                 another view (V)
#   geometry-numbers.ps, whole-numbers.ps         the numbers of surfaces, strips,
#                                                 vortices and bodies (O, LN, LS, LV,
#                                                 LB), hidden behind surfaces and not
#   geometry-some.ps, whole-some.ps               the same numbers with the axes, the
#                                                 bound legs and the loading, without
#                                                 surfaces 1 and 5 and the body (S)
#   geometry-flow.ps, whole-flow.ps               the axes and an off-body flow survey
#                                                 of 5 by 4 points behind the wing with
#                                                 their numbers (OPER's OB: G, P, LO)
# all with run case 1 solved.
#
# Usage: tools/run_avl_plots.sh [avl-version]
# Needs the AVL built by tools/build_avl.sh, and xvfb-run (AVL opens a window
# before it writes a hardcopy). Exit code: 0 on success, 1 when AVL failed or
# a plot is missing.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VER="${1:-3.52}"
RUNS="$ROOT/reference/avl-$VER/runs"
AVL="$ROOT/reference/build/avl-$VER/bin/avl"
OUT="$ROOT/tests/data/plots"
[ -x "$AVL" ] || { echo "error: $AVL not built; run tools/build_avl.sh $VER" >&2; exit 1; }

# The keys of each plot, from OPER with run case 1 solved. PLOTGEOM's switches
# start with the chord lines, bound legs and axes on (avl.f PLPARS), so CH, BO
# and AX turn those off.
declare -A KEYS=(
    [trefftz-y]='t\nh\n\n'
    [trefftz-z]='t\nz\nh\n\n'
    [trefftz-trace]='t\nt\nh\n\n'
    [trefftz-numbers]='t\nn\nh\n\n'
    [trefftz-trace-numbers]='t\nn\nt\nh\n\n'
    [trefftz-limits]='t\np\nd\nl\n-4 6 2.5\n-0.2 0.6 0.4\nh\n\n'
    [trefftz-limits-ai]='t\nl\n-4 6 2.5\n-0.2 0.6 0.4\nh\n\n'
    [geometry-outline]='g\nch\nbo\nax\nh\n\n'
    [geometry-chord]='g\nbo\nax\nh\n\n'
    [geometry-bound]='g\nch\nax\nh\n\n'
    [geometry-axes]='g\nch\nbo\nh\n\n'
    [geometry-camber]='g\nch\nbo\nax\nca\nh\n\n'
    [geometry-points]='g\nch\nbo\nax\ncn\nh\n\n'
    [geometry-trailing]='g\nch\nbo\nax\ntr\nh\n\n'
    [geometry-normals]='g\nch\nbo\nax\nno\nh\n\n'
    [geometry-loading]='g\nch\nbo\nax\nlo\nh\n\n'
    [geometry-numbers]='g\no\nln\nls\nlv\nlb\n\nch\nbo\nax\nh\n\n'
    [whole-numbers]='g\no\nh\nln\nls\nlv\nlb\n\nch\nbo\nax\nh\n\n'
    [geometry-some]='g\no\nln\nls\nlv\nlb\n\nch\nlo\ns\n-1\n-5\n-101\n\nh\n\n'
    [whole-some]='g\no\nh\nln\nls\nlv\nlb\n\nch\nlo\ns\n-1\n-5\n-101\n\nh\n\n'
    [geometry-flow]='ob\ng\n60 -20 -5\n60 20 -5\n60 20 10\n60 -20 10\n5\n4\np\no\nlo\n\nch\nbo\nh\n\n\n'
    [whole-flow]='ob\ng\n60 -20 -5\n60 20 -5\n60 20 10\n60 -20 10\n5\n4\np\no\nh\nlo\n\nch\nbo\nh\n\n\n'
    [whole-legs]='g\no\nh\n\nax\ntr\nv\n30 40\nh\n\n'
    [whole-axes]='g\no\nh\n\nch\nbo\nh\n\n'
    [whole-camber]='g\no\nh\n\nch\nbo\nax\nca\nh\n\n'
    [whole-points]='g\no\nh\n\nch\nbo\nax\ncn\nh\n\n'
    [whole-normals]='g\no\nh\n\nch\nbo\nax\nno\nh\n\n'
    [whole-loading]='g\no\nh\n\nch\nbo\nax\nlo\nh\n\n'
)
declare -A PLOTS=(
    [vanilla]="trefftz-y trefftz-z trefftz-trace geometry-outline geometry-chord geometry-bound geometry-axes geometry-camber geometry-points geometry-trailing geometry-normals geometry-loading whole-legs whole-axes whole-camber whole-points whole-normals whole-loading geometry-numbers whole-numbers"
    [plane]="trefftz-y trefftz-trace trefftz-numbers trefftz-trace-numbers trefftz-limits trefftz-limits-ai roots roots-overlay"
    [bd]="trefftz-y trefftz-z trefftz-trace roots geometry-outline geometry-axes geometry-loading whole-legs whole-axes whole-camber whole-points whole-normals whole-loading geometry-numbers whole-numbers geometry-some whole-some geometry-flow whole-flow"
)

STATUS=0
plot() { # SAMPLE NAME KEYS
    local work
    work="$(mktemp -d)"
    cp "$RUNS"/*.dat "$RUNS/$1".* "$work/"
    [ ! -f "$OUT/$1/overlay.eig" ] || cp "$OUT/$1/overlay.eig" "$work/"
    printf "$3" > "$work/keys"
    (cd "$work" && timeout 120 xvfb-run -a "$AVL" "$1" < keys > avl.log 2>&1) || { echo "$1 $2: AVL failed" >&2; STATUS=1; }
    if [ -s "$work/plot.ps" ]; then
        mkdir -p "$OUT/$1"
        # The title line is padded with blanks to 256 columns.
        sed 's/[[:space:]]*$//' "$work/plot.ps" > "$OUT/$1/$2.ps"
    else
        echo "missing: $1/$2.ps" >&2
        STATUS=1
    fi
    rm -rf "$work"
}
for s in vanilla plane bd; do
    for p in ${PLOTS[$s]}; do
        if [ "$p" = roots ]; then
            plot "$s" roots 'mode\nn\np\nh\n\nquit\n'
        elif [ "$p" = roots-overlay ]; then
            plot "$s" "$p" 'mode\nn\nd\noverlay.eig\np\nh\n\nquit\n'
        else
            plot "$s" "$p" "oper\nx\n${KEYS[$p]}\nquit\n"
        fi
    done
done
exit "$STATUS"
