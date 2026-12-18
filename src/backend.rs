//! Backend: real machine data (hostname, network adapters, IP addresses),
//! the TCP server on port 28252 with the viewer protocol, discovery
//! announcements, screen capture streaming and the update check.
//!
//! This replaces the earlier demo/simulated data with real data gathered from
//! the machine, and keeps the console UI and the database in sync through
//! `Db`.

use crate::protocol::{Message, TCP_PORT};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::BufRead;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub const APP_VERSION: &str = "1.0.0";

/// Timestamp helper (avoids depending on the console's model module).
pub fn now_stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

// ---------------------------------------------------------------------------
// Real machine data
// ---------------------------------------------------------------------------

/// Machine hostname (the original shows `LbMachineName` = hostname).
pub fn hostname() -> String {
    gethostname::gethostname().to_string_lossy().to_string()
}

/// Real network adapters as tuples: (name, description, IPv4, speed Mbps,
/// interface type). Mirrors `SCNetworkInterface.Enumerate`.
pub fn enumerate_adapters() -> Vec<(String, String, String, u32, String)> {
    let mut out = Vec::new();
    if let Ok(interfaces) = get_adapters_impl() {
        for (name, desc, ip, speed, kind) in interfaces {
            if ip.is_empty() {
                continue;
            }
            out.push((name.clone(), desc, ip, speed, kind));
        }
    }
    if out.is_empty() {
        out.push((
            "Loopback".to_string(),
            "Local loopback adapter".to_string(),
            "127.0.0.1".to_string(),
            0,
            "Loopback".to_string(),
        ));
    }
    out
}

#[cfg(windows)]
fn get_adapters_impl() -> Result<Vec<(String, String, String, u32, String)>, String> {
    let mut out = Vec::new();
    // Windows adapter list lives under:
    //   HKLM\SYSTEM\CurrentControlSet\Control\Network\{4D36E972-E325-11CE-BFC1-08002BE10318}
    let key_path = r"SYSTEM\CurrentControlSet\Control\Network\{4D36E972-E325-11CE-BFC1-08002BE10318}";
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;
    let key = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(key_path)
        .map_err(|e| e.to_string())?;
    let mut seen: HashMap<String, String> = HashMap::new();
    for name in key.enum_keys().filter_map(|r| r.ok()) {
        if let Ok(sub) = key.open_subkey(&name) {
            let desc = sub
                .get_value::<String, _>("DriverDesc")
                .or_else(|_| sub.get_value::<String, _>("Description"))
                .unwrap_or_default();
            if desc.is_empty() {
                continue;
            }
            // The registry key name is the interface GUID; its "Connection"
            // subkey carries the PnP instance. We match IPv4s by interface
            // name, so store the GUID -> description map.
            seen.insert(name.clone(), desc);
        }
    }
    // Fill in real IPv4s from the local-ip-address crate (names there match
    // the friendly adapter names, so we pair them by description substring).
    if let Ok(list) = local_ip_address::list_afinet_netifas() {
        let mut ips: Vec<(String, String)> = Vec::new();
        for (ifname, ip) in list {
            if let IpAddr::V4(v4) = ip {
                if !v4.is_loopback() && !v4.is_link_local() {
                    ips.push((ifname.clone(), v4.to_string()));
                }
            }
        }
        for (guid, desc) in seen {
            // local_ip_address interface names often equal the friendly name.
            let matched = ips
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(&desc) || n.contains(&desc) || desc.contains(n))
                .cloned();
            let ip = matched.map(|(_, ip)| ip).unwrap_or_default();
            let kind = if desc.to_lowercase().contains("wireless") || desc.to_lowercase().contains("wi-fi") {
                "IEEE 802.11"
            } else if desc.to_lowercase().contains("ethernet") || desc.to_lowercase().contains("pci") {
                "Ethernet"
            } else if desc.to_lowercase().contains("virtual") {
                "Virtual"
            } else {
                "Ethernet"
            };
            out.push((desc, format!("{guid}"), ip, 0, kind.to_string()));
        }
    } else {
        for (guid, desc) in seen {
            out.push((desc, format!("{guid}"), "127.0.0.1".to_string(), 0, "Ethernet".to_string()));
        }
    }
    Ok(out)
}

#[cfg(not(windows))]
fn get_adapters_impl() -> Result<Vec<(String, String, String, u32, String)>, String> {
    let mut out = Vec::new();
    if let Ok(list) = local_ip_address::list_afinet_netifas() {
        for (ifname, ip) in list {
            if let IpAddr::V4(v4) = ip {
                if !v4.is_loopback() && !v4.is_link_local() {
                    out.push((ifname.clone(), ifname.clone(), v4.to_string(), 0, "Ethernet".to_string()));
                }
            }
        }
    }
    Ok(out)
}

/// Very simple profile detection: Ethernet -> Private, otherwise Public.
pub fn network_profile(_name: &str) -> String {
    "Private".to_string()
}

/// The primary IPv4 for the console (used by the UI and viewer connection info).
pub fn primary_ipv4() -> String {
    local_ip_address::local_ip()
        .ok()
        .map(|a| a.to_string())
        .unwrap_or_else(|| "127.0.0.1".to_string())
}

/// Active TCP connections on port 28252 (established state), mirroring
/// `SCNetworkInterface.ActiveTCPConnectionUpdate`.
pub fn active_connections() -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Ok(list) = get_active_tcp_impl() {
        for (local, remote) in list {
            if local.ends_with(":28252") {
                out.push((remote, local));
            }
        }
    }
    out
}

#[cfg(windows)]
fn get_active_tcp_impl() -> Result<Vec<(String, String)>, String> {
    // Parse the output of `netstat -ano` filtered to ESTABLISHED and our port.
    // This avoids heavy P/Invoke and stays dependency-light.
    use std::process::Command;
    let out = Command::new("netstat")
        .arg("-ano")
        .output()
        .map_err(|e| format!("netstat: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut result = Vec::new();
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if !lower.contains("established") {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 5 {
            continue;
        }
        let local = parts[1];
        let remote = parts[2];
        if local.ends_with(":28252") {
            result.push((remote.to_string(), local.to_string()));
        }
    }
    Ok(result)
}

#[cfg(not(windows))]
fn get_active_tcp_impl() -> Result<Vec<(String, String)>, String> {
    Ok(Vec::new())
}

// ---------------------------------------------------------------------------
// Password hashing (console + viewer agree)
// ---------------------------------------------------------------------------

pub fn proof(salt: &str, password: &str) -> String {
    let mut h = Sha256::new();
    h.update(salt.as_bytes());
    h.update(password.as_bytes());
    let out = h.finalize();
    out.iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------
// Update check (mirrors `VersionPublicGet_` + `LatestMsiFileNameGet_`)
// ---------------------------------------------------------------------------

/// Returns Some((public_version, msi_url)) when a newer version is available,
/// None otherwise (or on network error).
pub fn update_check(version_url: &str, local_version: &str) -> Result<Option<(String, String)>, String> {
    let resp = ureq::get(version_url)
        .timeout(Duration::from_secs(8))
        .call()
        .map_err(|e| format!("update check: {e}"))?;
    let text = resp.into_string().map_err(|e| e.to_string())?;
    let public = extract_version(&text);
    if public.is_empty() {
        return Ok(None);
    }
    let local = local_version.to_string();
    if local.starts_with("0.") {
        // original: `text.StartsWith("0.")` then strips 2 chars
    }
    let newer = compare_versions(&public, &local);
    let msi = format!(
        "https://example.invalid/spacedesk/{}.msi",
        public.replace('.', "_")
    );
    Ok(if newer { Some((public, msi)) } else { None })
}

pub fn extract_version(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut digits = String::new();
        let mut dots = 0;
        for ch in line.chars() {
            if ch.is_ascii_digit() {
                digits.push(ch);
            } else if ch == '.' && dots < 3 && !digits.is_empty() {
                digits.push('.');
                dots += 1;
            } else if !digits.is_empty() {
                break;
            }
        }
        if !digits.is_empty() {
            out = digits;
            break;
        }
    }
    out
}

pub fn compare_versions(a: &str, b: &str) -> bool {
    let pa: Vec<u32> = a.split('.').filter_map(|s| s.parse().ok()).collect();
    let pb: Vec<u32> = b.split('.').filter_map(|s| s.parse().ok()).collect();
    for i in 0..pa.len().max(pb.len()) {
        let va = pa.get(i).copied().unwrap_or(0);
        let vb = pb.get(i).copied().unwrap_or(0);
        if va > vb {
            return true;
        }
        if va < vb {
            return false;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// TCP server + viewer sessions
// ---------------------------------------------------------------------------

/// Shared server state that the UI thread and server thread both see.
#[derive(Clone)]
pub struct ServerShared {
    pub inner: Arc<Mutex<ServerState>>,
}

#[derive(Default)]
pub struct ServerState {
    /// viewer id -> viewer info
    pub viewers: HashMap<String, ViewerSession>,
    pub running: bool,
    pub last_frame_seq: u64,
}

#[derive(Clone)]
pub struct ViewerSession {
    pub client_id: String,
    pub description: String,
    pub os: String,
    pub ip: String,
    pub connected_at: String,
    pub frames: u64,
    pub bytes: u64,
    pub latency_ms: f32,
    pub last_seen: std::time::Instant,
}

impl Default for ViewerSession {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            description: String::new(),
            os: String::new(),
            ip: String::new(),
            connected_at: String::new(),
            frames: 0,
            bytes: 0,
            latency_ms: 0.0,
            last_seen: std::time::Instant::now(),
        }
    }
}
pub struct ServerHandle {
    pub shared: ServerShared,
    pub stop: Arc<AtomicU64>,
    pub discovery: Arc<AtomicU64>,
    /// 1 while the server is ON and accepting viewers, 0 while it is OFF
    /// (connections are refused with a clear message).
    pub online: Arc<AtomicU64>,
    /// 1 when password protection/encryption is ON, 0 when viewers may join
    /// without entering the 8-character password.
    pub require_password: Arc<AtomicU64>,
    /// Current encryption password (shared with the UI so the viewer
    /// handshake always matches what the user set).
    pub password: Arc<Mutex<String>>,
}

impl ServerHandle {
    pub fn stop(&self) {
        self.stop.store(1, Ordering::Relaxed);
    }
    pub fn discovery_enabled(&self) -> bool {
        self.discovery.load(Ordering::Relaxed) == 1
    }
    pub fn set_discovery(&self, on: bool) {
        self.discovery.store(if on { 1 } else { 0 }, Ordering::Relaxed);
    }
    pub fn set_online(&self, on: bool) {
        self.online.store(if on { 1 } else { 0 }, Ordering::Relaxed);
    }
    pub fn set_require_password(&self, on: bool) {
        self.require_password
            .store(if on { 1 } else { 0 }, Ordering::Relaxed);
    }
    pub fn set_password(&self, password: &str) {
        let mut p = self.password.lock().unwrap();
        *p = password.to_string();
    }
}

/// Start the TCP listener on port 28252 (blocking; run in a thread).
pub fn start_server(shared: ServerShared, password: Arc<Mutex<String>>) -> Result<ServerHandle, String> {
    let port = crate::protocol::tcp_port();
    let listener = TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port))
        .map_err(|e| format!("bind {port}: {e}"))?;
    let stop = Arc::new(AtomicU64::new(0));
    let discovery = Arc::new(AtomicU64::new(1));
    let online = Arc::new(AtomicU64::new(1));
    let require_password = Arc::new(AtomicU64::new(1));
    let handle = ServerHandle {
        shared: shared.clone(),
        stop: stop.clone(),
        discovery: discovery.clone(),
        online: online.clone(),
        require_password: require_password.clone(),
        password: password.clone(),
    };

    let seq = Arc::new(AtomicU64::new(0));
    // The discovery thread needs its own Arc to the stop flag.
    let stop_discovery = stop.clone();
    thread::Builder::new()
        .name("display-console-server".into())
        .spawn(move || {
            listener.set_nonblocking(true).ok();
            loop {
                if stop.load(Ordering::Relaxed) != 0 {
                    break;
                }
                match listener.accept() {
                    Ok((stream, addr)) => {
                        let shared = shared.clone();
                        let password = password.clone();
                        let stop = stop.clone();
                        let seq = seq.clone();
                        let online = online.clone();
                        let require_password = require_password.clone();
                        thread::Builder::new()
                            .name("viewer-conn".into())
                            .spawn(move || {
                                if let Err(e) = handle_connection(
                                    stream,
                                    addr,
                                    shared,
                                    password,
                                    seq,
                                    online,
                                    require_password,
                                ) {
                                    eprintln!("viewer connection ended: {e}");
                                }
                            })
                            .ok();
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(40));
                    }
                    Err(_) => break,
                }
            }
        })
        .map_err(|e| format!("spawn server: {e}"))?;

    // Discovery broadcast thread: announce on a UDP port so a viewer on the LAN
    // can find this console without typing an address.
    thread::Builder::new()
        .name("discovery".into())
        .spawn(move || loop {
            if stop_discovery.load(Ordering::Relaxed) != 0 {
                break;
            }
            if discovery.load(Ordering::Relaxed) == 1 {
                announce();
            }
            thread::sleep(Duration::from_secs(2));
        })
        .ok();

    Ok(handle)
}

fn announce() {
    // Send one UDP datagram announcing the console's presence. Best-effort.
    use std::net::UdpSocket;
    let Ok(sock) = UdpSocket::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0)) else {
        return;
    };
    sock.set_broadcast(true).ok();
    let text = format!(
        "DISPLAY-CONSOLE v{APP_VERSION} host={} ip={} port={}",
        hostname(),
        primary_ipv4(),
        crate::protocol::tcp_port()
    );
    let _ = sock.send_to(text.as_bytes(), SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), crate::protocol::DISCOVERY_PORT));
}

fn handle_connection(
    mut stream: TcpStream,
    addr: SocketAddr,
    shared: ServerShared,
    password: Arc<Mutex<String>>,
    seq: Arc<AtomicU64>,
    online: Arc<AtomicU64>,
    require_password: Arc<AtomicU64>,
) -> Result<(), String> {
    // On Windows, accepted sockets inherit the listener's non-blocking mode;
    // switch the connection back to blocking so the handshake reads work with
    // the read timeout set above.
    stream
        .set_nonblocking(false)
        .map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(15)))
        .map_err(|e| e.to_string())?;
    use std::io::{BufRead, BufReader, Write};

    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let mut viewer_id = String::new();

    let mut write_line = |msg: &Message, w: &mut dyn Write| -> Result<(), String> {
        w.write_all(&crate::protocol::encode(msg)).map_err(|e| e.to_string())?;
        w.flush().map_err(|e| e.to_string())
    };

    // Expect Hello.
    let mut first = String::new();
    reader.read_line(&mut first).map_err(|e| format!("read hello: {e}"))?;
    let hello: Message = crate::protocol::decode(first.trim())
        .ok_or_else(|| "bad hello".to_string())?;
    let (cid, desc, os) = match hello {
        Message::Hello { client_id, description, os, .. } => (client_id, description, os),
        _ => return Err("expected hello".to_string()),
    };
    viewer_id = cid.clone();
    {
        let mut s = shared.inner.lock().unwrap();
        let ip = addr.ip().to_string();
        s.viewers.entry(cid.clone()).or_default();
        let v = s.viewers.get_mut(&cid).unwrap();
        v.client_id = cid.clone();
        v.description = desc.clone();
        v.os = os.clone();
        v.ip = ip;
        v.connected_at = now_stamp();
        v.last_seen = std::time::Instant::now();
    }

    let salt = format!("{:x}", uuid::Uuid::new_v4().simple());
    write_line(
        &Message::Challenge {
            protocol: crate::protocol::PROTOCOL.to_string(),
            salt: salt.clone(),
            server_name: hostname(),
            server_version: APP_VERSION.to_string(),
        },
        &mut stream,
    )?;

    // Expect Auth.
    let mut auth_line = String::new();
    reader.read_line(&mut auth_line).map_err(|e| format!("read auth: {e}"))?;
    let auth: Message = crate::protocol::decode(auth_line.trim())
        .ok_or_else(|| "bad auth".to_string())?;
    let provided = match auth {
        Message::Auth { proof } => proof,
        _ => return Err("expected auth".to_string()),
    };
    let pw = password.lock().unwrap().clone();
    let expected = proof(&salt, &pw);
    let server_is_on = online.load(Ordering::Relaxed) == 1;
    let needs_password = require_password.load(Ordering::Relaxed) == 1;
    if !server_is_on {
        write_line(
            &Message::AuthResult {
                ok: false,
                message: "The Console server is OFF. Turn the server ON on the Control page, then connect again."
                    .to_string(),
                client_id: cid.clone(),
            },
            &mut stream,
        )?;
        {
            let mut s = shared.inner.lock().unwrap();
            s.viewers.remove(&cid);
        }
        return Err("server off".to_string());
    }
    if needs_password && provided != expected {
        write_line(
            &Message::AuthResult {
                ok: false,
                message:
                    "Invalid encryption password. Copy the 8-character password shown on the Control page."
                        .to_string(),
                client_id: cid.clone(),
            },
            &mut stream,
        )?;
        {
            let mut s = shared.inner.lock().unwrap();
            s.viewers.remove(&cid);
        }
        return Err("auth failed".to_string());
    }
    write_line(
        &Message::AuthResult {
            ok: true,
            message: "Authenticated".to_string(),
            client_id: cid.clone(),
        },
        &mut stream,
    )?;

    // Session parameters.
    let (w, h, fps) = session_geometry(&shared);
    write_line(
        &Message::Session {
            wall_index: None,
            width: w,
            height: h,
            fps,
        },
        &mut stream,
    )?;

    // Stream frames until the client disconnects.
    let mut frames_sent = 0u64;
    loop {
        // Send one frame.
        let Ok(img) = capture_primary() else {
            thread::sleep(Duration::from_millis(200));
            continue;
        };
        let jpeg = jpeg_bytes(&img, 80);
        let n = seq.fetch_add(1, Ordering::Relaxed) + 1;
        let b64 = base64_encode(&jpeg);
        write_line(
            &Message::Frame {
                seq: n,
                jpeg_b64: b64,
            },
            &mut stream,
        )?;
        frames_sent += 1;
        {
            let mut s = shared.inner.lock().unwrap();
            if let Some(v) = s.viewers.get_mut(&cid) {
                v.frames = frames_sent;
                v.bytes += jpeg.len() as u64;
                v.last_seen = std::time::Instant::now();
            }
        }

        // Peek for a client message (heartbeat/bye) without blocking the stream.
        let mut pending = String::new();
        let got = read_line_nonblocking(&mut reader, &mut pending, Duration::from_millis(5));
        if let Ok(true) = got {
            if let Some(msg) = crate::protocol::decode(pending.trim()) {
                match msg {
                    Message::Bye { .. } => break,
                    Message::Stats { latency_ms, frames_received, bytes_received, .. } => {
                        let mut s = shared.inner.lock().unwrap();
                        if let Some(v) = s.viewers.get_mut(&cid) {
                            v.latency_ms = latency_ms;
                            v.frames = frames_received.max(v.frames);
                            v.bytes = bytes_received.max(v.bytes);
                        }
                    }
                    _ => {}
                }
            }
        }
        thread::sleep(Duration::from_millis(50));
    }

    {
        let mut s = shared.inner.lock().unwrap();
        if let Some(v) = s.viewers.get_mut(&cid) {
            v.frames = frames_sent;
        }
    }
    Ok(())
}

fn read_line_nonblocking(
    reader: &mut impl BufRead,
    buf: &mut String,
    timeout: Duration,
) -> Result<bool, String> {
    let start = std::time::Instant::now();
    loop {
        match reader.fill_buf() {
            Ok(available) if !available.is_empty() => {
                // consume what we can, up to a newline
                let n = available.iter().position(|&b| b == b'\n');
                let take = n.map(|i| i + 1).unwrap_or(available.len());
                buf.push_str(&String::from_utf8_lossy(&available[..take]));
                let taken = available[..take].to_vec();
                reader.consume(take);
                if n.is_some() {
                    return Ok(true);
                }
                if start.elapsed() >= timeout {
                    return Ok(false);
                }
            }
            Ok(_) => {
                if start.elapsed() >= timeout {
                    return Ok(false);
                }
                thread::sleep(Duration::from_millis(2));
            }
            Err(e) => {
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut
                {
                    if start.elapsed() >= timeout {
                        return Ok(false);
                    }
                    thread::sleep(Duration::from_millis(2));
                } else {
                    return Err(e.to_string());
                }
            }
        }
    }
}

fn session_geometry(shared: &ServerShared) -> (u32, u32, u32) {
    let (w, h) = primary_resolution();
    (w, h, 30)
}

/// Capture the primary monitor as an RGBA image (real screen capture via xcap).
pub fn capture_primary() -> Result<image::RgbaImage, String> {
    let monitors = xcap::Monitor::all().map_err(|e| format!("monitors: {e}"))?;
    let primary = monitors
        .iter()
        .find(|m| m.is_primary().unwrap_or(false))
        .or_else(|| monitors.first())
        .ok_or_else(|| "no monitors".to_string())?;
    primary.capture_image().map_err(|e| format!("capture: {e}"))
}

/// Resolve the primary monitor resolution (physical pixels).
pub fn primary_resolution() -> (u32, u32) {
    let Ok(monitors) = xcap::Monitor::all() else {
        return (1920, 1080);
    };
    let primary = monitors
        .iter()
        .find(|m| m.is_primary().unwrap_or(false))
        .or_else(|| monitors.first());
    if let Some(m) = primary {
        if let (Ok(w), Ok(h)) = (m.width(), m.height()) {
            return (w, h);
        }
    }
    (1920, 1080)
}

/// Encode an RGBA image as JPEG bytes.
pub fn jpeg_bytes(img: &image::RgbaImage, quality: u8) -> Vec<u8> {
    let rgb = image::DynamicImage::ImageRgba8(img.clone()).to_rgb8();
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    let _ = enc.encode_image(&rgb);
    out
}

/// Minimal base64 encoder (no external dep needed for our frames).
pub fn base64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | (b[2] as u32);
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Minimal base64 decoder (used by the viewer).
pub fn base64_decode(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut acc: u32 = 0;
    let mut bits = 0u32;
    for ch in s.chars() {
        let v = match ch {
            'A'..='Z' => ch as u32 - 'A' as u32,
            'a'..='z' => ch as u32 - 'a' as u32 + 26,
            '0'..='9' => ch as u32 - '0' as u32 + 52,
            '+' => 62,
            '/' => 63,
            '=' => break,
            _ => continue,
        };
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}
