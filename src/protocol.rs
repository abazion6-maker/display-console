//! Shared wire protocol between HKM DISPLAY CONSOLE (server) and Display Viewer (client).
//!
//! Legacy `display-console-1` viewers receive newline-delimited JSON with base64 JPEG frames.
//! Modern viewers advertise `binary_frames: true` in `Hello` and switch after `Session` to a
//! compact 5-byte envelope (`[tag: u8][len: u32 BE][payload]`):
//! - `0x01`: UTF-8 JSON control message (`session`, `select_monitor`, `set_audio`, `stats`, `bye`, `error`)
//! - `0x02`: raw binary JPEG video frame (`[seq: u64 BE][rtt_ms_x100: u32 BE][raw JPEG bytes]`)
//!
//! Live system audio streams independently over UDP (when `audio_port > 0`) as 12-byte-headed
//! 48 kHz stereo 16-bit PCM datagrams (`[b"HKMA"][seq: u32 BE][rate_khz: u8][channels: u8][reserved: u16]`).

use serde::{Deserialize, Serialize};
use std::io::{BufRead, Read, Write};
use std::sync::atomic::{AtomicU16, Ordering};

pub const TCP_PORT: u16 = 29452;
pub const PROTOCOL: &str = "display-console-1";
pub const DISCOVERY_PORT: u16 = 29453;

pub const FRAME_TAG_JSON: u8 = 0x01;
pub const FRAME_TAG_VIDEO: u8 = 0x02;

pub const AUDIO_MAGIC: &[u8; 4] = b"HKMA";
pub const AUDIO_HEADER_LEN: usize = 12;
pub const AUDIO_SAMPLE_RATE: u32 = 48_000;
pub const AUDIO_CHANNELS: u16 = 2;
/// 5 ms of stereo 48 kHz PCM = 240 frames = 960 bytes (+ 12 B header = 972 B UDP packet).
pub const AUDIO_PACKET_FRAMES: usize = 240;

pub const MAX_HANDSHAKE_LINE_BYTES: usize = 64 * 1024;
pub const MAX_CONTROL_LINE_BYTES: usize = 64 * 1024;
pub const MAX_LEGACY_FRAME_LINE_BYTES: usize = 16 * 1024 * 1024;

const MAX_BINARY_PAYLOAD: usize = 32 * 1024 * 1024;

static BOUND_TCP_PORT: AtomicU16 = AtomicU16::new(0);

/// Streaming latency vs sharpness preset (persisted and synced live to the server).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LatencyProfile {
    #[default]
    UltraLow,
    Balanced,
    Sharp,
}

impl LatencyProfile {
    pub fn all() -> [LatencyProfile; 3] {
        [Self::UltraLow, Self::Balanced, Self::Sharp]
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::UltraLow => "ultra_low",
            Self::Balanced => "balanced",
            Self::Sharp => "sharp",
        }
    }

    pub fn from_code(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "balanced" | "hd" => Self::Balanced,
            "sharp" | "native" => Self::Sharp,
            _ => Self::UltraLow,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Balanced,
            2 => Self::Sharp,
            _ => Self::UltraLow,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::UltraLow => 0,
            Self::Balanced => 1,
            Self::Sharp => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::UltraLow => "Ultra-Low (720p · 30 fps)",
            Self::Balanced => "Balanced HD (1080p · 60 fps)",
            Self::Sharp => "Sharp Native (Full res · 30 fps)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::UltraLow => "Ultra-Low",
            Self::Balanced => "Balanced HD",
            Self::Sharp => "Sharp Native",
        }
    }

    /// Maximum horizontal frame dimension (0 = keep native resolution).
    pub fn max_width(self) -> u32 {
        match self {
            Self::UltraLow => 1280,
            Self::Balanced => 1920,
            Self::Sharp => 0,
        }
    }

    pub fn jpeg_quality(self) -> u8 {
        match self {
            Self::UltraLow => 55,
            Self::Balanced => 68,
            Self::Sharp => 82,
        }
    }

    pub fn target_fps(self) -> u32 {
        match self {
            Self::UltraLow => 30,
            Self::Balanced => 60,
            Self::Sharp => 30,
        }
    }

    pub fn tick_ms(self) -> u64 {
        match self {
            Self::UltraLow => 33,
            Self::Balanced => 16,
            Self::Sharp => 33,
        }
    }
}

/// Preferred TCP port used for the console/viewer link. Defaults to 29452;
/// `DISPLAY_CONSOLE_PORT` overrides it when needed.
pub fn tcp_port() -> u16 {
    std::env::var("DISPLAY_CONSOLE_PORT")
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok())
        .filter(|p| *p > 0)
        .unwrap_or(TCP_PORT)
}

/// Record the actual TCP port bound by the console listener.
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

/// One JSON message on the wire (newline-delimited in legacy mode, or wrapped in `0x01` binary envelope).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    /// Viewer -> Console: announce intent, carry the viewer identity and capabilities.
    Hello {
        protocol: String,
        client_id: String,
        description: String,
        os: String,
        version: String,
        #[serde(default)]
        monitor_id: Option<u32>,
        #[serde(default)]
        binary_frames: bool,
        #[serde(default)]
        audio_port: u16,
        #[serde(default)]
        e2ee: bool,
        #[serde(default)]
        client_pub: Option<String>,
        #[serde(default)]
        client_nonce: Option<String>,
    },
    /// Console -> Viewer: challenge after Hello.
    Challenge {
        protocol: String,
        salt: String,
        server_name: String,
        server_version: String,
        #[serde(default)]
        e2ee: bool,
        #[serde(default)]
        server_pub: Option<String>,
    },
    /// Viewer -> Console: password proof (channel-bound SHA-256 when e2ee is active).
    Auth { proof: String },
    /// Console -> Viewer: result of authentication.
    AuthResult {
        ok: bool,
        message: String,
        client_id: String,
    },
    /// Console -> Viewer: session parameters (resolution, fps, monitors, binary, audio & E2EE flags).
    Session {
        wall_index: Option<u32>,
        width: u32,
        height: u32,
        fps: u32,
        #[serde(default)]
        monitor_id: Option<u32>,
        #[serde(default)]
        monitors: Vec<MonitorInfo>,
        #[serde(default)]
        binary_frames: bool,
        #[serde(default)]
        audio_enabled: bool,
        #[serde(default)]
        audio_rate: u32,
        #[serde(default)]
        audio_channels: u16,
        #[serde(default)]
        latency_profile: String,
        #[serde(default)]
        encrypted: bool,
        #[serde(default)]
        sas: Option<String>,
    },
    /// Viewer -> Console: switch the streamed monitor live (0 = follow console default).
    SelectMonitor { monitor_id: u32 },
    /// Viewer -> Console: toggle UDP audio delivery for this viewer.
    SetAudio { enabled: bool },
    /// Viewer -> Console: request a latency profile change.
    SetLatencyProfile { profile: String },
    /// Viewer -> Console: heart-beat / statistics report.
    Stats {
        client_id: String,
        frames_received: u64,
        bytes_received: u64,
        latency_ms: f32,
        #[serde(default)]
        ack_seq: u64,
    },
    /// Console -> Viewer: legacy base64-encoded JPEG frame (JSON mode only).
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

/// Read one newline-delimited JSON line without allowing an untrusted peer to grow it forever.
pub fn read_bounded_line<R: BufRead>(
    reader: &mut R,
    max_bytes: usize,
) -> std::io::Result<Option<String>> {
    let mut bytes = Vec::with_capacity(max_bytes.min(4096));
    loop {
        let (chunk, consumed, found_newline) = {
            let available = reader.fill_buf()?;
            if available.is_empty() {
                if bytes.is_empty() {
                    return Ok(None);
                }
                let line = String::from_utf8(bytes)
                    .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
                return Ok(Some(line));
            }
            let newline = available.iter().position(|b| *b == b'\n');
            let consumed = newline.map_or(available.len(), |i| i + 1);
            if bytes.len().saturating_add(consumed) > max_bytes {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("JSON line exceeds {max_bytes} bytes"),
                ));
            }
            (available[..consumed].to_vec(), consumed, newline.is_some())
        };
        bytes.extend_from_slice(&chunk);
        reader.consume(consumed);
        if found_newline {
            let line = String::from_utf8(bytes)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
            return Ok(Some(line));
        }
    }
}

/// Write a JSON control message using the binary envelope `[0x01][len: u32 BE][json bytes]`.
pub fn write_binary_json(w: &mut dyn Write, msg: &Message) -> std::io::Result<()> {
    let json = serde_json::to_vec(msg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let mut header = [0u8; 5];
    header[0] = FRAME_TAG_JSON;
    header[1..5].copy_from_slice(&(json.len() as u32).to_be_bytes());
    w.write_all(&header)?;
    w.write_all(&json)?;
    w.flush()
}

/// Encode a binary video frame payload `[seq: u64 BE][rtt_ms_x100: u32 BE][jpeg]` without framing header.
pub fn encode_binary_video_payload(seq: u64, rtt_ms: f32, jpeg: &[u8]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(12 + jpeg.len());
    payload.extend_from_slice(&seq.to_be_bytes());
    let rtt_x100 = (rtt_ms.max(0.0) * 100.0).min(u32::MAX as f32) as u32;
    payload.extend_from_slice(&rtt_x100.to_be_bytes());
    payload.extend_from_slice(jpeg);
    payload
}

/// Write a raw JPEG video frame using `[0x02][len: u32 BE][seq: u64 BE][rtt_ms_x100: u32 BE][jpeg]`.
pub fn write_binary_video(
    w: &mut dyn Write,
    seq: u64,
    rtt_ms: f32,
    jpeg: &[u8],
) -> std::io::Result<()> {
    let payload_len = 12 + jpeg.len();
    let mut header = [0u8; 17];
    header[0] = FRAME_TAG_VIDEO;
    header[1..5].copy_from_slice(&(payload_len as u32).to_be_bytes());
    header[5..13].copy_from_slice(&seq.to_be_bytes());
    let rtt_x100 = (rtt_ms.max(0.0) * 100.0).min(u32::MAX as f32) as u32;
    header[13..17].copy_from_slice(&rtt_x100.to_be_bytes());
    w.write_all(&header)?;
    w.write_all(jpeg)?;
    w.flush()
}

pub enum BinaryPacket {
    Json(Message),
    Video {
        seq: u64,
        rtt_ms: f32,
        jpeg: Vec<u8>,
    },
}

/// Read one binary-enveloped packet from `r`. Returns `Ok(None)` on clean EOF.
pub fn read_binary_packet(r: &mut dyn Read) -> std::io::Result<Option<BinaryPacket>> {
    read_binary_packet_with_limit(r, MAX_BINARY_PAYLOAD)
}

/// Read a binary packet while enforcing a caller-specific payload cap before allocation.
pub fn read_binary_packet_with_limit(
    r: &mut dyn Read,
    max_payload: usize,
) -> std::io::Result<Option<BinaryPacket>> {
    let mut header = [0u8; 5];
    match r.read_exact(&mut header) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let tag = header[0];
    let len = u32::from_be_bytes([header[1], header[2], header[3], header[4]]) as usize;
    if len > max_payload {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("binary packet too large: {len} (limit {max_payload})"),
        ));
    }
    let mut payload = vec![0u8; len];
    r.read_exact(&mut payload)?;
    match tag {
        FRAME_TAG_JSON => {
            let text = std::str::from_utf8(&payload)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
            let msg = decode(text).ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "invalid json control packet",
                )
            })?;
            Ok(Some(BinaryPacket::Json(msg)))
        }
        FRAME_TAG_VIDEO => {
            if payload.len() < 12 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "truncated binary video header",
                ));
            }
            let seq = u64::from_be_bytes(payload[0..8].try_into().unwrap());
            let rtt_x100 = u32::from_be_bytes(payload[8..12].try_into().unwrap());
            let jpeg = payload[12..].to_vec();
            Ok(Some(BinaryPacket::Video {
                seq,
                rtt_ms: rtt_x100 as f32 / 100.0,
                jpeg,
            }))
        }
        other => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("unknown binary tag: {other}"),
        )),
    }
}

/// Pack a UDP audio datagram `[b"HKMA"][seq: u32 BE][rate_khz: u8][channels: u8][reserved: u16][pcm]`.
pub fn encode_audio_packet(seq: u32, sample_rate: u32, channels: u16, pcm: &[u8]) -> Vec<u8> {
    let mut pkt = Vec::with_capacity(AUDIO_HEADER_LEN + pcm.len());
    pkt.extend_from_slice(AUDIO_MAGIC);
    pkt.extend_from_slice(&seq.to_be_bytes());
    pkt.push((sample_rate / 1000).min(255) as u8);
    pkt.push(channels.min(255) as u8);
    pkt.extend_from_slice(&0u16.to_be_bytes());
    pkt.extend_from_slice(pcm);
    pkt
}

/// Unpack a UDP audio datagram, returning `(seq, sample_rate, channels, pcm_slice)`.
pub fn decode_audio_packet(pkt: &[u8]) -> Option<(u32, u32, u16, &[u8])> {
    if pkt.len() < AUDIO_HEADER_LEN || &pkt[0..4] != AUDIO_MAGIC {
        return None;
    }
    let seq = u32::from_be_bytes([pkt[4], pkt[5], pkt[6], pkt[7]]);
    let rate = (pkt[8] as u32) * 1000;
    let channels = pkt[9] as u16;
    if rate == 0 || channels == 0 {
        return None;
    }
    Some((seq, rate, channels, &pkt[AUDIO_HEADER_LEN..]))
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
            Message::Frame {
                seq,
                jpeg_b64,
                rtt_ms,
            } => {
                assert_eq!(seq, 42);
                assert_eq!(jpeg_b64, "AAAA");
                assert!((rtt_ms - 3.5).abs() < 0.01);
            }
            other => panic!("unexpected {other:?}"),
        }

        let legacy_stats = r#"{"type":"stats","client_id":"abc","frames_received":5,"bytes_received":100,"latency_ms":1.2}"#;
        match decode(legacy_stats).unwrap() {
            Message::Stats {
                ack_seq,
                frames_received,
                ..
            } => {
                assert_eq!(ack_seq, 0);
                assert_eq!(frames_received, 5);
            }
            other => panic!("unexpected {other:?}"),
        }

        let legacy_hello = r#"{"type":"hello","protocol":"display-console-1","client_id":"c1","description":"Phone","os":"Android","version":"1.0.1"}"#;
        match decode(legacy_hello).unwrap() {
            Message::Hello {
                monitor_id,
                binary_frames,
                audio_port,
                ..
            } => {
                assert_eq!(monitor_id, None);
                assert!(!binary_frames);
                assert_eq!(audio_port, 0);
            }
            other => panic!("unexpected {other:?}"),
        }

        let sel = Message::SelectMonitor { monitor_id: 2 };
        let sel_json = String::from_utf8(encode(&sel)).unwrap();
        match decode(sel_json.trim()).unwrap() {
            Message::SelectMonitor { monitor_id } => assert_eq!(monitor_id, 2),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn binary_video_and_json_roundtrip() {
        let mut buf = Vec::new();
        let raw_jpeg = vec![0xFFu8, 0xD8, 0xAA, 0xBB, 0xFF, 0xD9];
        write_binary_video(&mut buf, 99, 12.34, &raw_jpeg).unwrap();
        write_binary_json(
            &mut buf,
            &Message::Bye {
                reason: "ok".to_string(),
            },
        )
        .unwrap();

        let mut cursor = std::io::Cursor::new(buf);
        match read_binary_packet(&mut cursor).unwrap().unwrap() {
            BinaryPacket::Video { seq, rtt_ms, jpeg } => {
                assert_eq!(seq, 99);
                assert!((rtt_ms - 12.34).abs() < 0.02);
                assert_eq!(jpeg, raw_jpeg);
            }
            _ => panic!("expected video packet"),
        }
        match read_binary_packet(&mut cursor).unwrap().unwrap() {
            BinaryPacket::Json(Message::Bye { reason }) => assert_eq!(reason, "ok"),
            _ => panic!("expected bye packet"),
        }
        assert!(read_binary_packet(&mut cursor).unwrap().is_none());
    }

    #[test]
    fn audio_packet_roundtrip() {
        let pcm = vec![1u8, 2, 3, 4, 5, 6];
        let pkt = encode_audio_packet(7, AUDIO_SAMPLE_RATE, AUDIO_CHANNELS, &pcm);
        assert_eq!(pkt.len(), AUDIO_HEADER_LEN + pcm.len());
        let (seq, rate, ch, body) = decode_audio_packet(&pkt).unwrap();
        assert_eq!(seq, 7);
        assert_eq!(rate, 48_000);
        assert_eq!(ch, 2);
        assert_eq!(body, pcm.as_slice());
        assert!(decode_audio_packet(b"BAD!").is_none());
    }
}
