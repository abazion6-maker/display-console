# Repository status

Snapshot: 2026-12-19 (v1.1.0)

| Part | Status | Evidence / notes |
| --- | --- | --- |
| **HKM DISPLAY CONSOLE** (Rust + `eframe`/`egui`) | Built and verified | `cargo test` (`11/11` `display_console`, `11/11` `display-console`) & `cargo build --release` succeed; embedded unified **HKM** `.ico` + window icon, binary video framing, 3 latency profiles, WASAPI loopback audio, multi-monitor `FrameBroadcaster`, live preview, **Virtual Display Driver** card, and auto-updater |
| **HKM Display Viewer** desktop (Rust + `eframe`/`egui`) | Built and verified | `cargo test` (`8/8` passed) & `cargo build --release` succeed; embedded unified **HKM** `.ico`, binary JPEG decoder, `winmm` `waveOut` UDP audio player, live profile/monitor/audio overlay, and self-updater (`apply_hkm_viewer_update.cmd`) |
| **HkmVirtualDisplay** driver (`driver/`) | Built, validated, dev-signed | UMDF 2.25 / `IddCx 1.4` (`HkmVirtualDisplay.dll` 32,144 B, `HkmVirtualDisplay.inf` passed `InfVerif /v /w`, `hkmvirtualdisplay.cat` passed `Inf2Cat` with 0 errors/warnings, SHA-256 dev-signed) |
| **HKM Display Viewer** Android / Smart TV (`android/`) | Built, signed, TV-verified | `android/dist/DisplayViewer-1.1.0.apk` (268,378 bytes, SHA-256 `4C462F39D351BC11C9BA0D314C090AF48915AEF15B3EE4E12E785BC250DD3295`, `versionCode 6`, label `HKM Display Viewer`); binary framing, `UdpAudioPlayer` (`AudioTrack` low-latency), `RGB_565` decode, `UpdateFileProvider` APK auto-updater, Leanback + D-pad + unified **HKM** icon & TV banner |
| Android protocol & binary framing | Verified end-to-end | `ProtocolTest --discover --live "127.0.0.1:29480:"` passed all checks (`21/21` unit checks, `binary=true`, `60 fps`, `80 KB` JPEG frames, `1–10 ms` RTT); `integration_test.exe` passed legacy JSON mode (`89,258 B`) |
| Real driver install, acoustic audio check & physical Android/TV | **Not yet verified** | Development driver is test-signed (requires Windows Test Signing + UAC + reboot); no physical Android phone, Smart TV, or emulator was connected for live UI/D-pad/audio playback testing |

## Repository remote

`https://github.com/abazion6-maker/display-console.git` (branch `main`, latest release tag `v1.1.0`).
