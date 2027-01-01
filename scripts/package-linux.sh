#!/usr/bin/env bash
# Copies a release binary into a folder ready to archive for Linux.
#
# Usage: scripts/package-linux.sh <executable> [output-dir]
set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 ]]; then
    echo "usage: $0 <executable> [output-dir]" >&2
    exit 2
fi

exe=$1
out=${2:-dist}
name=$(basename "$exe")
mkdir -p "$out"
cp "$exe" "$out/$name"
cat > "$out/README.txt" <<EOF
$name needs a Vulkan 1.3 driver and the Vulkan loader.
On Debian or Ubuntu: sudo apt install libvulkan1
H.264 playback may also need ffmpeg on PATH.
EOF
echo "wrote $out/$name"
