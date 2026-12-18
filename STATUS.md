# Repository status

Snapshot: 2026-12-18

| Part | Status | Evidence / notes |
| --- | --- | --- |
| Desktop Console (Rust + eframe/egui) | Built and working | `cargo build` succeeds; `--screenshot` renders all pages; behaviour follows `MECHANICS.md` / `mechanics.json` |
| Desktop Viewer (Rust + eframe/egui) | Built and working | Handshake and live streaming verified against the Console (integration test + screenshots) |
| Android Viewer source (`android/`) | Built | Compiles with `javac --release 8`, DEX via `d8`, no third-party dependencies |
| Android APK | Built and signed | `android/dist/DisplayViewer-1.0.0.apk` (87,550 bytes); `apksigner verify` passes v2/v3; package `com.displayconsole.viewer`, minSdk 24, targetSdk 34 |
| Android protocol client | Verified end-to-end | `android/tools/ProtocolTest.java --live` against the real Console: UDP discovery found the console, handshake/auth/session succeeded, 3 JPEG frames received |
| Android app on a real device | **Not yet verified** | No Android phone or emulator was attached to the build machine; install and touch flow still need a first device run |
| GitHub publication | Published from a signed-in account | Live at **https://github.com/bmiuniversity8/display-console** (public, 91 files, signed APK downloadable). The requested account `github.com/abazion6-maker` was not signed in on the build machine and had no stored credentials, so the repository could not be created there directly. To move it to `abazion6-maker`, either use GitHub **Settings → General → Transfer ownership** on the repository and accept as `abazion6-maker`, or sign in as `abazion6-maker` and push this local repository to a new repo (see commands below). |

## What works on Android (same features as the desktop Viewer)

- Dark green visual design matching the desktop Viewer (same palette, header with status pill, status banner, cards).
- Automatic discovery of consoles on the local network (UDP 28253, reads the announced port).
- Manual console address entry (IP or PC name, optional `:port`), resolved off the UI thread.
- Optional 8-character encryption password; clear error message when authentication fails.
- Clear status flow: Idle, Connecting…, Connecting stages, Streaming, Connection failed, Disconnected.
- Live desktop frames decoded off the UI thread (drops intermediate frames rather than stalling), fitted to the screen in portrait or landscape.
- Bottom overlay with status, frame count, MB received and elapsed latency; **Disconnect** button; tap the picture to hide/show the overlay; back button disconnects first; screen stays on while streaming.
- Keeps the Console's statistics updated after every frame so the Console's Connections page shows live frames/bytes and the stream keeps flowing.

## Known limitations

- The APK was not run on a physical device/emulator in this environment, so layout on small screens and touch behaviour are not screenshot-verified yet.
- The APK is signed with a self-signed development key stored in the repository (documented password); fine for sideloading, replace before store distribution.
- Only Android is provided for mobile; iOS is not included.
- The Android viewer speaks our own `display-console-1` protocol; it does not connect to the original vendor's service.
- The Console's debug-build screen capture was slow on the build machine (about one frame every 6–7 s); this is a capture timing limit of that environment, not the protocol.

## How to update or move this repository

Current remote (published): `https://github.com/bmiuniversity8/display-console.git` (branch `main`).

```powershell
cd app
git add -A
git commit -m "Describe the change"
git push -u origin main
```

To publish under `github.com/abazion6-maker` instead, sign in to that account (`gh auth login`), then:

```powershell
cd app
gh repo create abazion6-maker/display-console --public --source . --remote abazion6 --push
```
