#!/bin/sh
# Builds target/release/Paceless.app and packs it into target/release/Paceless-<version>.dmg and
# target/release/Paceless-<version>.zip, which older apps download from the website as their update.
# Signs both with the minisign key in PACELESS_SIGNING_KEY, by default ~/.minisign/paceless.key
set -eu

cd "$(dirname "$0")/../.."

version=$(cargo pkgid --package paceless | sed 's/.*@//')
release=target/release
app=$release/Paceless.app
dmg=$release/Paceless-$version.dmg
zip=$release/Paceless-$version.zip
key=${PACELESS_SIGNING_KEY:-$HOME/.minisign/paceless.key}

cargo build --release --package paceless

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$release/paceless" "$app/Contents/MacOS/"
sed "s/VERSION/$version/g" app/bundle/Info.plist > "$app/Contents/Info.plist"

iconset=$release/Paceless.iconset
rm -rf "$iconset"
mkdir "$iconset"
for size in 16 32 128 256 512; do
    rsvg-convert --width $size --height $size app/bundle/icon.svg --output "$iconset/icon_${size}x${size}.png"
    rsvg-convert --width $((size * 2)) --height $((size * 2)) app/bundle/icon.svg --output "$iconset/icon_${size}x${size}@2x.png"
done
iconutil --convert icns "$iconset" --output "$app/Contents/Resources/Paceless.icns"
rm -r "$iconset"

# Widget of today's tasks, macOS 14 and newer show widgets on the desktop
widget=$app/Contents/PlugIns/PacelessWidget.appex
mkdir -p "$widget/Contents/MacOS" "$widget/Contents/Resources"
# Like Xcode, it starts in NSExtensionMain, which sets up the extension before the widget's main
swiftc -parse-as-library -application-extension -O -target "$(uname -m)-apple-macos14.0" \
    -Xlinker -e -Xlinker _NSExtensionMain app/widget/Widget.swift -o "$widget/Contents/MacOS/widget"
sed "s/VERSION/$version/g" app/widget/Info.plist > "$widget/Contents/Info.plist"
cp -R app/widget/de.lproj "$widget/Contents/Resources/"

# Ad hoc, without a Developer ID the first launch needs a right click and Open. The widget is
# signed first with its sandbox, the app then seals it.
codesign --force --sign - --entitlements app/widget/widget.entitlements "$widget"
codesign --force --sign - "$app"

# ditto keeps the signature, the app unpacks the update with it
rm -f "$zip"
ditto -c -k --keepParent "$app" "$zip"

staging=$release/dmg
rm -rf "$staging" "$dmg"
mkdir "$staging"
cp -R "$app" "$staging/"
ln -s /Applications "$staging/Applications"
diskutil image create from --format UDZO --volumeName Paceless "$staging" "$dmg"
rm -r "$staging"

# The app only installs an archive whose trusted comment names the version it updates to
minisign -S -s "$key" -t "Paceless $version" -m "$zip" "$dmg"
# Fails if the key does not belong to the public key built into the app
minisign -V -q -p app/bundle/minisign.pub -m "$zip"

echo "$dmg"
echo "$zip"
