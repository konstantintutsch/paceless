#!/bin/sh
# Runs on the website's server once `just deploy` copied a release into its releases directory, the
# directory first, then the version: points the downloads at the release, announces it to the apps
# in release.json and removes the files of other versions
set -eu

cd "$1"
version=$2

# The website's /download/<system> serves these links, e.g. Paceless.dmg
for file in "Paceless-$version.dmg" "Paceless-$version-linux-x86_64.tar.gz" "Paceless-$version-windows-x86_64.zip"; do
    test -f "$file"
    link=$(printf '%s' "$file" | sed "s/-$version//")
    ln -sfn "$file" "$link"
    ln -sfn "$file.minisig" "$link.minisig"
done

# Written last and replaced at once, so apps only see a version whose files are there
printf '{"version":"%s"}\n' "$version" > release.json.new
mv release.json.new release.json

for file in Paceless-*; do
    case $file in
        "Paceless-$version".* | "Paceless-$version"-*) ;;
        Paceless-linux-* | Paceless-windows-*) ;;
        *) rm -- "$file" ;;
    esac
done
