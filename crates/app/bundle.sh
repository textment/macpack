#!/bin/sh
# 릴리스 빌드 → target/release/MacPack.app. 사용: make app
set -e
cd "$(dirname "$0")/../.."
python3 crates/app/gen-licenses.py  # 의존성이 바뀌었을 수 있어 오픈소스 목록 갱신
cargo build -p macpack --release

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/app/Cargo.toml | head -1)
APP=target/release/MacPack.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/MacPack "$APP/Contents/MacOS/MacPack"
cp crates/app/assets/icon.icns "$APP/Contents/Resources/icon.icns"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>MacPack</string>
  <key>CFBundleDisplayName</key><string>MacPack</string>
  <key>CFBundleIdentifier</key><string>com.macpack.MacPack</string>
  <key>CFBundleExecutable</key><string>MacPack</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleLocalizations</key>
  <array>
    <string>en</string><string>ko</string><string>ja</string><string>zh-Hans</string><string>zh-Hant</string>
    <string>es</string><string>de</string><string>fr</string><string>ru</string><string>it</string>
  </array>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# 서명: MACPACK_SIGN_ID → 키체인의 Developer ID Application(하나일 때) → 없으면 ad-hoc.
# Developer ID 로 서명하면 다시 빌드해도 macOS 가 같은 앱으로 보아 폴더 접근 허락 등이 유지된다.
# (ad-hoc 은 빌드마다 다른 앱으로 보인다. 서명이 아예 없으면 Apple Silicon 에서 실행되지 않음)
SIGN_ID=${MACPACK_SIGN_ID:-}
if [ -z "$SIGN_ID" ]; then
    IDS=$(security find-identity -v -p codesigning | grep '"Developer ID Application' || true)
    if [ "$(printf '%s' "$IDS" | grep -c .)" = 1 ]; then
        SIGN_ID=$(printf '%s' "$IDS" | awk '{print $2}')
    else
        SIGN_ID=-
    fi
fi
codesign --force --options runtime --sign "$SIGN_ID" "$APP"
[ "$SIGN_ID" = - ] && echo "ad-hoc 서명 (Developer ID 인증서 없음 또는 여러 개 → MACPACK_SIGN_ID 로 지정)"
echo "만듦: $APP"
