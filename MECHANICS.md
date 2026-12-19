# HKM DISPLAY CONSOLE — Architecture & Mechanics Reference

Version: **1.1.0** · Protocol: **`display-console-1`** (legacy JSON + `binary_frames` v2 envelope + `HKMA` UDP PCM audio) · Android Package: **`com.displayconsole.viewer`**

This document describes the architecture, wire protocol, persistence schema, brand theme, animation primitives, validation rules, and update-release configuration of **HKM DISPLAY CONSOLE** and its companion **Display Viewer** (Windows desktop and Android).

---

## 1. Applications & Targets

| Component | Entry / Path | Purpose |
| --- | --- | --- |
| `display-console` | `src/main.rs` | Desktop host console built with Rust + `eframe`/`egui` 0.31.1 |
| `display-viewer` | `src/viewer_main.rs` | Desktop viewer client with async LAN discovery and off-thread JPEG decoding |
| `display_console` library | `src/lib.rs` | Shared `backend`, `db`, `model`, `protocol`, `theme`, and `widgets` modules |
| `integration_test` | `src/bin/integration_test.rs` | End-to-end TCP server test (bad password rejection, auth, session, frame, stats ack, clean `Bye`) |
| Android `HKM Display Viewer` | `android/` | Zero-dependency Java phone/tablet/Android TV viewer (`minSdk 24`, `targetSdk 34`, Leanback banner, D-pad, binary video, low-latency `AudioTrack`, in-app APK auto-updater) packaged into `android/dist/DisplayViewer-1.1.0.apk` |
| `HkmVirtualDisplay` | `driver/` | Native Windows UMDF 2 / `IddCx 1.4` virtual display driver (`HkmVirtualDisplay.dll`, `.inf`, `.cat`) adding 1–4 extended displays |

### CLI Flags

- `display-console`: `--screenshot <path>`, `--page <control|connect|interfaces|connections|videowall|diagnostics|systeminfo|incompatible|security|troubleshoot>`, `--size <WxH>`, `--tour`, `--no-tour`, `--tour-step <n>`
- `display-viewer`: `--screenshot <path>`, `--connect <host[:port]>`, `--password <8-hex>`

### Environment Variables

| Variable | Default | Purpose |
| --- | --- | --- |
| `DISPLAY_CONSOLE_PORT` | `29452` | Override preferred TCP streaming port (auto-falls back to the next free port if busy) |
| `HKM_CONSOLE_DATA_DIR` | current working directory | Override SQLite database and diagnostic export directory |
| `HKM_UPDATE_URL` | `https://raw.githubusercontent.com/abazion6-maker/display-console/main/version.txt` | Override update-check endpoint |

---

## 2. Wire Protocol (`display-console-1`)

Transport: newline-delimited JSON over TCP port **29452** (with automatic fallback to `preferred+1..=preferred+30` or an OS-assigned port if busy); UDP discovery announcements broadcast to `255.255.255.255:29453` and local loopback `127.0.0.1:29453` every 2 seconds while discovery is enabled.

Announcement format:

```text
DISPLAY-CONSOLE v1.1.0 host=<HOSTNAME> ip=<IPV4> port=<BOUND_TCP_PORT>
```

### Message Types

| `type` | Direction | Key Fields |
| --- | --- | --- |
| `hello` | Viewer -> Console | `protocol`, `client_id`, `description`, `os`, `version`, optional `monitor_id` |
| `challenge` | Console -> Viewer | `protocol`, `salt`, `server_name`, `server_version` |
| `auth` | Viewer -> Console | `proof` = lowercase hex `sha256(salt + password)` (empty string when protection is OFF) |
| `auth_result` | Console -> Viewer | `ok`, `message`, `client_id` |
| `session` | Console -> Viewer | `wall_index`, `width`, `height`, `fps`, `monitor_id`, `monitors` |
| `select_monitor` | Viewer -> Console | `monitor_id` (`0` = follow console default) |
| `frame` | Console -> Viewer | `seq`, `jpeg_b64`, `rtt_ms` |
| `stats` | Viewer -> Console | `client_id`, `frames_received`, `bytes_received`, `latency_ms`, `ack_seq` |
| `bye` | Either | `reason` |

### Concurrency & RTT Design

- **`FrameBroadcaster`**: Captures each requested monitor via `xcap` and JPEG-encodes it once per 33 ms window per monitor (quality 80), sharing `Arc<String>` base64 payloads across all viewers watching that screen.
- **Console live preview**: Background `hkm-preview` thread captures downscaled RGBA thumbnails (`max_width = 520`) for **Dashboard & Control** and **Devices & Sessions**.
- **Dedicated `viewer-rx` reader thread**: Reads viewer control messages (`stats`, `bye`, EOF) onto an `mpsc` channel so the server frame loop never stalls waiting on socket reads.
- **Real RTT & telemetry**: Console tracks send timestamps in a bounded 128-entry `VecDeque<(seq, Instant)>` and computes RTT when `stats.ack_seq` arrives; viewers mirror the measured `rtt_ms` received on `frame` messages.
- **Clean disconnect**: `SessionGuard` removes the viewer from `ServerState.viewers` and appends a `DisconnectedEvent` on exit, `Bye`, EOF, or server stop.

---

## 3. SQLite Persistence (`display-console.db`)

Opened with `rusqlite` in WAL mode (`PRAGMA journal_mode = WAL`).

| Table | Primary Key | Key Columns |
| --- | --- | --- |
| `settings` | `key` | `key`, `value` |
| `walls` | `wall_index` | `wall_index`, `width`, `height`, `fps` |
| `clients` | `client_id` | `client_id`, `description`, `os`, `connection`, `display_mode`, `connected`, plus migrated metadata (`ip`, `hostname`, `license`, `encoding`, `target_id`, `adapter_luid`, `x`, `y`, `rotation`, `disp_w`, `disp_h`, `contrast`, `brightness`, `quality`, `flipped`, `distribution`, `disconnect_reason`, `session_count`) |
| `history` | `id` | Session connect/disconnect audit log surfaced in Devices & Sessions |

Flushing to SQLite is fingerprint-gated so idle UI frames perform no unnecessary disk writes.

---

## 4. Validation Rules & Defaults (`src/model.rs`)

| Setting | Default / Range | Notes |
| --- | --- | --- |
| TCP Stream Port | `29452` | Auto-fallback to next free port if busy; overrideable via `DISPLAY_CONSOLE_PORT` |
| UDP Discovery Port | `29453` | LAN broadcast + loopback announcing actual bound TCP port |
| Wall Index Max | `100` | Valid video wall slots |
| Default Wall Resolution | `3840 x 2160` @ `60 fps` | FPS options: `60`, `30` |
| Connection Loss Delay | `45,000 ms` (`45 s`) | Validated integer input |
| Connection Close Delay | `0 s` | Validated integer input |
| Access Code | 8 uppercase hex chars (`0-9`, `A-F`) | Generated from `uuid::Uuid::new_v4()` bytes |
| Diagnostic Run Duration | `5 s` | Uses shimmer progress indicator |
| Server Switch Duration | `5 s` | Animated transition state |
| Diagnostics Export | `HKMDisplayConsoleRuntimeDiagnostics` / `hkm-display-console-settings.json` | Written under `data_dir()` |

---

## 5. Brand Palette & Custom Animations

Palette: **HKM Cobalt & Midnight Slate Blue** (`src/theme.rs` and `android/app/src/main/res/values/colors.xml`).

| Token | Hex | Usage |
| --- | --- | --- |
| `BG_WINDOW` | `#070D18` | Outer window frame |
| `BG_MAIN` | `#09111F` | Main workspace canvas |
| `BG_SIDEBAR` | `#060C16` | Workspace navigation rail |
| `BG_CARD` | `#0D192D` | Primary command cards |
| `BG_CARD_SOFT` | `#0B1526` | Nested surfaces and KPI tiles |
| `BG_CARD_HOVER` | `#142746` | Interactive hover fill |
| `BG_INPUT` | `#060E1B` | Text inputs and progress tracks |
| `HEADER_BG` / `HEADER_BG_DARK` | `#0F2752` / `#0A1A38` | Top application bar |
| `ACCENT` / `BORDER` | `#2563EB` | Primary HKM Cobalt Blue |
| `ACCENT_BRIGHT` / `OK` | `#38BDF8` | Electric Sky Blue highlights & active status |
| `NAV_ROOT` | `#60A5FA` | Royal Sky accent |
| `TEXT_PRIMARY` | `#E8F0FE` | Primary body text |
| `TEXT_TITLE` | `#BFDBFE` | Section and card headings |
| `TEXT_SECONDARY` | `#9AADC9` | Supporting copy |
| `TEXT_MUTED` | `#647694` | Captions and inactive labels |
| `WARN` / `ERROR` | `#F59E0B` / `#F87171` | Caution and error indicators |
| `WALL_FILL` / `WALL_STROKE` | `#0B1C38` / `#60A5FA` | Video Wall Studio canvas |
| `CLIENT_CONNECTED_FILL` / `CLIENT_DISCONNECTED_FILL` | `#1D4ED8` / `#334155` | Active vs offline client nodes |

### Custom UI Primitives (`src/widgets.rs` & Android `MainActivity.java`)

- `toggle`: Smooth animated pill switch with color interpolation and sky-blue halo.
- `pulse_dot`: Expanding translucent ripple ring on active server/link indicators.
- `shimmer_progress`: Sweeping luminous sky-blue highlight across progress tracks.
- `signal_bars`: Animated 3-bar activity equalizer during live streaming.
- `metric_tile`: Equal-width KPI card (`ui.columns(4, ...)`) with cobalt top accent bar.
- `hero_card`: Command status banner with active border highlight.
- Android: `ObjectAnimator` pulse on `statusDot` and fade transitions on `streamPanel` and `streamOverlay`.

---

## 6. Updates & Releases

- Source of truth version file: [`version.txt`](version.txt) (`1.1.0`)
- Default update check URL: `https://raw.githubusercontent.com/abazion6-maker/display-console/main/version.txt`
- Also supports GitHub Releases JSON payloads (`tag_name`, `html_url`, `assets[]`), e.g. `https://api.github.com/repos/abazion6-maker/display-console/releases/latest` via `HKM_UPDATE_URL`.
- When a newer version is found, the footer shows **Install v\<ver\>**; clicking it auto-downloads `display-console.exe` (and `display-viewer.exe` when available) with live progress, verifies the PE `MZ` header, launches a detached `apply_hkm_update.cmd` helper that waits for the running PID, swaps EXEs with `.bak` backups, relaunches the app, and exits cleanly.
- Release notes: [`RELEASE_NOTES.md`](RELEASE_NOTES.md)
