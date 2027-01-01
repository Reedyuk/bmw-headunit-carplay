#!/bin/sh
# Builds the Mac app, zips the synthetic demo log and launches the app.
# Usage: sh Demo/run.sh [--no-launch]
set -eu
cd "$(dirname "$0")/.."

out=/tmp/bmw-studio-demo
mkdir -p "$out"
rm -f "$out/demo-nbt-log.zip"
(cd Demo/nbt-log && zip -q -X "$out/demo-nbt-log.zip" ./*)

pkill -x "BMW Headunit Studio" 2>/dev/null || true

xcodebuild -scheme Studio -destination 'platform=macOS,arch=arm64' \
  CODE_SIGN_IDENTITY=- -derivedDataPath "$out/build" build -quiet

app=$(find "$out/build/Build/Products" -name 'BMW Headunit Studio.app' -maxdepth 3 | head -1)
echo "Demo log: $out/demo-nbt-log.zip"
echo "App:      $app"
printf %s "$out/demo-nbt-log.zip" | pbcopy
[ "${1:-}" = "--no-launch" ] || open "$app" --args --scripted-unit
cat <<EOF

The zip path is on your clipboard. The app window opens now; if it does not
appear, look for it in the Dock.
Scripted unit: Diagnostics > adapter en-sim > 169.254.199.99 > Connect, then the Device tab.
Log: Diagnostics > Open log… > press Cmd-Shift-G, paste (Cmd-V)
  $out/demo-nbt-log.zip
then Preview imported report. Expected findings include
  Root volume • 524288 KiB available
  USB control transfer errors • 3
  iDrive • Controller link reported up
EOF
