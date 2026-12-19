# HKM Display Viewer for Android & Smart TV

Companion Android phone, tablet, and Android/Smart TV viewer for **HKM DISPLAY CONSOLE**. Supports high-speed binary JPEG framing (`0x02`, zero Base64), live 48 kHz stereo UDP PCM audio (`AudioTrack` low-latency mode), built-in APK auto-updates (`UpdateFileProvider`), and full Leanback/D-pad TV support.

- **APK:** [`dist/DisplayViewer-1.1.0.apk`](dist/DisplayViewer-1.1.0.apk) (signed, ready to sideload; updates itself in-app thereafter)
- **Package:** `com.displayconsole.viewer` · version `1.1.0` (`versionCode 6`) · label **`HKM Display Viewer`** · min Android 7.0 (API 24) · target API 34
- **Permissions:** `INTERNET`, `ACCESS_NETWORK_STATE`, `ACCESS_WIFI_STATE`, `REQUEST_INSTALL_PACKAGES`

![HKM Display Viewer Android TV banner](docs/tv_banner.png)

## Features

- **Android / Smart TV compatible**: Leanback launcher entry (`LEANBACK_LAUNCHER`), `320x180` `tv_banner.png` (`drawable-xhdpi`), optional touchscreen/Wi-Fi/Leanback hardware feature declarations (works on Ethernet TV boxes without touchscreen), full D-pad focus rings on buttons, inputs, and console rows, initial TV focus on **Scan for consoles**, remote keys (`OK` / `Enter` / `Menu` / `Play-Pause` toggle bar, `Back` disconnects), and sticky immersive fullscreen hiding the header bar while streaming.
- HKM Cobalt & Midnight Slate Blue theme matching **HKM DISPLAY CONSOLE** (`#09111F`, `#0D192D`, `#0F2752`, `#2563EB`, `#38BDF8`) with animated pulsing status dot and fade transitions on the stream panel and control overlay.
- Automatic console discovery on the local network (UDP 29453, reads the announced port).
- Manual console address entry (IP or hostname, optional `:port`), resolved off the UI thread.
- Optional 8-character hex access code (leave blank when password protection is OFF).
- Live streaming view with aspect-fit picture, tap-to-toggle control overlay, frame / MB / RTT statistics, and **Disconnect**.
- Clear status flow: Idle, Connecting, handshake stages, Streaming, Connection failed, and Disconnected.

## Project layout

```text
android/
  app/src/main/AndroidManifest.xml
  app/src/main/java/com/displayconsole/viewer/
    MainActivity.java     screen, state, animations, frame pipeline
    ViewerClient.java     discovery + handshake + stream loop (pure Java, JVM-testable)
    Json.java             minimal flat-JSON parser/writer
    Base64Codec.java      self-contained Base64 decoder
  app/src/main/res/       layout, HKM Blue colors, strings, theme, drawables, launcher icons
  scripts/build_apk.ps1   aapt2 + javac + d8 + zipalign + apksigner build
  scripts/make_icons.py   generates HKM Blue launcher icons + TV banner PNGs (Pillow)
  tools/ProtocolTest.java desktop JVM test for the protocol client
  keystore/display-viewer.jks   development signing key (alias/password: displayviewer)
  dist/DisplayViewer-1.1.0.apk  signed APK (phone, tablet & Android/Smart TV)
```

## Build

Requirements: JDK 17+ (tested with JDK 25) and Android SDK packages `platforms;android-34` and `build-tools;35.0.0` (or newer; 35+ is required for JDK 25 because build-tools 34's `d8` crashes on JDK 25 class metadata).

```powershell
python scripts\make_icons.py
powershell -ExecutionPolicy Bypass -File scripts\build_apk.ps1 -Sdk "C:\path\to\android-sdk"
```

## Test the protocol client

```powershell
# 1. Start HKM DISPLAY CONSOLE (uses TCP 29452 with auto-fallback if busy)
.\target\release\display-console.exe --no-tour

# 2. In another terminal, compile and run the JVM protocol suite
cd android
javac -encoding UTF-8 -d tools\out app\src\main\java\com\displayconsole\viewer\Json.java `
  app\src\main\java\com\displayconsole\viewer\Base64Codec.java `
  app\src\main\java\com\displayconsole\viewer\ViewerClient.java tools\ProtocolTest.java
java -cp tools\out ProtocolTest --discover --live "127.0.0.1:29452:"
```

## Install on a phone or Android / Smart TV

Copy `dist/DisplayViewer-1.1.0.apk` to the device (or run `adb install dist/DisplayViewer-1.1.0.apk`), allow installation from unknown apps, open **HKM Display Viewer** from the home screen or TV Leanback row, and connect using the address and optional access code shown on **HKM DISPLAY CONSOLE** -> **Connect Viewer**.

## Verification note

No physical Android phone, TV, or emulator was attached to the build machine, so the APK UI and D-pad navigation have not yet been visually inspected on hardware. Compilation, signing (v2/v3), resource packaging, Leanback manifest badging (`aapt2 dump badging`), TV banner rendering, and live JVM protocol tests are verified.
