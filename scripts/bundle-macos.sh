#!/bin/sh
# Builds Lumencast.app, a real macOS app bundle around the editor, so macOS asks for camera
# access on behalf of Lumencast itself (an unbundled binary started from a terminal is
# attributed to the terminal app, and often gets no prompt at all).
#
#   scripts/bundle-macos.sh              release build -> target/Lumencast.app
#   scripts/bundle-macos.sh --release    the same (release is the default)
#   scripts/bundle-macos.sh --debug      debug build instead
#   scripts/bundle-macos.sh --out DIR    write DIR/Lumencast.app instead of target/
#
# Then: open target/Lumencast.app --args show.ron
#
# docs/guide is copied into Contents/Resources/guide, so Help > User Guide works from the app.
# The sample video clips go into Contents/Resources/videos, and the people models (RTMO-s pose,
# Robust Video Matting fp16 and MediaPipe selfie segmentation, with models/LICENSES.md) into
# Contents/Resources/models when scripts/fetch-models.sh has downloaded them (models are never
# in git; a missing model is reported, and people effects fall back to the blob tracker).
#
# The bundle is assembled in a temporary folder next to the destination and moved into place
# with mv, so a copy that is running right now is never overwritten: the old bundle is moved
# aside to Lumencast.app.old (a still-running old copy keeps working from there).
set -eu

profile=release
root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/target"
while [ $# -gt 0 ]; do
    case "$1" in
        --release) profile=release ;;
        --debug) profile=debug ;;
        --out)
            [ $# -ge 2 ] || { echo "error: --out needs a folder" >&2; exit 1; }
            out=$2
            shift
            ;;
        -h | --help)
            sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *) echo "error: unknown option '$1' (try --help)" >&2; exit 1 ;;
    esac
    shift
done

[ "$(uname -s)" = Darwin ] || { echo "error: this script builds a macOS app bundle; run it on a Mac" >&2; exit 1; }
for tool in cargo codesign iconutil sips plutil; do
    command -v "$tool" >/dev/null 2>&1 || { echo "error: '$tool' was not found" >&2; exit 1; }
done

cd "$root"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
# The command-line tool is built from the same commit as the editor, so the two never
# disagree about which commands exist.
if [ "$profile" = release ]; then
    cargo build --release -p lumencast-app -p lumencast-cli
else
    cargo build -p lumencast-app -p lumencast-cli
fi
binary="$root/target/$profile/lumencast"
[ -x "$binary" ] || { echo "error: $binary was not built" >&2; exit 1; }

mkdir -p "$out"
out=$(cd "$out" && pwd)
staging=$(mktemp -d "$out/.Lumencast-bundle.XXXXXX")
trap 'rm -rf "$staging"' EXIT
app="$staging/Lumencast.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$binary" "$app/Contents/MacOS/lumencast"
# The user guide, for Help > User Guide (the app looks in Contents/Resources/guide first).
cp -R "$root/docs/guide" "$app/Contents/Resources/guide"
# The sample clips offered in Look > Video.
cp -R "$root/crates/lumencast-video/assets/videos" "$app/Contents/Resources/videos"
# The people models (found by lumencast-pose / lumencast-seg in Contents/Resources/models).
mkdir -p "$app/Contents/Resources/models"
for model in rtmo-s-640.onnx rvm-mobilenetv3-fp16.onnx mediapipe-selfie-256.onnx \
    mediapipe-selfie-landscape-144x256.onnx LICENSES.md; do
    if [ -f "$root/models/$model" ]; then
        cp "$root/models/$model" "$app/Contents/Resources/models/"
    else
        echo "note: models/$model is missing (run scripts/fetch-models.sh); people effects will use the blob tracker" >&2
    fi
done

# The icon: docs/logo.svg rendered at 1024 px, then every size iconutil wants.
icon_png="$staging/icon-1024.png"
svg="$root/docs/logo.svg"
if command -v rsvg-convert >/dev/null 2>&1; then
    rsvg-convert -w 1024 -h 1024 "$svg" -o "$icon_png"
elif sips -s format png -Z 1024 "$svg" --out "$icon_png" >/dev/null 2>&1 && [ -s "$icon_png" ]; then
    sips -z 1024 1024 "$icon_png" >/dev/null
else
    qlmanage -t -s 1024 -o "$staging" "$svg" >/dev/null 2>&1
    mv "$staging/logo.svg.png" "$icon_png"
fi
iconset="$staging/Lumencast.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$icon_png" --out "$iconset/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" "$icon_png" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/Lumencast.icns"

cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>Lumencast</string>
    <key>CFBundleDisplayName</key>
    <string>Lumencast</string>
    <key>CFBundleIdentifier</key>
    <string>org.lumencast.editor</string>
    <key>CFBundleExecutable</key>
    <string>lumencast</string>
    <key>CFBundleIconFile</key>
    <string>Lumencast</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$version</string>
    <key>CFBundleVersion</key>
    <string>$version</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>LSMinimumSystemVersion</key>
    <string>12.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSCameraUsageDescription</key>
    <string>Lumencast shows your camera on a surface and lets movement drive the projection.</string>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist" >/dev/null

# Ad-hoc signature: enough for macOS to remember the camera answer for this bundle.
codesign --force --deep -s - "$app"
codesign --verify --deep "$app"

dest="$out/Lumencast.app"
if [ -e "$dest" ]; then
    old="$out/Lumencast.app.old"
    if [ -e "$old" ]; then
        # A running copy keeps the path it was started from in its arguments, so any Lumencast
        # started from this folder may be running from the old bundle: then keep it.
        if pgrep -f "$out/Lumencast.app" >/dev/null 2>&1; then
            old="$out/Lumencast.app.old-$(date +%Y%m%d-%H%M%S)"
        else
            rm -rf "$old"
        fi
    fi
    mv "$dest" "$old"
    echo "moved the previous bundle to $old"
fi
mv "$app" "$dest"
echo "built $dest ($profile, version $version)"
echo "run it with: open \"$dest\" --args show.ron"
