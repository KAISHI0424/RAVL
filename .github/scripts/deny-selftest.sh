#!/usr/bin/env bash
# T128: check that deny.toml's licence rules bite. Builds a scratch
# workspace whose crate depends (normally, or only for tests) on a local
# crate under a GPL-incompatible licence, and expects
# `cargo deny check licenses` to fail; the same workspace with an MIT
# dependency instead must pass.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

scratch() { # dir licence-of-dependency kind
    mkdir -p "$1/app/src" "$1/dep/src"
    printf '[workspace]\nmembers = ["app", "dep"]\nresolver = "3"\n' > "$1/Cargo.toml"
    printf '[package]\nname = "dep"\nversion = "0.1.0"\nedition = "2024"\nlicense = "%s"\npublish = false\n' "$2" > "$1/dep/Cargo.toml"
    printf '[package]\nname = "app"\nversion = "0.1.0"\nedition = "2024"\nlicense = "GPL-3.0-or-later"\npublish = false\n\n[%s]\ndep = { path = "../dep" }\n' "$3" > "$1/app/Cargo.toml"
    : > "$1/dep/src/lib.rs"
    : > "$1/app/src/lib.rs"
}

deny() { # dir
    cargo deny --config "$ROOT/deny.toml" --manifest-path "$1/Cargo.toml" check licenses > "$1.log" 2>&1
}

fail=0
for kind in dependencies dev-dependencies; do
    for lic in EPL-1.0 CDDL-1.0 GPL-2.0-only "BSD-4-Clause"; do
        d="$TMP/bad-$kind-$lic"
        scratch "$d" "$lic" "$kind"
        if deny "$d"; then
            echo "FAIL: a $lic $kind entry passed cargo deny"
            fail=1
        elif ! grep -q "rejected" "$d.log"; then
            echo "FAIL: a $lic $kind entry failed for another reason:"
            cat "$d.log"
            fail=1
        else
            echo "ok: $lic ($kind) rejected"
        fi
    done
    d="$TMP/good-$kind"
    scratch "$d" MIT "$kind"
    if deny "$d"; then
        echo "ok: MIT ($kind) accepted"
    else
        echo "FAIL: an MIT $kind entry failed cargo deny:"
        cat "$d.log"
        fail=1
    fi
done
exit $fail
