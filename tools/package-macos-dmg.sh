#!/usr/bin/env bash
# Build Sketchy.app (via package-macos.sh) and wrap it in a UDZO .dmg under dist/.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

SKIP_BUILD=0
NOTARIZE=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --skip-build) SKIP_BUILD=1; shift ;;
    --notarize) NOTARIZE=1; shift ;;
    -h|--help)
      echo "Usage: $0 [--skip-build] [--notarize]"
      echo "  Produces dist/SketchRust-<version>-macos-arm64.dmg (+ .sha256)."
      echo "  --notarize uses the Apple credentials described in docs/MACOS.md."
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      exit 1
      ;;
  esac
done

if [[ "$NOTARIZE" -eq 1 ]]; then
  for name in APPLE_CERTIFICATE_BASE64 APPLE_CERTIFICATE_PASSWORD \
      APPLE_NOTARY_KEY APPLE_NOTARY_KEY_ID APPLE_NOTARY_ISSUER_ID; do
    if [[ -z "${!name:-}" ]]; then
      echo "Missing $name; see docs/MACOS.md" >&2
      exit 1
    fi
  done
fi

VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)"
if [[ -z "${VERSION}" ]]; then
  echo "version not found in Cargo.toml" >&2
  exit 1
fi

APP="dist/macos/Sketchy.app"
(
  unset APPLE_CERTIFICATE_BASE64 APPLE_CERTIFICATE_PASSWORD APPLE_NOTARY_KEY APPLE_NOTARY_KEY_ID APPLE_NOTARY_ISSUER_ID
  if [[ "$SKIP_BUILD" -eq 1 ]]; then
    bash ./tools/package-macos.sh --skip-build
  else
    bash ./tools/package-macos.sh
  fi
)

test -d "$APP"

STAGE="$(mktemp -d "${TMPDIR:-/tmp}/sketch-macos-dmg.XXXXXX")"
CREDENTIALS_DIR=""
cleanup() {
  if [[ -n "$CREDENTIALS_DIR" ]]; then
    security delete-keychain "$SIGNING_KEYCHAIN" >/dev/null 2>&1 || true
    rm -rf "$CREDENTIALS_DIR"
  fi
  rm -rf "$STAGE"
}
trap cleanup EXIT

if [[ "$NOTARIZE" -eq 1 ]]; then
  CREDENTIALS_DIR="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/sketch-macos-signing.XXXXXX")"
  SIGNING_KEYCHAIN="$CREDENTIALS_DIR/signing.keychain-db"
  KEYCHAIN_PASSWORD="$(openssl rand -hex 32)"
  printf '%s' "$APPLE_CERTIFICATE_BASE64" | base64 -D > "$CREDENTIALS_DIR/certificate.p12"
  printf '%s\n' "$APPLE_NOTARY_KEY" > "$CREDENTIALS_DIR/notary.p8"
  security create-keychain -p "$KEYCHAIN_PASSWORD" "$SIGNING_KEYCHAIN"
  security set-keychain-settings -lut 3600 "$SIGNING_KEYCHAIN"
  security unlock-keychain -p "$KEYCHAIN_PASSWORD" "$SIGNING_KEYCHAIN"
  security import "$CREDENTIALS_DIR/certificate.p12" -f pkcs12 -k "$SIGNING_KEYCHAIN" \
    -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
  security set-key-partition-list -S apple-tool:,apple: -s -k "$KEYCHAIN_PASSWORD" "$SIGNING_KEYCHAIN" >/dev/null
  rm -f "$CREDENTIALS_DIR/certificate.p12"
  unset APPLE_CERTIFICATE_BASE64 APPLE_CERTIFICATE_PASSWORD APPLE_NOTARY_KEY KEYCHAIN_PASSWORD

  SIGNING_IDENTITY="$(security find-identity -v -p codesigning "$SIGNING_KEYCHAIN" \
    | awk '/"Developer ID Application: / { print $2 }')"
  if [[ ! "$SIGNING_IDENTITY" =~ ^[0-9A-Fa-f]{40}$ ]]; then
    echo 'Expected exactly one valid Developer ID Application identity in the signing certificate.' >&2
    exit 1
  fi

  codesign --force --options runtime --timestamp --sign "$SIGNING_IDENTITY" --keychain "$SIGNING_KEYCHAIN" "$APP"
  codesign --verify --deep --strict --verbose=2 "$APP"
fi

cp -R "$APP" "$STAGE/"

mkdir -p dist
DMG_NAME="SketchRust-${VERSION}-macos-arm64.dmg"
DMG_PATH="dist/${DMG_NAME}"
rm -f "$DMG_PATH" "${DMG_PATH}.sha256"

# Compressed read-only image; double-click → drag .app to Applications (or run in place).
hdiutil create \
  -volname "Sketchy" \
  -srcfolder "$STAGE" \
  -ov \
  -format UDZO \
  "$DMG_PATH"

if [[ "$NOTARIZE" -eq 1 ]]; then
  codesign --timestamp --sign "$SIGNING_IDENTITY" --keychain "$SIGNING_KEYCHAIN" \
    --identifier com.propertyhackers.sketchrust.dmg "$DMG_PATH"

  notary_auth=(--key "$CREDENTIALS_DIR/notary.p8" --key-id "$APPLE_NOTARY_KEY_ID" --issuer "$APPLE_NOTARY_ISSUER_ID")
  result="$CREDENTIALS_DIR/notarization.json"
  if xcrun notarytool submit "$DMG_PATH" "${notary_auth[@]}" --wait --timeout 30m --output-format json > "$result" \
      && [[ "$(jq -r '.status // empty' "$result")" == Accepted ]]; then
    cat "$result"
  else
    cat "$result" >&2
    submission_id="$(jq -r '.id // empty' "$result" || true)"
    if [[ -n "$submission_id" ]]; then
      xcrun notarytool log "$submission_id" "${notary_auth[@]}" >&2 || true
    fi
    echo 'Apple notarization did not return Accepted.' >&2
    exit 1
  fi

  xcrun stapler staple "$DMG_PATH"
  xcrun stapler validate "$DMG_PATH"
  codesign --verify --strict --verbose=2 "$DMG_PATH"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG_PATH"
fi

shasum -a 256 "$DMG_PATH" | awk '{print $1 "  '"$DMG_NAME"'"}' >"${DMG_PATH}.sha256"

echo "Packaged: $DMG_PATH"
echo "Checksum: ${DMG_PATH}.sha256"
file "$DMG_PATH"
