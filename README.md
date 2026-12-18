# Display Console &amp; Display Viewer — our own version

Our own, from-scratch rebuild of the desktop **Display Console** app's core features, plus a matching
**Display Viewer** for Windows desktops and **Android phones/tablets** (APK included in this repository).
The layout, design and code are our own; no original brand assets, logos or artwork are copied.

**Repository:** <https://github.com/bmiuniversity8/display-console>  
**Direct APK download:** <https://github.com/bmiuniversity8/display-console/raw/main/android/dist/DisplayViewer-1.0.0.apk>

| Desktop Console | Connect a Viewer | Desktop Viewer |
| --- | --- | --- |
| ![Control page](docs/screenshots/control.png) | ![Connect a Viewer page](docs/screenshots/connect_viewer.png) | ![Desktop viewer](docs/screenshots/desktop_viewer.png) |

## Install the Android viewer (APK)

1. Download **[android/dist/DisplayViewer-1.0.0.apk](android/dist/DisplayViewer-1.0.0.apk)** to your Android phone or tablet.
2. Open the file. If Android asks, allow "Install unknown apps" for the app you opened it with (Files/Chrome), then tap **Install**.
3. Connect the phone to the **same Wi-Fi network** as the PC running the Console.
4. On the PC, open the Console and keep the **server ON**. The address (for example `192.168.1.20`) and optional 8-character password are shown on the **Connect a Viewer** page.
5. Open **Display Viewer** on the phone, tap **Scan for consoles** (or type the PC's address and tap **Use address**), enter the password only if password protection is ON, and tap **Connect**. The PC desktop appears on the phone; tap the picture to hide/show the controls.

Requirements: Android 7.0 (API 24) or newer. Package `com.displayconsole.viewer`, version `1.0.0`.

## Run the desktop apps

Requires Rust (stable) on Windows.

```powershell
cd app
cargo run --release --bin display-console   # the Console (server + settings)
cargo run --release --bin display-viewer    # the desktop Viewer
```

- `display-console --screenshot out.png` saves a picture of the window and exits.
- `display-viewer --screenshot out.png` does the same for the Viewer.
- `display-viewer --connect 192.168.1.20 --password A1B2C3D4` connects directly at launch.

## What is in the box

| Path | What it is |
| --- | --- |
| `src/` | Rust + eframe/egui source for the desktop Console (`main.rs`, `panels/`) and desktop Viewer (`viewer.rs`, `viewer_main.rs`) |
| `android/` | Complete Android Viewer project (Java, no third-party libraries) and the signed APK in `android/dist/` |
| `MECHANICS.md`, `mechanics.json` | Rules, constants and source citations recovered by decompiling the original console, plus our own-version additions |
| `docs/screenshots/` | Screenshots of our rebuilt desktop UI |
| `STATUS.md` | Current status of every part (what is verified, what is not) |
| `docs/TESTING.md` | Test commands and results from the latest pass |

## Core features

**Desktop Console** (our Rust/egui rebuild): Control (server ON/OFF, auto start, encryption password, connection-loss delay, interfaces), Communication Interfaces, Connections list/filters, Video Wall, Diagnostics, System Information, Incompatible Products, Security Software, Troubleshoot, first-run tour, and a **Connect a Viewer** guide. Like the original console it stores settings locally; it is a local simulation and does not install drivers or change Windows services/registry.

**Viewer (desktop + Android)**: automatic console discovery on the local network (UDP 28253), manual address entry, optional 8-character encryption password, clear connecting/error messages, live desktop streaming over TCP 28252 with fit-to-screen display, and frame/bandwidth/latency statistics.

## Current status

**Working and verified in this pass**

- Desktop project builds with `cargo build`; screenshot mode writes a valid PNG of the window.
- Desktop Console + Viewer protocol test passes: discovery announcement, challenge/auth handshake, session, JPEG frames.
- Android Viewer source compiles to DEX, packages, is signed (APK Signature Scheme v2/v3) and verifies with `apksigner`.
- The Android viewer's shared Java protocol client is tested end-to-end against the running Console: UDP discovery, handshake, authentication (empty password when protection is OFF) and real JPEG frames all pass.
- APK manifest, permissions, icon, layout and classes inspected inside the built APK.
- Repository published with all project files, documentation and the signed APK at <https://github.com/bmiuniversity8/display-console> (transfer ownership to `abazion6-maker` once that account is signed in; see [STATUS.md](STATUS.md)).

**Not yet verified / known limits**

- The APK has **not been installed on a physical Android phone or emulator** yet (no device was connected to the build machine). The network and protocol layer is tested on the JVM; the on-device screen and touch flow still need a first real-device check.
- On this build machine the Console's screen capture delivered frames slowly (about one frame every 6–7 seconds in the debug build used for the test); the protocol and picture delivery are verified, smooth 30 fps streaming should be re-checked on a phone with a release build of the Console.
- Compatibility with the original vendor's viewer or service is not implemented or claimed; our apps talk to each other with our own `display-console-1` protocol on the same default port 28252.
- The Console is a local simulation, not a display-driver/service controller.

See [STATUS.md](STATUS.md) for the detailed table.

## Build the Android APK yourself

Prerequisites: JDK 17 or newer (tested with JDK 25), Android SDK with `platforms;android-34` and `build-tools;35.0.0` (newer build-tools work too; 35+ is needed when compiling with JDK 25).

```powershell
cd app\android
powershell -ExecutionPolicy Bypass -File scripts\build_apk.ps1 -Sdk "C:\path\to\android-sdk"
```

The script compiles resources with `aapt2`, compiles Java with `javac`, converts to DEX with `d8`, packages, aligns with `zipalign`, signs with `apksigner` and verifies the result. Output: `android/dist/DisplayViewer-<version>.apk`.

Signing key: `android/keystore/display-viewer.jks` (alias `displayviewer`, store/key password `displayviewer`). It is included so the app can be updated in place; replace it with your own private key before publishing on an app store.

## Notes

- Display Console / Display Viewer are neutral working names for our own version. No original logos, icons, brand names or long texts were copied.
- The original console was studied only to recover behaviour and numbers, which are documented with their source in `MECHANICS.md`; no decompiled code is included in this project.
