#!/bin/sh
# Builds the Linux app for the platform in $1, by default linux/amd64, and the Windows app for
# x86_64 in Docker as target/release/Paceless-<version>-linux-<architecture>.tar.gz and
# target/release/Paceless-<version>-windows-x86_64.zip, which the website offers and the apps update from.
# Signs both with the minisign key in PACELESS_SIGNING_KEY, by default ~/.minisign/paceless.key
set -eu

cd "$(dirname "$0")/../.."

version=$(cargo pkgid --package paceless | sed 's/.*@//')
release=target/release
key=${PACELESS_SIGNING_KEY:-$HOME/.minisign/paceless.key}
platform=${1:-linux/amd64}
case "$platform" in
    linux/amd64) architecture=x86_64 ;;
    linux/arm64) architecture=aarch64 ;;
    *) echo "Unsupported platform $platform, use linux/amd64 or linux/arm64" >&2; exit 1 ;;
esac
linux=$release/Paceless-$version-linux-$architecture.tar.gz
windows=$release/Paceless-$version-windows-x86_64.zip

docker build --platform "$platform" --file app/bundle/Dockerfile --build-arg PACELESS_SERVER \
    --output "type=local,dest=$release" .

minisign -S -s "$key" -t "Paceless $version" -m "$linux" "$windows"
# Fails if the key does not belong to the public key of the release
minisign -V -q -p app/bundle/minisign.pub -m "$linux"

echo "$linux"
echo "$windows"
