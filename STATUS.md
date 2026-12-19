# Repository status

Snapshot: 2026-12-19 (v1.1.1 post-release audit candidate; locally built & verified, unpublished)

| Part | Status | Evidence / notes |
| --- | --- | --- |
| **HKM DISPLAY CONSOLE** (Rust + `eframe`/`egui`) | Built and verified | `cargo test --offline --locked` (`13/13` lib), `cargo build --release --offline`, `cargo fmt --all -- --check` pass with 0 warnings; includes ECDH P-256 + AES-256-GCM E2EE (`ring`), DPAPI access-code storage, bounded handshakes/viewers, 720p/30 default streaming, and demand-started audio capture |
| **HKM Display Viewer** desktop (Rust + `eframe`/`egui`) | Built and verified | Shares `display_console::*` lib (no duplicate warnings); E2EE video/control/audio with 6-char SAS display, audio muted on demand, HTTPS + SHA-256 self-updater |
| **HkmVirtualDisplay** driver (`driver/`) | Built, validated, dev-signed | UMDF 2.25 / `IddCx 1.4` (`HkmVirtualDisplay.dll` 32,144 B, `HkmVirtualDisplay.inf` passed `InfVerif /v /w`, `hkmvirtualdisplay.cat` passed `Inf2Cat` with 0 errors/warnings, SHA-256 dev-signed) |
| **HKM Display Viewer** Android / Smart TV (`android/`) | Built, signed, TV-verified (local) | `android/dist/DisplayViewer-1.1.1.apk` (`280,528 bytes`, SHA-256 `C5918CF3A57D39D43FE03257955C1C85EC676C2C451F01ADC7A58E2A9BCB6B76`, `versionCode 7`, replacement signer `4C:0A:B3:FD:...:D7:58`); `HkmCrypto.java` E2EE, encrypted `UdpAudioPlayer`, auto-hiding TV controls, backup/cleartext disabled |
| End-to-end E2EE integration | Verified live | `integration_test.exe` rejected plaintext + wrong password inside E2EE and streamed encrypted `77,085 B` JPEG (`sas=6A53DD`); Java `ProtocolTest` passed `21/21` unit checks + live encrypted session (`binary=true encrypted=true sas=EE1393`, 3 frames, `13–22 ms` RTT) |
| Remote cleanup, hardware & license | **Still open** | Remote v1.1.0 release assets/history & token revocation (owner action), pinned identity/QR pairing, physical Android/TV/audio/driver testing, real USB transport, production EV driver signing, and license declaration |

## Repository remote

`https://github.com/abazion6-maker/display-console.git` (branch `main`, latest published tag `v1.1.0`).

## Post-release security status

The v1.1.0 Android signing key was exposed in the release repository and has been retired. Do not distribute the old APK. Existing installs must uninstall v1.1.0 before installing the v1.1.1 replacement-signed APK. Removing the key from the current checkout does not erase copies from remote Git history or GitHub release assets; those still require repository-owner cleanup. See [the post-release audit](docs/POST_RELEASE_AUDIT.md).
