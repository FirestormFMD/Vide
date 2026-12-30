#!/usr/bin/env bash
# Wraps a Vide executable in a macOS app bundle that carries the Vulkan loader
# and the KosmicKrisp driver.
#
# Usage: VULKAN_SDK=~/VulkanSDK/<version>/macOS scripts/bundle-macos.sh <executable> [output-dir]
set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 ]]; then
    echo "usage: $0 <executable> [output-dir]" >&2
    exit 2
fi
: "${VULKAN_SDK:?set VULKAN_SDK to the macOS directory of the Vulkan SDK}"

exe=$1
out=${2:-.}
name=$(basename "$exe")
loader="$VULKAN_SDK/lib/libvulkan.1.dylib"
driver="$VULKAN_SDK/lib/libvulkan_kosmickrisp.dylib"
manifest="$VULKAN_SDK/share/vulkan/icd.d/libkosmickrisp_icd.json"

for file in "$exe" "$loader" "$driver" "$manifest"; do
    if [[ ! -f $file ]]; then
        echo "missing file: $file" >&2
        exit 1
    fi
done

app="$out/$name.app"
contents="$app/Contents"
if [[ -e $app ]]; then
    echo "$app already exists; remove it first" >&2
    exit 1
fi
mkdir -p "$contents/MacOS" "$contents/Frameworks" "$contents/Resources/vulkan/icd.d"

cp "$exe" "$contents/MacOS/$name"
# -L copies the real file behind the SDK's symlink.
cp -L "$loader" "$contents/Frameworks/libvulkan.1.dylib"
cp -L "$driver" "$contents/Frameworks/libvulkan_kosmickrisp.dylib"
chmod u+w "$contents/Frameworks/"*.dylib

# The path is relative to the manifest inside the bundle.
sed -E 's#"library_path"[[:space:]]*:[[:space:]]*"[^"]*"#"library_path": "../../../Frameworks/libvulkan_kosmickrisp.dylib"#' \
    "$manifest" > "$contents/Resources/vulkan/icd.d/libkosmickrisp_icd.json"
grep -q '../../../Frameworks/libvulkan_kosmickrisp.dylib' \
    "$contents/Resources/vulkan/icd.d/libkosmickrisp_icd.json"

cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>$name</string>
    <key>CFBundleIdentifier</key><string>dev.vide.${name//_/-}</string>
    <key>CFBundleName</key><string>$name</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
    <key>LSMinimumSystemVersion</key><string>26.0</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# Ad-hoc signature for local testing. Distribution needs a Developer ID.
if command -v codesign >/dev/null; then
    codesign --force --sign - "$contents/Frameworks/"*.dylib
    codesign --force --sign - "$app"
fi

echo "$app"
