#!/bin/bash
# Makes Pinpoint.app and Pinpoint-macos.zip from the two programs cargo built.
set -euo pipefail
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app=dist/Pinpoint.app/Contents
rm -rf dist/Pinpoint.app dist/icon.iconset
mkdir -p "$app/MacOS" "$app/Resources" dist/icon.iconset
lipo -create -output "$app/MacOS/pinpoint" target/{aarch64,x86_64}-apple-darwin/release/pinpoint
for s in 16 32 128 256; do
  sips -z $s $s docs/logo.png --out "dist/icon.iconset/icon_${s}x${s}.png" >/dev/null
done
iconutil -c icns dist/icon.iconset -o "$app/Resources/pinpoint.icns"
rm -rf dist/icon.iconset
cat > "$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleName</key><string>Pinpoint</string>
	<key>CFBundleIdentifier</key><string>io.github.oncexdev.pinpoint</string>
	<key>CFBundleExecutable</key><string>pinpoint</string>
	<key>CFBundleIconFile</key><string>pinpoint</string>
	<key>CFBundlePackageType</key><string>APPL</string>
	<key>CFBundleShortVersionString</key><string>$version</string>
	<key>CFBundleVersion</key><string>$version</string>
	<key>LSMinimumSystemVersion</key><string>11.0</string>
	<key>LSUIElement</key><true/>
	<key>NSHighResolutionCapable</key><true/>
	<key>NSHumanReadableCopyright</key><string>Copyright (c) 2026 ONCExDEV. Apache License 2.0.</string>
</dict>
</plist>
PLIST
# Signed without an Apple account: macOS asks once before opening it.
codesign --force --sign - dist/Pinpoint.app
codesign --verify --strict dist/Pinpoint.app
ditto -ck --keepParent dist/Pinpoint.app dist/Pinpoint-macos.zip
