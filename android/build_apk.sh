#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SDK="${ANDROID_HOME:-/opt/android-sdk}"
NDK="${SDK}/ndk/28.2.13676358/toolchains/llvm/prebuilt/linux-x86_64/bin"
BT="${SDK}/build-tools/35.0.0"
PLATFORM="${SDK}/platforms/android-34/android.jar"

BUILD_DIR="${ROOT}/target/android-apk"
OUT_APK="${ROOT}/dist/aizbik-android-arm64.apk"
KEYSTORE="${HOME}/.config/aizbik/android-release.jks"
KEY_PASS="aizbik_release_key"

mkdir -p "${BUILD_DIR}/classes" "${BUILD_DIR}/res/mipmap-xxxhdpi" "${BUILD_DIR}/apk/lib/arm64-v8a" "${ROOT}/dist"

echo "[1/5] Building Rust libaizbik.so (aarch64-linux-android release)..."
CC_aarch64_linux_android="${NDK}/aarch64-linux-android26-clang" \
CXX_aarch64_linux_android="${NDK}/aarch64-linux-android26-clang++" \
AR_aarch64_linux_android="${NDK}/llvm-ar" \
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="${NDK}/aarch64-linux-android26-clang" \
RUSTFLAGS="-C link-arg=-lc++_static -C link-arg=-lc++abi" \
cargo build --manifest-path "${ROOT}/Cargo.toml" --lib --release --target aarch64-linux-android

echo "[2/5] Compiling thin Java wrapper..."
cp "${ROOT}/assets/icon.png" "${BUILD_DIR}/res/mipmap-xxxhdpi/ic_launcher.png"
"${BT}/aapt2" compile --dir "${BUILD_DIR}/res" -o "${BUILD_DIR}/res.zip"
"${BT}/aapt2" link \
  -I "${PLATFORM}" \
  --manifest "${ROOT}/android/AndroidManifest.xml" \
  -o "${BUILD_DIR}/base.apk" \
  "${BUILD_DIR}/res.zip"

javac -source 11 -target 11 -cp "${PLATFORM}" -d "${BUILD_DIR}/classes" \
  "${ROOT}/android/src/ru/korsany/aizbik/MainActivity.java" \
  "${ROOT}/android/src/ru/korsany/aizbik/VkLoginActivity.java" \
  "${ROOT}/android/src/ru/korsany/aizbik/YandexLoginActivity.java" \
  "${ROOT}/android/src/ru/korsany/aizbik/YtmLoginActivity.java" \
  "${ROOT}/android/src/ru/korsany/aizbik/PlaybackService.java" \
  "${ROOT}/android/src/ru/korsany/aizbik/ApkFileProvider.java"

echo "[3/5] Converting Java classes to DEX..."
"${BT}/d8" --min-api 26 --lib "${PLATFORM}" --output "${BUILD_DIR}" \
  $(find "${BUILD_DIR}/classes" -name '*.class')

echo "[4/5] Packaging APK..."
cp "${BUILD_DIR}/base.apk" "${BUILD_DIR}/unsigned.apk"
cp "${ROOT}/target/aarch64-linux-android/release/libaizbik.so" "${BUILD_DIR}/apk/lib/arm64-v8a/libaizbik.so"
cp "${BUILD_DIR}/classes.dex" "${BUILD_DIR}/apk/classes.dex"
(cd "${BUILD_DIR}/apk" && zip -q -r "${BUILD_DIR}/unsigned.apk" classes.dex lib/)

"${BT}/zipalign" -f 4 "${BUILD_DIR}/unsigned.apk" "${BUILD_DIR}/aligned.apk"

echo "[5/5] Signing APK..."
if [ ! -f "${KEYSTORE}" ]; then
  mkdir -p "$(dirname "${KEYSTORE}")"
  keytool -genkeypair -v -keystore "${KEYSTORE}" -alias aizbik \
    -keyalg RSA -keysize 2048 -validity 10000 \
    -storepass "${KEY_PASS}" -keypass "${KEY_PASS}" \
    -dname "CN=AIzbik, OU=AIzbik, O=Korsany, L=Samara, C=RU"
fi

"${BT}/apksigner" sign \
  --ks "${KEYSTORE}" \
  --ks-key-alias aizbik \
  --ks-pass "pass:${KEY_PASS}" \
  --key-pass "pass:${KEY_PASS}" \
  --out "${OUT_APK}" \
  "${BUILD_DIR}/aligned.apk"

ls -lh "${OUT_APK}"
