#!/bin/bash
# Build a signed, standalone AETHERIA APK with Rust and the Android SDK tools.
# Requirements: Rust target aarch64-linux-android, Android SDK (platform 35,
# build-tools 35.0.0), Android NDK r27+, and JDK 17+.
# Set ANDROID_HOME, NDK_HOME and JAVA_HOME if they are not already in your PATH.
set -euo pipefail
cd "$(dirname "$0")"

ANDROID_HOME="${ANDROID_HOME:-/tmp/android-sdk}"
NDK_HOME="${NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* 2>/dev/null | sort -V | tail -1)}"
JAVA_HOME="${JAVA_HOME:-/tmp/jdk17}"
BUILD_TOOLS="$ANDROID_HOME/build-tools/35.0.0"
PLATFORM_JAR="$ANDROID_HOME/platforms/android-35/android.jar"
TOOLCHAIN="$NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
export PATH="$JAVA_HOME/bin:$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$TOOLCHAIN/aarch64-linux-android26-clang"
export CC_aarch64_linux_android="$TOOLCHAIN/aarch64-linux-android26-clang"
export AR_aarch64_linux_android="$TOOLCHAIN/llvm-ar"
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$TOOLCHAIN/x86_64-linux-android26-clang"
export CC_x86_64_linux_android="$TOOLCHAIN/x86_64-linux-android26-clang"
export AR_x86_64_linux_android="$TOOLCHAIN/llvm-ar"

if [ ! -f "$TOOLCHAIN/aarch64-linux-android26-clang" ]; then
  echo "Android NDK not found. Set ANDROID_HOME and NDK_HOME." >&2
  exit 1
fi

# ARM64 is used by phones; x86_64 is included for emulators and x86 tablets.
ABIS="arm64-v8a"
cargo build --release --lib --target aarch64-linux-android
if rustup target list --installed 2>/dev/null | grep -q x86_64-linux-android; then
  cargo build --release --lib --target x86_64-linux-android
  ABIS="arm64-v8a x86_64"
fi

OUT="build/apk"
DIST="dist"
rm -rf "$OUT"
mkdir -p "$OUT" "$DIST"

"$BUILD_TOOLS/aapt2" compile --dir res -o "$OUT/res.zip"
"$BUILD_TOOLS/aapt2" link -o "$OUT/base.apk" \
  -I "$PLATFORM_JAR" --manifest AndroidManifest.xml "$OUT/res.zip" \
  --min-sdk-version 26 --target-sdk-version 35 --version-code 19 --version-name 1.0.18

for abi in $ABIS; do
  case "$abi" in
    arm64-v8a) so="target/aarch64-linux-android/release/libaetheria.so" ;;
    x86_64) so="target/x86_64-linux-android/release/libaetheria.so" ;;
  esac
  mkdir -p "$OUT/stage/lib/$abi"
  cp "$so" "$OUT/stage/lib/$abi/libaetheria.so"
done
( cd "$OUT/stage" && zip -q -u -r "../base.apk" lib )

"$BUILD_TOOLS/zipalign" -f 4 "$OUT/base.apk" "$OUT/aligned.apk"

KEYSTORE="build/aetheria-dev.keystore"
if [ ! -f "$KEYSTORE" ] && [ -f "signing/aetheria-dev.keystore" ]; then
  cp "signing/aetheria-dev.keystore" "$KEYSTORE"
fi
if [ ! -f "$KEYSTORE" ]; then
  keytool -genkeypair -keystore "$KEYSTORE" -alias aetheria -keyalg RSA -keysize 2048 \
    -validity 10000 -storepass aetheria -keypass aetheria \
    -dname "CN=Aetheria, OU=Games, O=Freebuff, C=US" >/dev/null 2>&1
fi
"$BUILD_TOOLS/apksigner" sign --ks "$KEYSTORE" --ks-key-alias aetheria \
  --ks-pass pass:aetheria --key-pass pass:aetheria --v4-signing-enabled false \
  --out "$DIST/Aetheria-rust.apk" "$OUT/aligned.apk"
"$BUILD_TOOLS/apksigner" verify --verbose "$DIST/Aetheria-rust.apk" > "$OUT/verify.txt"
sed -n '1,5p' "$OUT/verify.txt"
ls -lh "$DIST/Aetheria-rust.apk"
