# Display Viewer for Android

Our own Android viewer for the Display Console. It speaks the same
`display-console-1` protocol as the desktop viewer: JSON lines over TCP 28252,
UDP discovery on 28253, SHA-256 password proof `sha256(salt + password)`, and
base64 JPEG frames.

- **APK:** [`dist/DisplayViewer-1.0.0.apk`](dist/DisplayViewer-1.0.0.apk) (signed, ready to sideload)
- **Package:** `com.displayconsole.viewer` · version `1.0.0` · min Android 7.0 (API 24) · target API 34
- **Permissions:** INTERNET, ACCESS_NETWORK_STATE, ACCESS_WIFI_STATE

## Features (same as the desktop Viewer)

- Scan for consoles on the local network (UDP 28253) with a console list and per-console **Select**.
- Manual **Console address** field (IP, PC name, optional `:port`) with **Use address**.
- Optional **Encryption password** (8 hex chars; leave blank when protection is OFF).
- Live streaming view with aspect-fit picture, tap-to-toggle control overlay, frame / MB / latency statistics and **Disconnect**.
- Clear status banner and header pill: Idle, Connecting…, Streaming, Connection failed — including the Console's own error text (server OFF, wrong password).
- Own green/dark design matching the rebuilt desktop Viewer (palette copied from the project's own `theme.rs`); no original brand assets.

## Project layout

```
android/
  app/src/main/AndroidManifest.xml
  app/src/main/java/com/displayconsole/viewer/
    MainActivity.java     screen, state, frame pipeline (framework UI + XML layout)
    ViewerClient.java     discovery + handshake + stream loop (pure Java, JVM-testable)
    Json.java             minimal flat-JSON parser/writer
    Base64Codec.java      self-contained Base64 decoder
  app/src/main/res/       layout, colors, strings, theme, drawables, launcher icons
  scripts/build_apk.ps1   aapt2 + javac + d8 + zipalign + apksigner build
  scripts/make_icons.py   generates the launcher icon PNGs (Pillow)
  tools/ProtocolTest.java desktop JVM test for the protocol client
  keystore/display-viewer.jks   signing key (alias/key password: displayviewer)
  dist/DisplayViewer-1.0.0.apk  signed APK
```

## Build

Requirements: JDK 17+ (tested with JDK 25) and Android SDK packages
`platforms;android-34` and `build-tools;35.0.0` (or newer; 35+ is required for JDK 25
because build-tools 34's `d8` crashes on JDK 25 class metadata).

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build_apk.ps1 -Sdk "C:\path\to\android-sdk"
```

The script prints the APK path and the `apksigner verify` result.

## Test the protocol client

The network layer (`ViewerClient`) is plain Java and can be tested on a desktop JVM against the real Console:

```powershell
# 1. Start the console (from the app folder, on a test port if 28252 is busy)
$env:DISPLAY_CONSOLE_PORT = "28272"
.\target\debug\display-console.exe

# 2. In another terminal, compile and run the test
cd android
javac -encoding UTF-8 -d build\jvm-test app\src\main\java\com\displayconsole\viewer\Json.java `
  app\src\main\java\com\displayconsole\viewer\Base64Codec.java `
  app\src\main\java\com\displayconsole\viewer\ViewerClient.java tools\ProtocolTest.java
java -cp build\jvm-test ProtocolTest --discover --live "127.0.0.1:28272:"
```

The test checks SHA-256 proof, Base64, JSON, address parsing, UDP discovery, the full handshake and JPEG frame reception.

## Install on a phone

Copy `dist/DisplayViewer-1.0.0.apk` to the device (or `adb install dist/DisplayViewer-1.0.0.apk`), allow install from unknown apps, open **Display Viewer**, and connect using the address/password shown on the Console's **Connect a Viewer** page.

## Not yet verified

No Android device or emulator was available on the build machine: the APK compiles, signs, verifies and contains all resources/classes, and the protocol layer passed live tests, but the on-device UI has not been visually checked yet.
