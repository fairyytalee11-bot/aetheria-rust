# Build steps for AETHERIA (Rust for Android)

This page has every step needed to build the APK. You can use GitHub Actions (no setup) or build on your own Linux machine.

- Source and build steps: <https://github.com/fairyytalee11-bot/aetheria-rust>
- Direct APK download: <https://github.com/fairyytalee11-bot/aetheria-rust/releases/latest/download/Aetheria-rust.apk>
- Releases page: <https://github.com/fairyytalee11-bot/aetheria-rust/releases>
- Actions page: <https://github.com/fairyytalee11-bot/aetheria-rust/actions>

## Option A - Build with GitHub Actions (no setup on your PC)

1. Open <https://github.com/fairyytalee11-bot/aetheria-rust/actions>.
2. Select **Build Android APK** in the left list.
3. Click **Run workflow**, keep the branch as `main`, and click the green **Run workflow** button.
4. Wait for the run to finish. It takes about 3 to 6 minutes on a clean runner.
5. Download the APK in one of these ways:
   - From the run page: scroll to **Artifacts** and click **Aetheria-rust-apk**.
   - From the direct link: <https://github.com/fairyytalee11-bot/aetheria-rust/releases/latest/download/Aetheria-rust.apk>
   - From the releases page: <https://github.com/fairyytalee11-bot/aetheria-rust/releases>

The workflow file is [`.github/workflows/android.yml`](.github/workflows/android.yml). It runs on every push to `main`, on every published release, and on manual dispatch.

What the workflow does:

1. Checks out the repository.
2. Installs Java 17 (Temurin).
3. Installs Rust stable with the `aarch64-linux-android` and `x86_64-linux-android` targets.
4. Installs the Android command-line tools, platform 35, build-tools 35.0.0 and NDK 27.2.12479018.
5. Runs the five host gameplay tests: `cargo test --test gameplay`.
6. Runs `./build-android.sh` to make `dist/Aetheria-rust.apk`.
7. Uploads the APK as a workflow artifact.
8. On a release, or when you set `release_tag` in manual dispatch, attaches the APK to the GitHub release.

### Make a new release from GitHub Actions

1. Open **Actions -> Build Android APK -> Run workflow**.
2. Set `release_tag` to a new tag, for example `v1.0.5`.
3. Click **Run workflow**. When the run finishes, the release and APK asset appear on the Releases page.

## Option B - Build on Ubuntu 24.04 or Debian 12

These are the same steps the workflow runs. Use a 64-bit x86_64 Linux machine with at least 4 GB RAM and 6 GB free disk space.

### 1. Install system packages

```bash
sudo apt-get update
sudo apt-get install -y openjdk-17-jdk curl unzip zip git build-essential ca-certificates
```

Check Java:

```bash
java -version
```

### 2. Install Rust and the Android targets

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"
rustc --version
rustup target add aarch64-linux-android x86_64-linux-android
```

`aarch64-linux-android` is for Android phones. `x86_64-linux-android` is optional and is used by emulators and x86 tablets.

### 3. Install the Android command-line tools

```bash
export ANDROID_HOME="$HOME/android-sdk"
mkdir -p "$ANDROID_HOME/cmdline-tools"
curl -fL -o /tmp/cmdline-tools.zip https://dl.google.com/android/repository/commandlinetools-linux-11076708_latest.zip
unzip -q /tmp/cmdline-tools.zip -d "$ANDROID_HOME/cmdline-tools"
mv "$ANDROID_HOME/cmdline-tools/cmdline-tools" "$ANDROID_HOME/cmdline-tools/latest"
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$PATH"
sdkmanager --version
```

### 4. Install the Android platform, build-tools and NDK

```bash
yes | sdkmanager --licenses
sdkmanager "platform-tools" "platforms;android-35" "build-tools;35.0.0" "ndk;27.2.12479018"
export NDK_HOME="$ANDROID_HOME/ndk/27.2.12479018"
```

Check that the compiler wrapper exists:

```bash
ls "$NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang"
```

### 5. Set the environment variables

```bash
export JAVA_HOME="$(dirname "$(dirname "$(readlink -f "$(command -v java)")")")"
export ANDROID_HOME="$HOME/android-sdk"
export NDK_HOME="$ANDROID_HOME/ndk/27.2.12479018"
export PATH="$JAVA_HOME/bin:$HOME/.cargo/bin:$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$PATH"
```

The build script uses these variables. If you skip them, it tries `/tmp/android-sdk`, the newest NDK under it, and `/tmp/jdk17`.

### 6. Get the source and build

Clone the repository, or download the ZIP from the green **Code** button on GitHub and unpack it:

```bash
git clone https://github.com/fairyytalee11-bot/aetheria-rust.git
cd aetheria-rust
chmod +x build-android.sh
./build-android.sh
```

The script does these steps:

1. `cargo build --release --lib --target aarch64-linux-android` with the NDK clang linker.
2. `cargo build --release --lib --target x86_64-linux-android` when that target is installed.
3. `aapt2 compile --dir res -o build/apk/res.zip`.
4. `aapt2 link` with `AndroidManifest.xml`, the compiled resources and `android-35/android.jar`.
5. Adds `lib/arm64-v8a/libaetheria.so` and `lib/x86_64/libaetheria.so` to the APK.
6. `zipalign -f 4` aligns the APK.
7. Copies the development signing key from `signing/aetheria-dev.keystore` to `build/aetheria-dev.keystore`. If no key is found, it creates a new one.
8. `apksigner sign` writes the signed APK to `dist/Aetheria-rust.apk`.
9. `apksigner verify --verbose` checks the signature.

Result: `dist/Aetheria-rust.apk` (about 0.7 MB).

### 7. Check the APK (optional)

```bash
export BT="$ANDROID_HOME/build-tools/35.0.0"
"$BT/aapt2" dump badging dist/Aetheria-rust.apk | head -12
"$BT/zipalign" -c -P 16 4 dist/Aetheria-rust.apk
"$BT/apksigner" verify --verbose --print-certs dist/Aetheria-rust.apk
unzip -l dist/Aetheria-rust.apk
```

Expected results:

- Package `com.aetheria.rust`, label `AETHERIA`, version 1.0.5.
- Minimum SDK 26 (Android 8.0), target SDK 35.
- `native-code: 'arm64-v8a' 'x86_64'`.
- `Verifies` and valid v2 and v3 signatures.
- `zipalign` prints no errors and exits with status 0.

### 8. Install and test on a phone (optional)

1. On the phone, open **Settings -> About phone** and tap **Build number** seven times to enable Developer options.
2. Open **Developer options** and enable **USB debugging**.
3. Connect the phone by USB and accept the debugging prompt.

```bash
adb devices
adb install -r dist/Aetheria-rust.apk
adb shell am start -n com.aetheria.rust/android.app.NativeActivity
adb logcat -s AETHERIA:V AndroidRuntime:E
```

If the app starts, you should see `AETHERIA native activity started` and `window attached: WxH` in logcat.

## Signing key for publishing

The build script uses the development key in `signing/aetheria-dev.keystore` (copied to `build/aetheria-dev.keystore`) with password `aetheria`. Keep this file so new builds can install over older builds. Do not use it for a real store release. To use your own key, sign the aligned APK yourself:

```bash
keytool -genkeypair -keystore my-release.keystore -alias aetheria -keyalg RSA -keysize 2048 -validity 10000
"$ANDROID_HOME/build-tools/35.0.0/apksigner" sign --ks my-release.keystore --out Aetheria-release.apk build/apk/aligned.apk
"$ANDROID_HOME/build-tools/35.0.0/apksigner" verify --verbose Aetheria-release.apk
```

Keep the keystore and its passwords safe. Android needs the same key for every update of an installed app.

## Common problems

| Problem | Fix |
| --- | --- |
| `aarch64-linux-android26-clang: not found` | Set `NDK_HOME` to the NDK folder that contains `toolchains/llvm/prebuilt/linux-x86_64/bin`. Install NDK 27.2.12479018 with `sdkmanager`. |
| `Could not find aapt2` or `platforms/android-35/android.jar` | Install `platforms;android-35` and `build-tools;35.0.0` with `sdkmanager`. The script expects build-tools 35.0.0. |
| `no non-system Android target installed` or target not installed | Run `rustup target add aarch64-linux-android x86_64-linux-android`. |
| `ANDROID_HOME` or license errors | Run `yes | sdkmanager --licenses`, then install the packages again. |
| `zip: command not found` | Install `zip` with your package manager. |
| Build fails with out-of-memory | Use a machine with more RAM, or close other programs. The release build uses link-time optimization. |

## What is not verified

The build and the five host tests pass. The APK has a valid signature and the expected manifest. The game was **not** run on a physical Android phone while this repository was made, because the build environment had no hardware acceleration for an emulator. Please install it on a phone and report any problems on the repository Issues page.
