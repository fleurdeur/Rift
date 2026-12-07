#!/usr/bin/env bash
# Build release-signed APKs from an already-built jniLibs tree.
# RIFT_ABIS defaults to arm64-v8a; use "arm64-v8a armeabi-v7a x86_64 x86".
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
: "${ANDROID_HOME:?Set ANDROID_HOME}"
: "${ANDROID_JAR:?Set ANDROID_JAR to platforms/android-35/android.jar}"
: "${JAVA_HOME:?Set JAVA_HOME}"
BUILD_TOOLS="${ANDROID_BUILD_TOOLS:-$ANDROID_HOME/build-tools/35.0.0}"
KEYSTORE="${RIFT_KEYSTORE:-$HOME/.rift-release/rift-release.jks}"
KEY_ALIAS="${RIFT_KEY_ALIAS:-rift}"

# Never fall back to a debug key. Prefer an explicit password, otherwise read
# the local password file created with the release keystore.
if [ -n "${RIFT_KEYSTORE_PASS:-}" ]; then
  KS_PASS="$RIFT_KEYSTORE_PASS"
else
  PASS_FILE="${RIFT_KEYSTORE_PASS_FILE:-$HOME/.rift-release/password.txt}"
  test -f "$PASS_FILE" || {
    echo "Missing release keystore password file: $PASS_FILE" >&2
    exit 1
  }
  KS_PASS="$(cat "$PASS_FILE")"
fi
KEY_PASS="${RIFT_KEY_PASS:-$KS_PASS}"
test -f "$KEYSTORE" || {
  echo "Missing release keystore: $KEYSTORE" >&2
  exit 1
}

AAPT2="$BUILD_TOOLS/aapt2"
ZIPALIGN="$BUILD_TOOLS/zipalign"
SIGNER="$BUILD_TOOLS/apksigner"
# Windows ships apksigner as a .bat wrapper without the executable bit that
# file systems from Linux would set.
if [ ! -x "$SIGNER" ] && [ -f "$SIGNER.bat" ]; then
  SIGNER="$SIGNER.bat"
fi

ABIS="${RIFT_ABIS:-arm64-v8a}"
rm -rf target/pkg
for abi in $ABIS; do
  case "$abi" in
    arm64-v8a|armeabi-v7a|x86_64|x86) ;;
    *) echo "Unsupported ABI: $abi" >&2; exit 1 ;;
  esac
  test -f "jniLibs/$abi/libriff.so" || {
    echo "Missing jniLibs/$abi/libriff.so; build it first." >&2
    exit 1
  }
  mkdir -p "target/pkg/lib/$abi"
  cp "jniLibs/$abi/libriff.so" "target/pkg/lib/$abi/"
done
rm -f target/res.zip target/base.apk target/aligned.apk target/Rift.apk

"$AAPT2" compile --dir android/res -o target/res.zip
"$AAPT2" link -o target/base.apk \
  -I "$ANDROID_JAR" --manifest AndroidManifest.xml -R target/res.zip \
  --min-sdk-version 26 --target-sdk-version 35 --auto-add-overlay -0 arsc

# Add native libs so resources.arsc and existing entries stay exactly as aapt2
# wrote them (stored + aligned); `jar uf` rewrites the archive. Info-ZIP is
# missing from some Windows Git installs, so fall back to Python's zipfile.
add_native_libs() {
  local apk="$1" root="$2"
  if command -v zip >/dev/null 2>&1; then
    (cd "$root" && zip -q -r "$apk" lib)
    return
  fi
  local py
  py="$(command -v python3 || command -v python || true)"
  test -n "$py" || { echo "Neither zip nor python found for APK assembly" >&2; exit 1; }
  "$py" - "$apk" "$root" <<'PY'
import os, sys, zipfile
apk, root = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(apk, "a") as z:
    for dirpath, _, files in os.walk(os.path.join(root, "lib")):
        for name in files:
            path = os.path.join(dirpath, name)
            info = zipfile.ZipInfo(os.path.relpath(path, root).replace(os.sep, "/"))
            info.compress_type = zipfile.ZIP_STORED
            info.external_attr = 0o644 << 16
            with open(path, "rb") as fh:
                z.writestr(info, fh.read())
PY
}

cp target/base.apk target/Rift-merged.apk
add_native_libs "$ROOT/target/Rift-merged.apk" "$ROOT/target/pkg"

"$ZIPALIGN" -f -P 16 4 target/Rift-merged.apk target/aligned.apk

"$SIGNER" sign \
  --ks "$KEYSTORE" --ks-pass "pass:$KS_PASS" \
  --ks-key-alias "$KEY_ALIAS" --key-pass "pass:$KEY_PASS" \
  --out target/Rift.apk target/aligned.apk || {
    echo "Signing failed" >&2
    exit 1
  }

"$SIGNER" verify --print-certs target/Rift.apk || {
  echo "apksigner verify FAILED — refusing to ship this APK" >&2
  exit 1
}
"$ZIPALIGN" -c -P 16 4 target/Rift.apk || {
  echo "zipalign check FAILED" >&2
  exit 1
}
"$AAPT2" dump badging target/Rift.apk | head -3

if [ -n "${RIFT_VERSION:-}" ]; then
  SUFFIX="$(echo "$ABIS" | tr ' ' '-')"
  [ "$(echo $ABIS | wc -w)" -gt 1 ] && SUFFIX="universal"
  cp target/Rift.apk "target/Rift-${RIFT_VERSION}-${SUFFIX}.apk"
  ls -lh target/Rift.apk "target/Rift-${RIFT_VERSION}-${SUFFIX}.apk"
else
  ls -lh target/Rift.apk
fi
