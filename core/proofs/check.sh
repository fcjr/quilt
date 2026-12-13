#!/bin/sh
set -eu
cd "$(dirname "$0")"
version=$(sed 's|^leanprover/lean4:v||' lean-toolchain)
case "$(lean --version)" in
    "Lean (version $version,"*) ;;
    *) echo "Expected Lean $version from lean-toolchain" >&2; exit 1 ;;
esac
rows=$(mktemp)
trap 'rm -f "$rows"' EXIT
if ! lean -DwarningAsError=true --run Share.lean >"$rows"; then
    cat "$rows" >&2
    exit 1
fi
diff -u Transitions.txt "$rows"
