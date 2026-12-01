#!/bin/sh
# 배포용 DMG: Developer ID 서명(hardened runtime) → DMG → 공증 → 스테이플. 사용: make dist
#   MACPACK_SIGN_ID        서명 인증서 (이름 또는 SHA-1). 없으면 키체인의 'Developer ID Application' 하나를 자동 선택
#   MACPACK_NOTARY_PROFILE 공증 인증 정보 이름 (기본 macpack-notary). 처음 한 번 직접 저장:
#     xcrun notarytool store-credentials macpack-notary --apple-id <애플ID> --team-id <팀ID>
set -e
cd "$(dirname "$0")/../.."
PROFILE=${MACPACK_NOTARY_PROFILE:-macpack-notary}

SIGN_ID=${MACPACK_SIGN_ID:-}
if [ -z "$SIGN_ID" ]; then
    IDS=$(security find-identity -v -p codesigning | grep '"Developer ID Application' || true)
    case $(printf '%s' "$IDS" | grep -c .) in
        1) SIGN_ID=$(printf '%s' "$IDS" | awk '{print $2}') ;;
        0) echo "Developer ID Application 인증서가 키체인에 없습니다." >&2; exit 1 ;;
        *) echo "Developer ID Application 인증서가 여러 개입니다. MACPACK_SIGN_ID 로 지정하세요:" >&2; echo "$IDS" >&2; exit 1 ;;
    esac
fi

# 공증 인증 정보가 없으면 빌드 전에 멈춘다
if ! xcrun notarytool history --keychain-profile "$PROFILE" >/dev/null 2>&1; then
    echo "공증 인증 정보 '$PROFILE' 를 쓸 수 없습니다. 처음 한 번 실행하세요:" >&2
    echo "  xcrun notarytool store-credentials $PROFILE --apple-id <애플ID> --team-id <팀ID>" >&2
    exit 1
fi

crates/app/bundle.sh
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/app/Cargo.toml | head -1)
APP=target/release/MacPack.app
DMG=target/release/MacPack-$VERSION.dmg

codesign --force --options runtime --timestamp --sign "$SIGN_ID" "$APP"
codesign --verify --strict --verbose=2 "$APP"

# DMG: 앱 + Applications 바로가기 (끌어서 설치)
STAGE=target/release/dmg
rm -rf "$STAGE" "$DMG"
mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname MacPack -srcfolder "$STAGE" -ov -format UDZO "$DMG"
rm -rf "$STAGE"
codesign --timestamp --sign "$SIGN_ID" "$DMG"

xcrun notarytool submit "$DMG" --keychain-profile "$PROFILE" --wait
xcrun stapler staple "$DMG"
spctl --assess --type open --context context:primary-signature --verbose "$DMG"
echo "만듦: $DMG"
