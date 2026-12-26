#!/usr/bin/env bash
# Uses the packed app like a person would: opens pictures of every kind, converts, rates, and opens the window.
set -euo pipefail
name=$1; cd "$(dirname "$0")/.."; root=$PWD; rm -rf t; mkdir -p shots t; if command -v unzip > /dev/null; then unzip -q tests/pictures.zip -d t/pictures; else 7z x -y -ot/pictures tests/pictures.zip > /dev/null; fi
case $name in
  windows-*) app="$root/work/Pure Photo Viewer/Pure Photo Viewer.exe" ;;
  macos-*)   app="$root/work/dmg/Pure Photo Viewer.app/Contents/MacOS/pure-photo-viewer" ;;
  linux-*)   app="$root/work/pure-photo-viewer/pure-photo-viewer" ;;
esac
export PPV_DATA="$root/t/data"; case $name in windows-*) PPV_DATA=$(cygpath -w "$PPV_DATA");; esac
cd t; n=$(ls pictures | wc -l); "$app" --check pictures > check.txt; cat check.txt; grep -q "$((n)) opened, 0 not" check.txt
"$app" --check --develop pictures > dev.txt; grep "developed" dev.txt; [[ $(grep -c "developed" dev.txt) -ge 1 ]]
"$app" --convert out --size 800 --format jpg pictures | tee conv.txt; [[ $(ls out | wc -l) == "$n" ]]
for f in png webp tif bmp gif pdf; do "$app" --convert "out-$f" --size 300 --format $f pictures > /dev/null; [[ $(ls out-$f | wc -l) == "$n" ]]; echo "$f ok"; done
"$app" --rate 4 out/*.jpg > rate.txt; [[ $(grep -c ": 4" rate.txt) == "$n" ]]; echo "stars ok"
"$app" --birds VN pictures > birds.txt || { echo "THE BIRD NAMES DO NOT WORK"; exit 1; }; [[ $(wc -l < birds.txt) -ge 1 ]]; echo "bird names ok"
"$app" --get-animals | tee animals.txt; grep -q "animal names ok: true" animals.txt; "$app" --birds VN pictures/photo.heic
export PPV_TEST=1; lg="$root/t/data/log.txt"; rm -f "$lg"
ready() { cat "$lg" 2>/dev/null || true; grep -q "window ready" "$lg" || { echo "THE WINDOW DID NOT OPEN"; exit 1; }; echo "window ok"; }
if [[ $name == linux-* ]]; then xvfb-run -a -s "-screen 0 1400x860x24" bash -c 'openbox & "$0" pictures & p=$!; sleep 9; import -window root "'"$root/shots/$name-1.png"'"; for k in Return i 5 Right Right Escape c Escape s; do xdotool key $k; sleep 1.2; done; import -window root "'"$root/shots/$name-2.png"'"; kill -0 $p; r=$?; kill $p; exit $r' "$app"; ready; exit 0; fi
"$app" pictures & p=$!; sleep 15
if [[ $name == macos-* ]]; then screencapture -x "$root/shots/$name-1.png" || true; kill -0 $p; kill $p; else powershell -NoProfile -Command "Add-Type -A System.Windows.Forms,System.Drawing; \$b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; \$i=New-Object Drawing.Bitmap \$b.Width,\$b.Height; \$g=[Drawing.Graphics]::FromImage(\$i); \$g.CopyFromScreen(0,0,0,0,\$i.Size); \$i.Save('$(cygpath -w "$root/shots/$name-1.png")')" || true; tasklist | grep -i "Pure Photo Viewer"; taskkill //F //IM "Pure Photo Viewer.exe" || true; fi
ready
