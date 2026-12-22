#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
app="$PWD/build/full-mac/Huefletch.app"
out="$PWD/build/download"
mkdir -p "$out"
check="$(mktemp -d "$PWD/build/inspection.XXXXXXXX")"
verify_app() {
    local path="$1" exe="$1/Contents/MacOS/HuefletchApp" arch
    test -x "$exe"
    test -s "$path/Contents/Resources/Studio.html"
    test -s "$path/Contents/Resources/Huefletch.lrplugin/Studio.lua"
    test -s "$path/Contents/Resources/Huefletch.lrplugin/Info.lua"
    plutil -lint "$path/Contents/Info.plist"
    codesign --verify --strict --deep --verbose=2 "$path"
    lipo "$exe" -verify_arch arm64 x86_64
    for arch in arm64 x86_64; do
        xcrun nm -arch "$arch" -u "$exe" > "$check/$arch.imports"
        grep -E '(_CGEventTapCreate|_CGEventTapCreateWithOptions)([[:space:]]|$)' "$check/$arch.imports"
        grep -E '_AXIsProcessTrusted(WithOptions)?([[:space:]]|$)' "$check/$arch.imports"
        otool -arch "$arch" -L "$exe" > "$check/$arch.libs"
        grep -F '/CoreMIDI.framework/' "$check/$arch.libs"
        grep -F '/SwiftUI.framework/' "$check/$arch.libs"
    done
    lipo -archs "$exe"
}
verify_app "$app"
archive=Huefletch-Full-Mac-Universal.zip
ditto -c -k --keepParent "$app" "$out/$archive"
ditto -x -k "$out/$archive" "$check/unpacked"
verify_app "$check/unpacked/Huefletch.app"
cmp "$app/Contents/MacOS/HuefletchApp" "$check/unpacked/Huefletch.app/Contents/MacOS/HuefletchApp"
(cd "$out" && shasum -a 256 "$archive" > SHA256SUMS.txt && shasum -a 256 -c SHA256SUMS.txt)

# Keep the ZIP for existing downloads and offer a Finder disk image as well.
version="$(cat VERSION)"
image="Huefletch-$version.dmg"
test "$(plutil -extract HuefletchVersion raw "$app/Contents/Info.plist")" = "$version"
test "$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")" = "${version%%-*}"
diff -qr Lightroom/Huefletch.lrplugin "$app/Contents/Resources/Huefletch.lrplugin"
mkdir -p "$check/disk" "$check/mounted"
ditto "$app" "$check/disk/Huefletch.app"
ln -s /Applications "$check/disk/Applications"
hdiutil create -ov -fs HFS+ -format UDZO -volname "Huefletch $version" \
    -srcfolder "$check/disk" "$out/$image"
hdiutil verify "$out/$image"
hdiutil attach -readonly -nobrowse -mountpoint "$check/mounted" "$out/$image"
trap 'hdiutil detach "$check/mounted"' EXIT
verify_app "$check/mounted/Huefletch.app"
test "$(readlink "$check/mounted/Applications")" = /Applications
cmp "$app/Contents/MacOS/HuefletchApp" "$check/mounted/Huefletch.app/Contents/MacOS/HuefletchApp"
diff -qr Lightroom/Huefletch.lrplugin "$check/mounted/Huefletch.app/Contents/Resources/Huefletch.lrplugin"
hdiutil detach "$check/mounted"
trap - EXIT
(cd "$out" && shasum -a 256 "$image" > "$image.sha256" && shasum -a 256 -c "$image.sha256")
