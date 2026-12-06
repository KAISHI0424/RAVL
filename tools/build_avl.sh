#!/usr/bin/env bash
# Build the pinned reference AVL with gfortran on Linux.
#
# Usage: tools/build_avl.sh [avl-version]      (default: 3.52)
#
# The source in reference/avl-<version>/ is never touched: it is copied to
# reference/build/avl-<version>/ (git-ignored) and built there, because AVL's
# Makefiles write into its src/ folder. The result is
#   reference/build/avl-<version>/bin/avl
# and a stable link reference/build/avl pointing to it.
#
# Missing build tools (gfortran, make, libX11 headers) are installed with apt.
set -euo pipefail

VER="${1:-3.52}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$ROOT/reference/avl-$VER"
OUT="$ROOT/reference/build"
WORK="$OUT/avl-$VER"

[ -d "$SRC" ] || { echo "error: $SRC not found" >&2; exit 1; }

need=()
command -v gfortran >/dev/null || need+=(gfortran)
command -v make >/dev/null || need+=(make)
[ -f /usr/include/X11/Xlib.h ] || need+=(libx11-dev)
if [ ${#need[@]} -gt 0 ]; then
    echo "Installing: ${need[*]}"
    SUDO=""
    [ "$(id -u)" -ne 0 ] && SUDO="sudo"
    $SUDO apt-get update -qq
    $SUDO apt-get install -y -qq --no-install-recommends "${need[@]}"
fi

rm -rf "$WORK"
mkdir -p "$OUT"
cp -r "$SRC" "$WORK"
LOG="$OUT/build-$VER.log"
: > "$LOG"

echo "Building plot library..."
make -C "$WORK/plotlib" gfortranDP >>"$LOG" 2>&1
echo "Building EISPACK..."
make -C "$WORK/eispack" -f Makefile.gfortran >>"$LOG" 2>&1
echo "Building AVL..."
# The Makefile's X11 path (/opt/X11/lib) is for macOS; on Linux the linker finds libX11 itself.
make -C "$WORK/bin" -f Makefile.gfortranDP avl PLTLIB="-lX11" >>"$LOG" 2>&1 \
    || { echo "error: AVL build failed, see $LOG" >&2; tail -20 "$LOG" >&2; exit 1; }

ln -sfn "avl-$VER/bin/avl" "$OUT/avl"
echo "Built $WORK/bin/avl (log: $LOG)"
