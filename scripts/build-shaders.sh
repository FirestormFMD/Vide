#!/usr/bin/env bash
# Compiles the GLSL shaders in crates/vide-vulkan/shaders to SPIR-V.
#
# Usage: scripts/build-shaders.sh [--check]
#   --check  fail if the committed SPIR-V differs from a fresh build.
#
# Requires glslang 16.7.0 on PATH (or in $GLSLANG) so output is reproducible.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
dir="$root/crates/vide-vulkan/shaders"
glslang="${GLSLANG:-glslang}"

out="$dir"
if [ "${1:-}" = "--check" ]; then
    out="$(mktemp -d)"
    trap 'rm -rf "$out"' EXIT
fi

status=0
for src in "$dir"/*.vert "$dir"/*.frag; do
    name="$(basename "$src").spv"
    "$glslang" -V --target-env vulkan1.3 --quiet "$src" -o "$out/$name"
    if [ "$out" != "$dir" ] && ! cmp -s "$out/$name" "$dir/$name"; then
        echo "$name is out of date; run scripts/build-shaders.sh" >&2
        status=1
    fi
done
exit $status
