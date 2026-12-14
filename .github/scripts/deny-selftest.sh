#!/usr/bin/env bash
# T128: check that deny.toml's licence rules bite. Builds a scratch
# workspace whose crate depends (normally, or only for tests) on a local
# crate under a GPL-incompatible licence, and expects
# `cargo deny check licenses` to fail; the same workspace with an MIT
# dependency instead must pass.
#
# T814: a dependency with a known advisory (smallvec 1.6.0,
# RUSTSEC-2021-0003) only warns through deny-advisories.sh in its
# pull-request mode (warn) and fails in its main and weekly mode (block);
# the licence rules fail a pull request whatever the advisories do.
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

# T814: advisories warn on pull requests and block on main and weekly.
d="$TMP/advisory"
scratch "$d" MIT dependencies
printf 'smallvec = "=1.6.0"\n' >> "$d/app/Cargo.toml"
adv() { # mode
    "$ROOT/.github/scripts/deny-advisories.sh" "$1" --config "$ROOT/deny.toml" \
        --manifest-path "$d/Cargo.toml" > "$d-$1.log" 2>&1
}
if adv warn && grep -q '^::warning title=cargo deny advisories::' "$d-warn.log" \
    && grep -q 'RUSTSEC-2021-0003' "$d-warn.log"; then
    echo "ok: an advisory only warns in pull-request mode"
else
    echo "FAIL: the advisory did not give a warning in pull-request mode:"
    cat "$d-warn.log"
    fail=1
fi
if ! adv block && grep -q 'RUSTSEC-2021-0003' "$d-block.log"; then
    echo "ok: an advisory fails in main and weekly mode"
else
    echo "FAIL: the advisory did not fail in main and weekly mode:"
    cat "$d-block.log"
    fail=1
fi
exit $fail
