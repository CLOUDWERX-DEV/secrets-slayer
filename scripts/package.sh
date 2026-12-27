#!/bin/sh
# Packs a finished build up for a release.
#
#     scripts/package.sh rust|blood PROGRAM VERSION PLATFORM [OUT]
#
# PLATFORM is something like linux-x86_64 or macos-aarch64. Every system gets a .tar.gz, Linux gets an AppImage and a .deb
# on top of that, and every file gets a .sha256 next to it. Needs dpkg-deb for the .deb and downloads appimagetool.
set -eu

kind=$1 program=$2 version=$3 platform=$4 out=${5:-dist}
top=$(cd "$(dirname "$0")/.." && pwd)
name="secrets-slayer-$kind-$version-$platform"
case $kind in
  rust) title="Secrets Slayer" package=secrets-slayer other=secrets-slayer-blood ;;
  blood) title="Secrets Slayer (Blood)" package=secrets-slayer-blood other=secrets-slayer ;;
  *) echo "rust or blood, not $kind" >&2; exit 1 ;;
esac
mkdir -p "$out"
out=$(cd "$out" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

desktop() {
  cat <<EOF
[Desktop Entry]
Type=Application
Name=$title
Comment=Finds the secrets in your coding chat logs and turns them into X's
Exec=slayer
Icon=secrets-slayer
Terminal=true
Categories=Utility;Security;
EOF
}

mkdir "$work/$name"
cp "$program" "$work/$name/slayer"
chmod 755 "$work/$name/slayer"
cp "$top/README.md" "$top/LICENSE" "$top/CHANGELOG.md" "$work/$name"
[ "$kind" = rust ] || cp "$top/blood/README.md" "$work/$name/BLOOD.md"
[ "$kind" = rust ] || cp "$top/blood/c/zstd/LICENSE" "$work/$name/LICENSE-zstd"
tar czf "$out/$name.tar.gz" -C "$work" "$name"

case $platform in linux-*)
  arch=${platform#linux-}
  app="$work/app"
  mkdir -p "$app/usr/bin"
  cp "$work/$name/slayer" "$app/usr/bin/slayer"
  cp "$top/assets/icon.png" "$app/secrets-slayer.png"
  desktop > "$app/secrets-slayer.desktop"
  printf '#!/bin/sh\nexec "$(dirname "$(readlink -f "$0")")/usr/bin/slayer" "$@"\n' > "$app/AppRun"
  chmod 755 "$app/AppRun"
  curl -fsSL -o "$work/appimagetool" "https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-$arch.AppImage"
  chmod 755 "$work/appimagetool"
  ARCH=$arch "$work/appimagetool" --appimage-extract-and-run --no-appstream "$app" "$out/$name.AppImage"

  if command -v dpkg-deb > /dev/null; then
    deb="$work/deb"
    mkdir -p "$deb/DEBIAN" "$deb/usr/bin" "$deb/usr/share/applications" "$deb/usr/share/pixmaps" "$deb/usr/share/doc/$package"
    cp "$work/$name/slayer" "$deb/usr/bin/slayer"
    cp "$top/assets/icon.png" "$deb/usr/share/pixmaps/secrets-slayer.png"
    cp "$top/LICENSE" "$deb/usr/share/doc/$package/copyright"
    desktop > "$deb/usr/share/applications/$package.desktop"
    case $arch in x86_64) debarch=amd64 ;; aarch64) debarch=arm64 ;; esac
    libs="libc6 (>= 2.35)"
    [ "$kind" = blood ] || libs="$libs, libgcc-s1"
    cat > "$deb/DEBIAN/control" <<EOF
Package: $package
Version: ${version#v}
Architecture: $debarch
Maintainer: CLOUDWERX LAB <mail@cloudwerxlab.com>
Depends: $libs
Conflicts: $other
Section: utils
Priority: optional
Homepage: https://github.com/CLOUDWERX-DEV/secrets-slayer
Description: Finds the secrets in your coding chat logs and turns them into X's
EOF
    dpkg-deb --root-owner-group --build "$deb" "$out/$name.deb"
  fi
  ;;
esac

cd "$out"
for f in "$name".*; do
  case $f in *.sha256) continue ;; esac
  if command -v sha256sum > /dev/null; then sha256sum "$f" > "$f.sha256"; else shasum -a 256 "$f" > "$f.sha256"; fi
done
ls -l "$out"
