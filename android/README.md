# HKM Display Viewer for Android & Smart TV

Companion Android phone, tablet, and Android/Smart TV viewer for **HKM DISPLAY CONSOLE**. Supports high-speed binary JPEG framing (`0x02`, zero Base64), live 48 kHz stereo UDP PCM audio (`AudioTrack` low-latency mode), built-in APK auto-updates (`UpdateFileProvider`), and full Leanback/D-pad TV support.

- **Replacement APK:** `dist/DisplayViewer-1.1.1.apk` (built & signed locally with the replacement key; gitignored, ready to upload with a SHA-256 digest on GitHub Releases)
- **Package:** `com.displayconsole.viewer` · version `1.1.1` (`versionCode 7`) · label **`HKM Display Viewer`** · min Android 7.0 (API 24) · target API 34
- **Permissions:** `INTERNET`, `ACCESS_NETWORK_STATE`, `ACCESS_WIFI_STATE`, `REQUEST_INSTALL_PACKAGES`

![HKM Display Viewer Android TV banner](docs/tv_banner.png)

## Features

- **Android / Smart TV compatible**: Leanback launcher entry (`LEANBACK_LAUNCHER`), `320x180` `tv_banner.png` (`drawable-xhdpi`), optional touchscreen/Wi-Fi/Leanback hardware feature declarations (works on Ethernet TV boxes without touchscreen), full D-pad focus rings on buttons, inputs, and console rows, initial TV focus on **Scan for consoles**, remote keys (`OK` / `Enter` / `Menu` / `Play-Pause` toggle bar, `Back` disconnects), and sticky immersive fullscreen hiding the header bar while streaming.
- HKM Cobalt & Midnight Slate Blue theme matching **HKM DISPLAY CONSOLE** (`#09111F`, `#0D192D`, `#0F2752`, `#2563EB`, `#38BDF8`) with animated pulsing status dot and fade transitions on the stream panel and control overlay.
- Automatic console discovery on the local network (UDP 29453, reads the announced port).
- Manual console address entry (IP or hostname, optional `:port`), resolved off the UI thread.
- 16-character hex access code (leave blank only when password protection is OFF). Existing 8-character saved codes remain accepted.
- Live streaming view with aspect-fit picture, tap-to-toggle control overlay, frame / MB / RTT statistics, and **Disconnect**.
- Stream controls auto-hide after 4.5 seconds for a clean full-screen TV view; OK/Enter or Menu/Play-Pause brings them back, and Back disconnects. Audio starts muted, and `AudioTrack` is created only when audio is enabled and packets arrive.
- Clear status flow: Idle, Connecting, handshake stages, Streaming, Connection failed, and Disconnected.

## Project layout

```text
android/
  app/src/main/AndroidManifest.xml
  app/src/main/java/com/displayconsole/viewer/
    MainActivity.java     screen, state, animations, frame pipeline, TV auto-hide bar
    ViewerClient.java     discovery + E2EE handshake + encrypted stream loop + HTTPS/SHA-256 updater
    HkmCrypto.java        ECDH P-256 + HKDF-SHA256 + AES-256-GCM + UDP anti-replay window
    UdpAudioPlayer.java   encrypted `HKME` UDP PCM AudioTrack receiver (starts muted on demand)
    UpdateFileProvider.java zero-dependency ContentProvider for verified APK installs
    Json.java             minimal flat-JSON parser/writer
    Base64Codec.java      self-contained Base64 encoder/decoder
  app/src/main/res/       layout, HKM Blue colors, strings, theme, drawables, launcher icons
  scripts/build_apk.ps1   aapt2 + javac + d8 + zipalign + apksigner build
  scripts/make_icons.py   generates HKM Blue launcher icons + TV banner PNGs (Pillow)
  tools/ProtocolTest.java desktop JVM test for the protocol client
  dist/DisplayViewer-1.1.1.apk  replacement APK output (created by the signed build)
```

## Build

Requirements: JDK 17+ (tested with JDK 25) and Android SDK packages `platforms;android-34` and `build-tools;35.0.0` (or newer; 35+ is required for JDK 25 because build-tools 34's `d8` crashes on JDK 25 class metadata).

```powershell
python scripts\make_icons.py
powershell -ExecutionPolicy Bypass -File scripts\build_apk.ps1 -Sdk "C:\path\to\android-sdk" -AllowUnsigned
```

The unsigned output is only for compile and packaging checks. A distributable v1.1.1 APK requires the replacement private keystore and password files outside the repository. Set `HKM_ANDROID_KEYSTORE`, `HKM_ANDROID_KEY_ALIAS`, `HKM_ANDROID_STORE_PASSWORD_FILE`, and `HKM_ANDROID_KEY_PASSWORD_FILE` before building. The previous v1.1.0 signer is retired; users must uninstall v1.1.0 before installing the new signer's APK.

The replacement key is provisioned in `%LOCALAPPDATA%\HKMDisplayConsole\signing\` on the audit machine. Once Android SDK build-tools are installed, the signed build can be run from this directory with:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build_apk.ps1 `
  -Sdk "$env:ANDROID_SDK_ROOT" `
  -Keystore "$env:LOCALAPPDATA\HKMDisplayConsole\signing\display-viewer-1.1.1.p12" `
  -KeyAlias "hkm-display-viewer-1-1-1" `
  -StorePasswordFile "$env:LOCALAPPDATA\HKMDisplayConsole\signing\store.pass" `
  -KeyPasswordFile "$env:LOCALAPPDATA\HKMDisplayConsole\signing\key.pass"
```

## Test the protocol client

```powershell
# 1. From the repository root, start HKM DISPLAY CONSOLE (uses TCP 29452 with auto-fallback if busy)
.\target\release\display-console.exe --no-tour

# 2. In another terminal, enter android/ and compile/run the JVM protocol suite
cd android
javac -encoding UTF-8 -d tools\out app\src\main\java\com\displayconsole\viewer\Json.java `
  app\src\main\java\com\displayconsole\viewer\Base64Codec.java `
  app\src\main\java\com\displayconsole\viewer\HkmCrypto.java `
  app\src\main\java\com\displayconsole\viewer\ViewerClient.java tools\ProtocolTest.java
java -cp tools\out ProtocolTest --discover --live "127.0.0.1:29452:"
```

## Install on a phone or Android / Smart TV

Install the signed v1.1.1 APK after uninstalling v1.1.0, then open **HKM Display Viewer** from the home screen or TV Leanback row and connect using the address and optional access code shown on **HKM DISPLAY CONSOLE** -> **Connect Viewer**.

## Verification note

No physical Android phone, TV, or emulator was attached to the build machine, so the APK UI and D-pad navigation have not yet been visually inspected on hardware. Compilation, signing (v2/v3), resource packaging, Leanback manifest badging (`aapt2 dump badging`), TV banner rendering, and live JVM protocol tests are verified.
