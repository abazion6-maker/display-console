# Post-release audit: v1.1.0

Audit date: 2026-12-19  
Prepared version: **v1.1.1 candidate** (locally built & verified; not pushed or published)

## Findings addressed

| Finding | Change |
| --- | --- |
| Android private signing key and password were committed | Removed the tracked keystore from the candidate tree; signing no longer creates a default key or embeds a password. Signed builds require external keystore/password files outside the repo. |
| Existing v1.1.0 APK cannot safely accept a new signer | Candidate Android version is `1.1.1` / `versionCode 7`; users must uninstall 1.1.0 before installing the replacement-signed APK. |
| Replacement signed v1.1.1 APK was not yet built | Built and signed `android/dist/DisplayViewer-1.1.1.apk` (`280,528 bytes`, SHA-256 `C5918CF3A57D39D43FE03257955C1C85EC676C2C451F01ADC7A58E2A9BCB6B76`) using the external replacement signer (`4C:0A:B3:FD:02:58:75:1A:DB:B1:DB:8F:1D:81:22:20:4A:C4:28:69:34:29:36:87:AA:29:8D:8E:A6:99:D7:58`). Verified with `apksigner` (v2/v3) and `aapt2 dump badging`. APK remains gitignored. |
| Transport encryption was not implemented | Added ephemeral **ECDH P-256 + HKDF-SHA256 + AES-256-GCM** transport encryption across Rust (`src/crypto.rs`, `ring 0.17.14`) and Android/Java (`HkmCrypto.java`). Encrypts TCP control/video (`0x03`, strict sequential nonces) and UDP audio (`HKME`, 64-packet anti-replay window), binds auth proofs to both ephemeral pubkeys, displays a **6-char SAS code**, and rejects plaintext viewers by default. |
| Updaters trusted file magic only | Desktop and Android downloads now require HTTPS, verify the GitHub asset SHA-256 digest, reject HTTPS downgrades after redirects, and clean up partial files before install. Missing release digests fail closed. |
| Settings export included the access code | Export now reports whether protection is enabled and redacts the code. |
| Access code was stored in SQLite as plaintext | Windows builds now protect the persisted code with current-user DPAPI and migrate legacy plaintext settings on load. |
| Access code was short | New codes are 16 hex characters; protection is enabled for new profiles. Existing saved codes remain valid. |
| New viewers could send video/audio immediately | Audio capture now starts disabled and viewer audio playback starts muted on demand. |
| App stayed busy when previews were unused | The normal stream profile is 720p/30 fps; preview capture is limited to 1 fps on preview pages, the preview queue holds one frame, idle UI polling is 1 Hz, and the dormant preview worker wakes once per second. |
| Android TV controls covered the picture indefinitely | The bottom control overlay hides after 4.5 seconds and returns with OK/Enter, Menu, or Play/Pause. Back still disconnects. |
| Android viewer allowed backups and cleartext URL traffic | Android app backups and cleartext HTTP are disabled; the viewer uses HTTPS for update downloads and encrypted TCP/UDP for its LAN stream. |
| TCP server accepted unbounded viewers and JSON lines | Added a 32-viewer cap, bounded handshake/control lines, and per-IP failed-auth throttling. |
| USB screens implied working transport | Controls and status now clearly identify simulation; no USB forwarding is implemented. |
| Duplicate module compilation caused Rust `dead_code` warnings | Switched `src/main.rs` and `src/viewer_main.rs` to reuse `display_console::*` from `src/lib.rs`, eliminating the duplicate-module warnings. |
| Whole-repo `cargo fmt --all -- --check` failed | Formatted all Rust sources (`FMT_EXIT=0`) and updated `.github/workflows/windows.yml` to run `cargo fmt --all -- --check`. |
| Unused legacy Android drawables remained | Removed unused `bg_logo.xml` and `ic_eye.xml`. |
| Build instructions assumed a parent `app/` directory | Root-relative desktop, Android, driver, and test commands are corrected; Windows CI and security/audit docs were added. |

## Remaining gaps and release prerequisites

1. **Remote cleanup & token revocation (owner action).** The v1.1.0 signer and APK remain in remote Git history / GitHub Release assets, and the previously pasted GitHub token must be revoked. No remote push or deletion was performed.
2. **Persistent pinned identity / QR pairing.** Current sessions use ephemeral ECDH and display a 6-character SAS for manual MITM comparison. The planned flow should scan a short-lived, one-time QR pairing token, validate and persist the console's long-term public key in viewer secure storage, then reconnect using that pin without asking users to compare SAS codes. Identity changes should require an explicit re-pair.
3. **Publishing v1.1.1 with SHA-256 digests.** Upload `DisplayViewer-1.1.1.apk`, `display-console.exe`, and `display-viewer.exe` to a new GitHub Release so asset SHA-256 digests are published for the fail-closed auto-updaters. Users with v1.1.0 must uninstall it before installing the replacement signer.
4. **USB forwarding is a product gap.** The interface is honest about simulation, but real USB transport still needs a defined supported-device protocol and implementation.
5. **Physical verification remains pending.** Verify Android phone/Smart TV installation and remote navigation, sustained video and audio capture/playback, and live driver install/removal on target Windows hardware.
6. **Production EV driver signing remains pending.** The current driver package is development-signed; a production EV certificate and signed release package are still required.
7. **No license is declared.** The repository owner must select a license before external contributions or redistribution terms are clear.

The DPAPI-protected setting can only be opened by the same Windows user account. Moving a database to another account triggers a fresh access code; use the code shown by the console to reconnect viewers.

## Suggested feature roadmap

| Priority | Feature | User value and implementation direction |
| --- | --- | --- |
| 1 | **Persistent QR pairing & pinned identity** | Scan a short-lived, one-time pairing QR, validate and store the console's long-term public key in viewer secure storage, and use the pin for future connections without manual SAS comparison. Require explicit re-pairing if the host identity changes. |
| 2 | **Adaptive streaming controller** | Continuously tune resolution, frame rate, and bitrate from measured RTT, loss, decode time, and display refresh. Add optional hardware H.264/AV1 encoders after a capability check. |
| 3 | **Saved display scenes** | Save named monitor assignments, video-wall layouts, per-screen crops, audio routing, and quality profiles; switch the whole workspace with one action. |
| 4 | **Region and window sharing** | Share a selected window or cropped region per viewer, with optional cursor highlighting and privacy masks for notifications or chosen screen areas. |
| 5 | **Offline layout assistant** | Offer on-device OCR/scene analysis to suggest crops and wall layouts without uploading screen content. Keep it opt-in and show a preview before applying changes. |
| 6 | **Session recovery and diagnostics bundle** | Reconnect viewers after brief network changes and produce a redacted support bundle with timing, codec, and device facts, excluding access codes and captured frames. |

## Audit boundaries

This work did not include public release deletion, Git history rewriting, physical hardware testing, license selection, or production EV driver signing.
