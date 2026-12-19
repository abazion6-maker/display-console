//! Shared wire protocol between HKM DISPLAY CONSOLE (server) and Display Viewer (client).
//!
//! Each viewer client registers under a unique client ID, completes a
//! SHA-256 challenge-response handshake (`sha256(salt + password)` when
//! password protection is enabled), and receives newline-delimited JSON frames
//! carrying base64-encoded JPEG desktop snapshots over TCP port 29452
//! (automatically falling back to the next free port if busy).

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU16, Ordering};

pub const TCP_PORT: u16 = 29452;
pub const PROTOCOL: &str = "display-console-1";
pub const DISCOVERY_PORT: u16 = 29453;

static BOUND_TCP_PORT: AtomicU16 = AtomicU16::new(0);

/// Preferred TCP port used for the console/viewer link. Defaults to 29452;
/// `DISPLAY_CONSOLE_PORT` overrides it when needed.
pub fn tcp_port() -> u16 {
    std::env::var("DISPLAY_CONSOLE_PORT")
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok())
        .filter(|p| *p > 0)
        .unwrap_or(TCP_PORT)
}

/// Record the actual TCP port bound by the console listener (including when
/// startup auto-switched to a free fallback port).
pub fn set_bound_tcp_port(port: u16) {
    BOUND_TCP_PORT.store(port, Ordering::Relaxed);
}

/// Return the live bound TCP port if known, otherwise the configured default.
pub fn active_tcp_port() -> u16 {
    let bound = BOUND_TCP_PORT.load(Ordering::Relaxed);
    if bound > 0 {
        bound
    } else {
        tcp_port()
    }
}

/// Metadata for one captureable host display (primary or extended monitor).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub is_primary: bool,
}

/// One message on the wire: newline-delimited JSON control or frame message.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    /// Viewer -> Console: announce intent, carry the viewer identity.
    Hello {
        protocol: String,
        client_id: String,
        description: String,
        os: String,
        version: String,
        #[serde(default)]
        monitor_id: Option<u32>,
    },
    /// Console -> Viewer: challenge after Hello.
    Challenge {
        protocol: String,
        salt: String,
        server_name: String,
        server_version: String,
    },
    /// Viewer -> Console: password proof (sha256(salt + password)).
    Auth { proof: String },
    /// Console -> Viewer: result of authentication.
    AuthResult {
        ok: bool,
        message: String,
        client_id: String,
    },
    /// Console -> Viewer: session parameters (wall index, resolution, monitors).
    Session {
        wall_index: Option<u32>,
        width: u32,
        height: u32,
        fps: u32,
        #[serde(default)]
        monitor_id: Option<u32>,
        #[serde(default)]
        monitors: Vec<MonitorInfo>,
    },
    /// Viewer -> Console: switch the streamed monitor live (0 = follow console default).
    SelectMonitor { monitor_id: u32 },
    /// Viewer -> Console: heart-beat / statistics report.
    Stats {
        client_id: String,
        frames_received: u64,
        bytes_received: u64,
        latency_ms: f32,
        #[serde(default)]
        ack_seq: u64,
    },
    /// Console -> Viewer: current frame as base64-encoded JPEG.
    Frame {
        seq: u64,
        jpeg_b64: String,
        #[serde(default)]
        rtt_ms: f32,
    },
    /// Either side: close.
    Bye { reason: String },
    /// Console -> Viewer: error.
    Error { message: String },
}

pub fn encode(msg: &Message) -> Vec<u8> {
    let mut v = serde_json::to_vec(msg).unwrap_or_default();
    v.push(b'\n');
    v
}

pub fn decode(line: &str) -> Option<Message> {
    serde_json::from_str(line).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_and_stats_roundtrip() {
        let f = Message::Frame {
            seq: 42,
            jpeg_b64: "AAAA".to_string(),
            rtt_ms: 3.5,
        };
        let encoded = String::from_utf8(encode(&f)).unwrap();
        assert!(encoded.ends_with('\n'));
        match decode(encoded.trim()).unwrap() {
            Message::Frame { seq, jpeg_b64, rtt_ms } => {
                assert_eq!(seq, 42);
                assert_eq!(jpeg_b64, "AAAA");
                assert!((rtt_ms - 3.5).abs() < 0.01);
            }
            other => panic!("unexpected {other:?}"),
        }

        let legacy_stats = r#"{"type":"stats","client_id":"abc","frames_received":5,"bytes_received":100,"latency_ms":1.2}"#;
        match decode(legacy_stats).unwrap() {
            Message::Stats { ack_seq, frames_received, .. } => {
                assert_eq!(ack_seq, 0);
                assert_eq!(frames_received, 5);
            }
            other => panic!("unexpected {other:?}"),
        }

        let legacy_hello = r#"{"type":"hello","protocol":"display-console-1","client_id":"c1","description":"Phone","os":"Android","version":"1.0.1"}"#;
        match decode(legacy_hello).unwrap() {
            Message::Hello { monitor_id, .. } => assert_eq!(monitor_id, None),
            other => panic!("unexpected {other:?}"),
        }

        let sel = Message::SelectMonitor { monitor_id: 2 };
        let sel_json = String::from_utf8(encode(&sel)).unwrap();
        match decode(sel_json.trim()).unwrap() {
            Message::SelectMonitor { monitor_id } => assert_eq!(monitor_id, 2),
            other => panic!("unexpected {other:?}"),
        }
    }
}
