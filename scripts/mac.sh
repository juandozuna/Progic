#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=12.0
app=dist/Progic.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
for arch in aarch64 x86_64; do
  cargo build --locked --release --target "$arch-apple-darwin"
done
lipo -create target/{aarch64,x86_64}-apple-darwin/release/progic -output "$app/Contents/MacOS/Progic"
cp icons/icon.icns "$app/Contents/Resources/Progic.icns"
cp scripts/Info.plist "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict --verbose=2 "$app"
"$app/Contents/MacOS/Progic" --self-test
"$app/Contents/MacOS/Progic" --check-studio
ditto -c -k --sequesterRsrc --keepParent "$app" dist/Progic-macOS-universal.zip
