#!/bin/sh
# Builds target/release/Paceless.app and packs it into target/release/Paceless-<version>.dmg
set -eu

cd "$(dirname "$0")/../.."

version=$(cargo pkgid --package paceless | sed 's/.*@//')
release=target/release
app=$release/Paceless.app
dmg=$release/Paceless-$version.dmg

cargo build --release --package paceless

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$release/paceless" "$app/Contents/MacOS/"
sed "s/VERSION/$version/g" mac/bundle/Info.plist > "$app/Contents/Info.plist"

iconset=$release/Paceless.iconset
rm -rf "$iconset"
mkdir "$iconset"
for size in 16 32 128 256 512; do
    rsvg-convert --width $size --height $size mac/bundle/icon.svg --output "$iconset/icon_${size}x${size}.png"
    rsvg-convert --width $((size * 2)) --height $((size * 2)) mac/bundle/icon.svg --output "$iconset/icon_${size}x${size}@2x.png"
done
iconutil --convert icns "$iconset" --output "$app/Contents/Resources/Paceless.icns"
rm -r "$iconset"

# Ad hoc, without a Developer ID the first launch needs a right click and Open
codesign --force --deep --sign - "$app"

staging=$release/dmg
rm -rf "$staging" "$dmg"
mkdir "$staging"
cp -R "$app" "$staging/"
ln -s /Applications "$staging/Applications"
diskutil image create from --format UDZO --volumeName Paceless "$staging" "$dmg"
rm -r "$staging"

echo "$dmg"
