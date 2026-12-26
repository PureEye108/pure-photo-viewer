#!/usr/bin/env bash
# Builds the download for one system. Usage: package.sh <name> <cargo target>
#   names: windows-x64 windows-arm64 macos-apple macos-intel linux-x64 linux-arm64
set -euo pipefail
name=$1; target=$2; cd "$(dirname "$0")/.."
ver=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); bin=target/$target/release/pure-photo-viewer; out=$PWD/dist; rm -rf work; mkdir -p work "$out"
# the names of the birds belong to every download: a separate file beside the program (GPL-3), made once and kept at release v1.4.2
birds() { mkdir -p "$1"; if [[ ! -s birds.ppv ]]; then curl -fL --retry 6 -sS -o birds.ppv https://github.com/PureEye108/pure-photo-viewer/releases/download/v1.4.2/bird-names.ppv; fi
  local s; s=$( (sha256sum birds.ppv 2>/dev/null || shasum -a 256 birds.ppv) | cut -c1-64); [[ "$s" == 3e77b40b2b5017cb9843ceda3519d352ded0a7fc9e02f59cd4fad910f5c5369d ]] || { echo "wrong bird file"; exit 1; }; cp birds.ppv "$1/bird-names.ppv"; }
extras() { mkdir -p "$1"; cp licenses/* "$1/"; cp LICENSE "$1/PurePhotoViewer-MIT.txt"; cp THIRD-PARTY-NOTICES.md "$1/"; cp vendor/LibRaw/LICENSE.LGPL "$1/LibRaw-LGPL.txt"; cp vendor/LibRaw/LICENSE.CDDL "$1/LibRaw-CDDL.txt"; cp vendor/LibRaw/COPYRIGHT "$1/LibRaw-COPYRIGHT.txt"; }
case $name in
  windows-*)
    d="work/Pure Photo Viewer"; mkdir -p "$d"; cp $bin.exe "$d/Pure Photo Viewer.exe"; sed 's/$/\r/' GUIDE.txt > "$d/README.txt"; extras "$d/licenses"; birds "$d"
    (cd work && 7z a -tzip -mx=9 "$out/PurePhotoViewer-$ver-$name.zip" "Pure Photo Viewer" > /dev/null) ;;
  linux-*)
    d="work/pure-photo-viewer"; mkdir -p "$d"; cp $bin "$d/"; cp GUIDE.txt "$d/README.txt"; cp assets/icon.png "$d/"; extras "$d/licenses"; birds "$d"
    tar czf "$out/PurePhotoViewer-$ver-$name.tar.gz" -C work pure-photo-viewer
    a=work/AppDir; mkdir -p $a/usr/bin $a/usr/share/icons/hicolor/256x256/apps; cp $bin $a/usr/bin/; extras $a/usr/share/doc/pure-photo-viewer; birds $a/usr/bin
    cp assets/icon.png $a/pure-photo-viewer.png; cp assets/icon.png $a/usr/share/icons/hicolor/256x256/apps/pure-photo-viewer.png; ln -s usr/bin/pure-photo-viewer $a/AppRun
    printf '[Desktop Entry]\nType=Application\nName=Pure Photo Viewer\nComment=Look at photos quickly, rate and edit them\nComment[vi]=Xem ảnh nhanh, chấm sao và chỉnh sửa\nExec=pure-photo-viewer %%f\nIcon=pure-photo-viewer\nCategories=Graphics;Viewer;Photography;\nMimeType=image/jpeg;image/png;image/gif;image/webp;image/tiff;image/bmp;image/heif;image/avif;image/jxl;image/svg+xml;image/x-nikon-nef;image/x-canon-cr2;image/x-canon-cr3;image/x-sony-arw;image/x-adobe-dng;image/x-fuji-raf;inode/directory;\nTerminal=false\n' > $a/pure-photo-viewer.desktop
    m=$(uname -m); curl -fL --retry 4 -sS -o work/ait https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$m.AppImage; chmod +x work/ait; ARCH=$m work/ait --appimage-extract-and-run $a "$out/PurePhotoViewer-$ver-$name.AppImage" > /dev/null ;;
  macos-*)
    a="work/dmg/Pure Photo Viewer.app/Contents"; mkdir -p "$a/MacOS" "$a/Resources"; cp $bin "$a/MacOS/"; extras "$a/Resources/licenses"; birds "$a/Resources"
    i=work/icon.iconset; mkdir $i; for s in 16 32 128 256 512; do sips -z $s $s assets/icon-1024.png --out $i/icon_${s}x$s.png > /dev/null; sips -z $((s*2)) $((s*2)) assets/icon-1024.png --out $i/icon_${s}x$s@2x.png > /dev/null; done; iconutil -c icns $i -o "$a/Resources/icon.icns"
    cat > "$a/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Pure Photo Viewer</string><key>CFBundleDisplayName</key><string>Pure Photo Viewer</string>
<key>CFBundleIdentifier</key><string>io.github.pureeye108.purephotoviewer</string><key>CFBundleExecutable</key><string>pure-photo-viewer</string>
<key>CFBundleIconFile</key><string>icon</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>$ver</string><key>CFBundleVersion</key><string>$ver</string>
<key>LSMinimumSystemVersion</key><string>12.0</string><key>NSHighResolutionCapable</key><true/><key>LSApplicationCategoryType</key><string>public.app-category.photography</string>
<key>CFBundleLocalizations</key><array><string>en</string><string>vi</string><string>fr</string><string>es</string><string>de</string></array>
</dict></plist>
P
    # no Apple certificate: signed only for this computer's own check ("ad hoc")
    codesign --force -s - "work/dmg/Pure Photo Viewer.app"; codesign --verify --strict "work/dmg/Pure Photo Viewer.app"
    cp GUIDE.txt work/dmg/README.txt; ln -s /Applications work/dmg/Applications
    # the disk image tool is sometimes busy: try again, then try the older way; without a file this step fails
    d="$out/PurePhotoViewer-$ver-$name.dmg"
    for t in 1 2 3 4 5 6; do rm -f "$d"; hdiutil create -volname "Pure Photo Viewer" -srcfolder work/dmg -ov -format UDZO "$d" && break; echo "disk image: attempt $t failed"; hdiutil info | grep "/dev/disk" || true; sleep 20; done
    if [[ ! -s "$d" ]]; then rm -f work/h.dmg "$d"; hdiutil makehybrid -hfs -hfs-volume-name "Pure Photo Viewer" -o work/h.dmg work/dmg; hdiutil convert work/h.dmg -format UDZO -o "$d"; fi
    [[ -s "$d" ]]; hdiutil verify -quiet "$d" ;;
esac
ls -la "$out"
