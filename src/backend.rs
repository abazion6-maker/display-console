//! Backend: real machine data (hostname, network adapters, IP addresses),
//! the TCP server (default port 29452 with auto-fallback), discovery
//! announcements, shared screen capture streaming and update checking.

use crate::audio::AudioHub;
use crate::crypto::{channel_bound_proof, AudioCipher, EphemeralKeyPair, StreamCipher};
use crate::protocol::{
    encode_binary_video_payload, BinaryPacket, LatencyProfile, Message, MonitorInfo,
    AUDIO_CHANNELS, AUDIO_SAMPLE_RATE, FRAME_TAG_JSON, FRAME_TAG_VIDEO,
};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::io::{BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const APP_VERSION: &str = "1.1.1";

/// Timestamp helper (YYYY-MM-DD HH:MM:SS local time).
pub fn now_stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

// ---------------------------------------------------------------------------
// Real machine data
// ---------------------------------------------------------------------------

/// Machine hostname.
pub fn hostname() -> String {
    gethostname::gethostname().to_string_lossy().to_string()
}

/// Real network adapters as tuples: (name, description, IPv4, speed Mbps,
/// interface type).
pub fn enumerate_adapters() -> Vec<(String, String, String, u32, String)> {
    let mut out = Vec::new();
    if let Ok(interfaces) = get_adapters_impl() {
        for (name, desc, ip, speed, kind) in interfaces {
            if ip.is_empty() {
                continue;
            }
            out.push((name, desc, ip, speed, kind));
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
    let key_path =
        r"SYSTEM\CurrentControlSet\Control\Network\{4D36E972-E325-11CE-BFC1-08002BE10318}";
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;
    let key = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(key_path)
        .map_err(|e| e.to_string())?;
    // (guid, driver_desc, connection_alias)
    let mut seen: Vec<(String, String, String)> = Vec::new();
    for name in key.enum_keys().filter_map(|r| r.ok()) {
        if let Ok(sub) = key.open_subkey(&name) {
            let desc = sub
                .get_value::<String, _>("DriverDesc")
                .or_else(|_| sub.get_value::<String, _>("Description"))
                .unwrap_or_default();
            if desc.is_empty() {
                continue;
            }
            let alias = sub
                .open_subkey("Connection")
                .and_then(|c| c.get_value::<String, _>("Name"))
                .unwrap_or_default();
            seen.push((name, desc, alias));
        }
    }

    if let Ok(list) = local_ip_address::list_afinet_netifas() {
        let mut ips: Vec<(String, String)> = Vec::new();
        for (ifname, ip) in list {
            if let IpAddr::V4(v4) = ip {
                if !v4.is_loopback() && !v4.is_link_local() {
                    ips.push((ifname, v4.to_string()));
                }
            }
        }
        let mut matched_ips: Vec<bool> = vec![false; ips.len()];
        for (guid, desc, alias) in seen {
            let idx = ips.iter().position(|(n, _)| {
                (!alias.is_empty() && n.eq_ignore_ascii_case(&alias))
                    || n.eq_ignore_ascii_case(&desc)
                    || n.contains(&desc)
                    || desc.contains(n)
            });
            let Some(i) = idx else {
                continue;
            };
            matched_ips[i] = true;
            let ip = ips[i].1.clone();
            let display_name = if alias.is_empty() {
                desc.clone()
            } else {
                format!("{desc} ({alias})")
            };
            let kind = infer_adapter_kind(&desc, &alias);
            out.push((display_name, guid, ip, 0, kind));
        }
        // Include any remaining active IPv4 interfaces that lacked a registry match.
        for ((ifname, ip), used) in ips.into_iter().zip(matched_ips) {
            if !used {
                let kind = infer_adapter_kind(&ifname, &ifname);
                out.push((ifname.clone(), ifname, ip, 0, kind));
            }
        }
    } else {
        for (guid, desc, _) in seen {
            out.push((
                desc,
                guid,
                "127.0.0.1".to_string(),
                0,
                "Ethernet".to_string(),
            ));
        }
    }
    Ok(out)
}

#[cfg(windows)]
fn infer_adapter_kind(desc: &str, alias: &str) -> String {
    let lower = format!("{desc} {alias}").to_lowercase();
    if lower.contains("wireless") || lower.contains("wi-fi") || lower.contains("wlan") {
        "IEEE 802.11".to_string()
    } else if lower.contains("virtual") || lower.contains("hyper-v") || lower.contains("vethernet")
    {
        "Virtual".to_string()
    } else {
        "Ethernet".to_string()
    }
}

#[cfg(not(windows))]
fn get_adapters_impl() -> Result<Vec<(String, String, String, u32, String)>, String> {
    let mut out = Vec::new();
    if let Ok(list) = local_ip_address::list_afinet_netifas() {
        for (ifname, ip) in list {
            if let IpAddr::V4(v4) = ip {
                if !v4.is_loopback() && !v4.is_link_local() {
                    out.push((
                        ifname.clone(),
                        ifname,
                        v4.to_string(),
                        0,
                        "Ethernet".to_string(),
                    ));
                }
            }
        }
    }
    Ok(out)
}

/// Simple profile classification.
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

/// Active TCP connections on the live console port (established state).
pub fn active_connections() -> Vec<(String, String)> {
    let suffix = format!(":{}", crate::protocol::active_tcp_port());
    let mut out = Vec::new();
    if let Ok(list) = get_active_tcp_impl(&suffix) {
        for (remote, local) in list {
            if local.ends_with(&suffix) {
                out.push((remote, local));
            }
        }
    }
    out
}

#[cfg(windows)]
fn get_active_tcp_impl(port_suffix: &str) -> Result<Vec<(String, String)>, String> {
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
        if local.ends_with(port_suffix) {
            result.push((remote.to_string(), local.to_string()));
        }
    }
    Ok(result)
}

#[cfg(not(windows))]
fn get_active_tcp_impl(_port_suffix: &str) -> Result<Vec<(String, String)>, String> {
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
// Update check, auto-download & auto-install
// ---------------------------------------------------------------------------

pub const DEFAULT_UPDATE_URL: &str =
    "https://raw.githubusercontent.com/abazion6-maker/display-console/main/version.txt";
pub const RELEASES_PAGE_URL: &str = "https://github.com/abazion6-maker/display-console/releases";
pub const RELEASES_API_URL: &str =
    "https://api.github.com/repos/abazion6-maker/display-console/releases/tags";

fn is_secure_update_metadata_url(url: &str) -> bool {
    url.starts_with("https://")
        || url.starts_with("http://127.0.0.1:")
        || url.starts_with("http://[::1]:")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub release_url: String,
    pub console_asset_url: Option<String>,
    pub console_asset_sha256: Option<String>,
    pub viewer_asset_url: Option<String>,
    pub viewer_asset_sha256: Option<String>,
    pub apk_asset_url: Option<String>,
    pub apk_asset_sha256: Option<String>,
}

/// Checks `version_url` for a newer release and resolves direct binary asset URLs
/// for auto-download and auto-install.
pub fn update_check(version_url: &str, local_version: &str) -> Result<Option<UpdateInfo>, String> {
    if !is_secure_update_metadata_url(version_url) {
        return Err("update metadata requires HTTPS (or a loopback-only test URL)".to_string());
    }
    let resp = ureq::get(version_url)
        .set(
            "User-Agent",
            &format!("HKM-Display-Console/{local_version}"),
        )
        .timeout(Duration::from_secs(8))
        .call()
        .map_err(|e| format!("update check: {e}"))?;
    if !is_secure_update_metadata_url(resp.get_url()) {
        return Err("update metadata redirects to an insecure URL".to_string());
    }
    let text = resp.into_string().map_err(|e| e.to_string())?;
    let Some(mut info) = parse_update_payload(&text, local_version) else {
        return Ok(None);
    };
    // Plain version.txt does not embed asset URLs; enrich via GitHub Releases tag API when reachable.
    if !text.trim_start().starts_with('{') && version_url.contains("githubusercontent.com") {
        let api_url = format!("{RELEASES_API_URL}/v{}", info.version);
        if let Ok(r) = ureq::get(&api_url)
            .set("Accept", "application/vnd.github+json")
            .set(
                "User-Agent",
                &format!("HKM-Display-Console/{local_version}"),
            )
            .timeout(Duration::from_secs(6))
            .call()
        {
            if r.get_url().starts_with("https://") {
                if let Ok(body) = r.into_string() {
                    if let Some(api_info) = parse_update_payload(&body, local_version) {
                        info.release_url = api_info.release_url;
                        if api_info.console_asset_url.is_some() {
                            info.console_asset_url = api_info.console_asset_url;
                            info.console_asset_sha256 = api_info.console_asset_sha256;
                        }
                        if api_info.viewer_asset_url.is_some() {
                            info.viewer_asset_url = api_info.viewer_asset_url;
                            info.viewer_asset_sha256 = api_info.viewer_asset_sha256;
                        }
                        if api_info.apk_asset_url.is_some() {
                            info.apk_asset_url = api_info.apk_asset_url;
                            info.apk_asset_sha256 = api_info.apk_asset_sha256;
                        }
                    }
                }
            }
        }
    }
    Ok(Some(info))
}

/// Parse a `version.txt` or GitHub Releases JSON payload against `local_version`.
pub fn parse_update_payload(text: &str, local_version: &str) -> Option<UpdateInfo> {
    let trimmed = text.trim();
    let (
        public,
        explicit_url,
        mut console_url,
        console_sha256,
        mut viewer_url,
        viewer_sha256,
        mut apk_url,
        apk_asset_sha256,
    ) = if trimmed.starts_with('{') {
        let v: serde_json::Value = serde_json::from_str(trimmed).ok()?;
        let tag = v
            .get("tag_name")
            .or_else(|| v.get("version"))
            .and_then(|x| x.as_str())
            .unwrap_or_default();
        let url = v
            .get("html_url")
            .or_else(|| v.get("download_url"))
            .and_then(|x| x.as_str())
            .map(|s| s.to_string());
        let mut c_url = None;
        let mut c_sha256 = None;
        let mut v_url = None;
        let mut v_sha256 = None;
        let mut a_url = None;
        let mut a_sha256 = None;
        if let Some(assets) = v.get("assets").and_then(|a| a.as_array()) {
            for asset in assets {
                let name = asset
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let dl = asset
                    .get("browser_download_url")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string());
                let digest = asset
                    .get("digest")
                    .and_then(|x| x.as_str())
                    .and_then(parse_sha256_digest);
                if name == "display-console.exe" && dl.is_some() {
                    c_url = dl;
                    c_sha256 = digest;
                } else if name == "display-viewer.exe" && dl.is_some() {
                    v_url = dl;
                    v_sha256 = digest;
                } else if name.ends_with(".apk") && dl.is_some() {
                    a_url = dl;
                    a_sha256 = digest;
                }
            }
        }
        (
            extract_version(tag),
            url,
            c_url,
            c_sha256,
            v_url,
            v_sha256,
            a_url,
            a_sha256,
        )
    } else {
        (
            extract_version(trimmed),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
    };
    if public.is_empty() {
        return None;
    }
    let local = local_version.trim().trim_start_matches(['v', 'V']);
    if !compare_versions(&public, local) {
        return None;
    }
    let release_url = explicit_url.unwrap_or_else(|| format!("{RELEASES_PAGE_URL}/tag/v{public}"));
    if console_url.is_none() {
        console_url = Some(format!(
            "{RELEASES_PAGE_URL}/download/v{public}/display-console.exe"
        ));
    }
    if viewer_url.is_none() {
        viewer_url = Some(format!(
            "{RELEASES_PAGE_URL}/download/v{public}/display-viewer.exe"
        ));
    }
    if apk_url.is_none() {
        apk_url = Some(format!(
            "{RELEASES_PAGE_URL}/download/v{public}/DisplayViewer-{public}.apk"
        ));
    }
    Some(UpdateInfo {
        version: public,
        release_url,
        console_asset_url: console_url,
        console_asset_sha256: console_sha256,
        viewer_asset_url: viewer_url,
        viewer_asset_sha256: viewer_sha256,
        apk_asset_url: apk_url,
        apk_asset_sha256,
    })
}

fn parse_sha256_digest(value: &str) -> Option<String> {
    let hex = value.trim().strip_prefix("sha256:")?;
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(hex.to_ascii_lowercase())
}

/// Stream an update binary to `dest`, reporting `(downloaded_bytes, total_bytes)`.
/// Rejects empty responses and non-PE payloads when `require_pe_magic` is true.
pub fn download_file_with_progress(
    url: &str,
    dest: &std::path::Path,
    require_pe_magic: bool,
    on_progress: impl FnMut(u64, u64),
) -> Result<u64, String> {
    download_file_inner(url, dest, require_pe_magic, None, on_progress)
}

/// Download and verify a release asset against GitHub's published SHA-256 digest.
/// Auto-update callers must use this entry point; unhashed custom endpoints are rejected.
pub fn download_file_with_sha256(
    url: &str,
    dest: &std::path::Path,
    require_pe_magic: bool,
    expected_sha256: &str,
    on_progress: impl FnMut(u64, u64),
) -> Result<u64, String> {
    if !url.starts_with("https://") {
        return Err("updates require an HTTPS download URL".to_string());
    }
    let expected = expected_sha256.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("release does not provide a valid SHA-256 asset digest".to_string());
    }
    download_file_inner(url, dest, require_pe_magic, Some(expected), on_progress)
}

fn download_file_inner(
    url: &str,
    dest: &std::path::Path,
    require_pe_magic: bool,
    expected_sha256: Option<String>,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<u64, String> {
    use std::io::Read;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create update dir: {e}"))?;
    }
    let resp = ureq::get(url)
        .set("User-Agent", &format!("HKM-Display-Console/{APP_VERSION}"))
        .timeout(Duration::from_secs(120))
        .call()
        .map_err(|e| format!("download failed: {e}"))?;
    if expected_sha256.is_some() && !resp.get_url().starts_with("https://") {
        return Err("update download redirects to a non-HTTPS URL".to_string());
    }
    let total = resp
        .header("Content-Length")
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(0);
    let mut reader = resp.into_reader();
    let partial = dest.with_file_name(format!(
        "{}.{}.part",
        dest.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("update"),
        uuid::Uuid::new_v4()
    ));
    let mut partial_guard = PartialDownload(Some(partial.clone()));
    let mut file = std::fs::File::create(&partial).map_err(|e| format!("create file: {e}"))?;
    let mut buf = vec![0u8; 65536];
    let mut downloaded = 0u64;
    let mut header = [0u8; 2];
    let mut header_len = 0usize;
    let mut hasher = Sha256::new();
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("read stream: {e}"))?;
        if n == 0 {
            break;
        }
        if header_len < 2 {
            let copy = (2 - header_len).min(n);
            header[header_len..header_len + copy].copy_from_slice(&buf[..copy]);
            header_len += copy;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("write file: {e}"))?;
        hasher.update(&buf[..n]);
        downloaded += n as u64;
        on_progress(downloaded, total);
    }
    file.flush().map_err(|e| format!("flush file: {e}"))?;
    drop(file);
    if downloaded == 0 {
        return Err("downloaded file was empty".to_string());
    }
    if require_pe_magic && (header_len < 2 || &header != b"MZ") {
        return Err("downloaded file is not a valid Windows executable".to_string());
    }
    if let Some(expected) = expected_sha256 {
        let actual = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        if actual != expected {
            return Err("downloaded file SHA-256 does not match the release digest".to_string());
        }
    }
    if dest.exists() {
        std::fs::remove_file(dest).map_err(|e| format!("replace existing update: {e}"))?;
    }
    std::fs::rename(&partial, dest).map_err(|e| format!("finalize update download: {e}"))?;
    partial_guard.0 = None;
    Ok(downloaded)
}

struct PartialDownload(Option<std::path::PathBuf>);

impl Drop for PartialDownload {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Generate a Windows batch helper that waits for `pid` to exit, backs up and
/// swaps the downloaded executable(s), relaunches HKM DISPLAY CONSOLE, and cleans up.
pub fn write_updater_script(
    script_path: &std::path::Path,
    pid: u32,
    current_console_exe: &std::path::Path,
    new_console_exe: &std::path::Path,
    new_viewer_exe: Option<&std::path::Path>,
) -> Result<(), String> {
    let target_dir = current_console_exe
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."));
    let viewer_target = target_dir.join("display-viewer.exe");
    let bak_console = format!("{}.bak", current_console_exe.display());
    let mut script = String::new();
    script.push_str("@echo off\r\n");
    script.push_str("setlocal\r\n");
    script.push_str(&format!("set \"PID={pid}\"\r\n"));
    script.push_str(&format!("set \"SRC={}\"\r\n", new_console_exe.display()));
    script.push_str(&format!(
        "set \"DST={}\"\r\n",
        current_console_exe.display()
    ));
    script.push_str(&format!("set \"BAK={bak_console}\"\r\n"));
    script.push_str("for /L %%I in (1,1,30) do (\r\n");
    script.push_str("  tasklist /FI \"PID eq %PID%\" /NH 2>nul | findstr /C:\"%PID%\" >nul\r\n");
    script.push_str("  if errorlevel 1 goto apply\r\n");
    script.push_str("  timeout /t 1 /nobreak >nul\r\n");
    script.push_str(")\r\n");
    script.push_str(":apply\r\n");
    script.push_str("for /L %%R in (1,1,10) do (\r\n");
    script.push_str("  if exist \"%BAK%\" del /f /q \"%BAK%\" >nul 2>&1\r\n");
    script.push_str("  if exist \"%DST%\" move /Y \"%DST%\" \"%BAK%\" >nul 2>&1\r\n");
    script.push_str("  move /Y \"%SRC%\" \"%DST%\" >nul 2>&1\r\n");
    script.push_str("  if exist \"%DST%\" goto viewer\r\n");
    script.push_str("  timeout /t 1 /nobreak >nul\r\n");
    script.push_str(")\r\n");
    script.push_str(
        "if exist \"%BAK%\" if not exist \"%DST%\" move /Y \"%BAK%\" \"%DST%\" >nul 2>&1\r\n",
    );
    script.push_str(":viewer\r\n");
    if let Some(v_src) = new_viewer_exe {
        script.push_str(&format!("set \"VSRC={}\"\r\n", v_src.display()));
        script.push_str(&format!("set \"VDST={}\"\r\n", viewer_target.display()));
        script.push_str(&format!("set \"VBAK={}.bak\"\r\n", viewer_target.display()));
        script.push_str("if exist \"%VSRC%\" (\r\n");
        script.push_str("  if exist \"%VBAK%\" del /f /q \"%VBAK%\" >nul 2>&1\r\n");
        script.push_str("  if exist \"%VDST%\" move /Y \"%VDST%\" \"%VBAK%\" >nul 2>&1\r\n");
        script.push_str("  move /Y \"%VSRC%\" \"%VDST%\" >nul 2>&1\r\n");
        script.push_str("  if not exist \"%VDST%\" if exist \"%VBAK%\" move /Y \"%VBAK%\" \"%VDST%\" >nul 2>&1\r\n");
        script.push_str(")\r\n");
    }
    script.push_str("start \"\" \"%DST%\"\r\n");
    script.push_str("del /f /q \"%~f0\" >nul 2>&1\r\n");
    std::fs::write(script_path, script).map_err(|e| format!("write updater script: {e}"))
}

/// Write and spawn a detached self-update helper so replacing the running EXE succeeds.
pub fn launch_self_updater(
    new_exe: &std::path::Path,
    extra_viewer_exe: Option<&std::path::Path>,
    script_name: &str,
) -> Result<(), String> {
    let current_exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let script_path = new_exe
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join(script_name);
    write_updater_script(
        &script_path,
        std::process::id(),
        &current_exe,
        new_exe,
        extra_viewer_exe,
    )?;
    let mut cmd = std::process::Command::new("cmd.exe");
    cmd.args(["/C", &script_path.to_string_lossy()]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        cmd.creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS);
    }
    cmd.spawn()
        .map_err(|e| format!("spawn updater script: {e}"))?;
    Ok(())
}

/// Write and spawn the detached console self-update helper so replacing the running EXE succeeds.
pub fn launch_updater_and_apply(
    new_console_exe: &std::path::Path,
    new_viewer_exe: Option<&std::path::Path>,
) -> Result<(), String> {
    launch_self_updater(new_console_exe, new_viewer_exe, "apply_hkm_update.cmd")
}

// ---------------------------------------------------------------------------
// Virtual Display Driver (Option 2: UMDF 2 / IddCx 1.4) integration
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct VirtualDisplayStatus {
    pub package_present: bool,
    pub installed: bool,
    pub monitor_count: u32,
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
    pub driver_dir: Option<std::path::PathBuf>,
}

pub fn find_driver_dir() -> Option<std::path::PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("driver"));
            if let Some(p1) = dir.parent() {
                candidates.push(p1.join("driver"));
                if let Some(p2) = p1.parent() {
                    candidates.push(p2.join("driver"));
                }
            }
        }
    }
    candidates.push(std::path::PathBuf::from("driver"));
    candidates.push(std::path::PathBuf::from("app").join("driver"));
    candidates
        .into_iter()
        .find(|p| p.join("dist").join("HkmVirtualDisplay.inf").exists())
}

pub fn virtual_display_status() -> VirtualDisplayStatus {
    let driver_dir = find_driver_dir();
    let package_present = driver_dir.is_some();
    let mut installed = false;
    let mut monitor_count = 1u32;
    let mut width = 1920u32;
    let mut height = 1080u32;
    let mut refresh = 60u32;

    #[cfg(windows)]
    {
        use winreg::enums::*;
        use winreg::RegKey;
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        if let Ok(k) = hklm.open_subkey("SOFTWARE\\HKMDisplayConsole\\VirtualDisplay") {
            monitor_count = k
                .get_value::<u32, _>("MonitorCount")
                .unwrap_or(1)
                .clamp(1, 4);
            width = k.get_value::<u32, _>("PreferredWidth").unwrap_or(1920);
            height = k.get_value::<u32, _>("PreferredHeight").unwrap_or(1080);
            refresh = k.get_value::<u32, _>("PreferredRefresh").unwrap_or(60);
        }
        if let Ok(out) = std::process::Command::new("pnputil")
            .args(["/enum-devices", "/hardwareid", "Root\\HkmVirtualDisplay"])
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            installed = text.contains("Instance ID:");
        }
    }

    VirtualDisplayStatus {
        package_present,
        installed,
        monitor_count,
        width,
        height,
        refresh,
        driver_dir,
    }
}

pub fn launch_virtual_display_script(
    script_name: &str,
    script_args: &[String],
) -> Result<(), String> {
    let dir = find_driver_dir().ok_or_else(|| {
        "Driver package not found (expected driver/dist/HkmVirtualDisplay.inf next to the app)."
            .to_string()
    })?;
    let script = dir.join("scripts").join(script_name);
    if !script.exists() {
        return Err(format!("Missing driver script: {}", script.display()));
    }
    #[cfg(windows)]
    {
        let mut arg_list = format!("-ExecutionPolicy Bypass -File \"{}\"", script.display());
        for a in script_args {
            arg_list.push(' ');
            arg_list.push_str(a);
        }
        let ps_cmd = format!(
            "Start-Process -FilePath powershell.exe -Verb RunAs -ArgumentList '{}'",
            arg_list.replace('\'', "''")
        );
        std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_cmd])
            .spawn()
            .map_err(|e| format!("launch elevated script: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = script_args;
        Err("Virtual display driver management is only supported on Windows.".to_string())
    }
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
// Shared screen capture cache (captures, scales, and encodes once per tick)
// ---------------------------------------------------------------------------

struct CachedFrame {
    seq: u64,
    captured_at: Instant,
    monitor_id: u32,
    monitor_name: String,
    width: u32,
    height: u32,
    signature: u64,
    jpeg: Arc<Vec<u8>>,
    b64: Mutex<Option<Arc<String>>>,
}

impl CachedFrame {
    fn base64(&self) -> Arc<String> {
        let mut guard = self.b64.lock().unwrap();
        if let Some(existing) = guard.as_ref() {
            return existing.clone();
        }
        let enc = Arc::new(base64_encode(&self.jpeg));
        *guard = Some(enc.clone());
        enc
    }
}

struct FrameBroadcaster {
    seq: AtomicU64,
    caches: Mutex<HashMap<(u32, u8), Arc<CachedFrame>>>,
    rgb_scratch: Mutex<Vec<u8>>,
}

/// Fast sampled FNV-1a signature to detect unchanged frames without scanning every byte.
fn frame_signature(raw: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let step = (raw.len() / 2048).max(16);
    let mut i = 0;
    while i < raw.len() {
        h ^= raw[i] as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
        i += step;
    }
    h ^= raw.len() as u64;
    h
}

impl FrameBroadcaster {
    fn new() -> Self {
        Self {
            seq: AtomicU64::new(0),
            caches: Mutex::new(HashMap::new()),
            rgb_scratch: Mutex::new(Vec::new()),
        }
    }

    fn next_frame(
        &self,
        monitor_id: Option<u32>,
        profile: LatencyProfile,
        last_sent_seq: u64,
    ) -> Result<(u32, String, u64, u32, u32, Arc<Vec<u8>>, Arc<CachedFrame>), String> {
        let key = (monitor_id.unwrap_or(0), profile.as_u8());
        let ttl = Duration::from_millis(profile.tick_ms().max(12));
        {
            let guard = self.caches.lock().unwrap();
            if let Some(cached) = guard.get(&key) {
                if cached.seq > last_sent_seq && cached.captured_at.elapsed() < ttl {
                    return Ok((
                        cached.monitor_id,
                        cached.monitor_name.clone(),
                        cached.seq,
                        cached.width,
                        cached.height,
                        cached.jpeg.clone(),
                        cached.clone(),
                    ));
                }
            }
        }

        let (actual_id, actual_name, raw_img) = capture_monitor(monitor_id)?;
        let (orig_w, orig_h) = (raw_img.width(), raw_img.height());
        let max_w = profile.max_width();
        let img = if max_w > 0 && orig_w > max_w {
            let nh = ((orig_h as u64 * max_w as u64) / orig_w.max(1) as u64).max(1) as u32;
            image::imageops::resize(&raw_img, max_w, nh, image::imageops::FilterType::Nearest)
        } else {
            raw_img
        };
        let (w, h) = (img.width(), img.height());
        let sig = frame_signature(img.as_raw());

        // Reuse the previous encoded JPEG if the frame hasn't visually changed within 120 ms.
        {
            let guard = self.caches.lock().unwrap();
            if let Some(prev) = guard.get(&key) {
                if prev.signature == sig
                    && prev.width == w
                    && prev.height == h
                    && prev.captured_at.elapsed() < Duration::from_millis(120)
                {
                    let seq = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
                    let clone = Arc::new(CachedFrame {
                        seq,
                        captured_at: Instant::now(),
                        monitor_id: actual_id,
                        monitor_name: actual_name.clone(),
                        width: w,
                        height: h,
                        signature: sig,
                        jpeg: prev.jpeg.clone(),
                        b64: Mutex::new(prev.b64.lock().unwrap().clone()),
                    });
                    drop(guard);
                    let mut wguard = self.caches.lock().unwrap();
                    wguard.insert(key, clone.clone());
                    return Ok((actual_id, actual_name, seq, w, h, clone.jpeg.clone(), clone));
                }
            }
        }

        let jpeg = {
            let mut scratch = self.rgb_scratch.lock().unwrap();
            jpeg_bytes_with_scratch(&img, profile.jpeg_quality(), &mut scratch)
        };
        let jpeg_arc = Arc::new(jpeg);
        let seq = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        let entry = Arc::new(CachedFrame {
            seq,
            captured_at: Instant::now(),
            monitor_id: actual_id,
            monitor_name: actual_name.clone(),
            width: w,
            height: h,
            signature: sig,
            jpeg: jpeg_arc.clone(),
            b64: Mutex::new(None),
        });

        let mut guard = self.caches.lock().unwrap();
        guard.insert(key, entry.clone());
        let actual_key = (actual_id, profile.as_u8());
        if actual_key != key {
            guard.insert(actual_key, entry.clone());
        }
        Ok((actual_id, actual_name, seq, w, h, jpeg_arc, entry))
    }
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
    /// viewer id -> active viewer info
    pub viewers: HashMap<String, ViewerSession>,
    /// disconnect events drained by the UI thread
    pub disconnected: Vec<DisconnectedEvent>,
    pub running: bool,
    pub last_frame_seq: u64,
}

#[derive(Clone, Debug)]
pub struct DisconnectedEvent {
    pub client_id: String,
    pub description: String,
    pub os: String,
    pub ip: String,
    pub connected_at: String,
    pub disconnected_at: String,
    pub reason: String,
}

#[derive(Clone)]
pub struct ViewerSession {
    pub client_id: String,
    pub description: String,
    pub os: String,
    pub ip: String,
    pub remote_addr: String,
    pub local_addr: String,
    pub width: u32,
    pub height: u32,
    pub monitor_id: u32,
    pub monitor_name: String,
    pub connected_at: String,
    pub frames: u64,
    pub bytes: u64,
    pub bits_per_sec: u64,
    pub fps: f32,
    pub latency_ms: f32,
    pub last_seen: Instant,
    pub encrypted: bool,
    pub sas: String,
}

impl Default for ViewerSession {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            description: String::new(),
            os: String::new(),
            ip: String::new(),
            remote_addr: String::new(),
            local_addr: String::new(),
            width: 0,
            height: 0,
            monitor_id: 0,
            monitor_name: String::new(),
            connected_at: String::new(),
            frames: 0,
            bytes: 0,
            bits_per_sec: 0,
            fps: 0.0,
            latency_ms: 0.0,
            last_seen: Instant::now(),
            encrypted: false,
            sas: String::new(),
        }
    }
}

pub struct ServerHandle {
    pub shared: ServerShared,
    pub stop: Arc<AtomicU64>,
    pub discovery: Arc<AtomicU64>,
    /// 1 while the server is ON and accepting viewers, 0 while it is OFF.
    pub online: Arc<AtomicU64>,
    /// 1 when access-code protection is ON, 0 when viewers may join
    /// without entering the access code.
    pub require_password: Arc<AtomicU64>,
    /// When true (default), reject unencrypted plaintext viewer handshakes.
    pub require_encryption: Arc<AtomicBool>,
    /// Current access code (shared with the UI so the viewer
    /// handshake always matches what the user set).
    pub password: Arc<Mutex<String>>,
    /// Default capture monitor ID (0 = primary monitor).
    pub default_monitor: Arc<AtomicU32>,
    /// Per-viewer capture monitor overrides (client_id -> monitor_id; 0/absent = follow default).
    pub client_monitors: Arc<Mutex<HashMap<String, u32>>>,
    /// Streaming latency vs sharpness preset (0 = UltraLow, 1 = Balanced, 2 = Sharp).
    pub latency_profile: Arc<AtomicU8>,
    /// Shared WASAPI loopback audio streaming hub.
    pub audio_hub: Arc<AudioHub>,
    /// Actual TCP port bound by the listener (may differ from preferred when auto-switched).
    pub bound_port: u16,
    /// Set when the preferred port was already occupied and startup auto-switched.
    pub auto_switched_from: Option<u16>,
}

const MAX_VIEWER_CONNECTIONS: u32 = 32;
const MAX_AUTH_FAILURES_PER_WINDOW: u32 = 5;
const AUTH_FAILURE_WINDOW: Duration = Duration::from_secs(60);
type AuthFailures = Arc<Mutex<HashMap<IpAddr, (u32, Instant)>>>;

struct ConnectionPermit(Arc<AtomicU32>);

impl ConnectionPermit {
    fn try_acquire(active: Arc<AtomicU32>) -> Option<Self> {
        let mut current = active.load(Ordering::Relaxed);
        loop {
            if current >= MAX_VIEWER_CONNECTIONS {
                return None;
            }
            match active.compare_exchange_weak(
                current,
                current + 1,
                Ordering::AcqRel,
                Ordering::Relaxed,
            ) {
                Ok(_) => return Some(Self(active)),
                Err(actual) => current = actual,
            }
        }
    }
}

impl Drop for ConnectionPermit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn auth_is_rate_limited(peer: IpAddr, failures: &AuthFailures) -> bool {
    let mut map = failures.lock().unwrap();
    match map.get(&peer).copied() {
        Some((count, started)) if started.elapsed() < AUTH_FAILURE_WINDOW => {
            count >= MAX_AUTH_FAILURES_PER_WINDOW
        }
        Some(_) => {
            map.remove(&peer);
            false
        }
        None => false,
    }
}

fn record_auth_failure(peer: IpAddr, failures: &AuthFailures) {
    let now = Instant::now();
    let mut map = failures.lock().unwrap();
    if !map.contains_key(&peer) && map.len() >= 2048 {
        map.retain(|_, (_, started)| started.elapsed() < AUTH_FAILURE_WINDOW);
        if map.len() >= 2048 {
            if let Some(oldest_peer) = map
                .iter()
                .min_by_key(|(_, (_, started))| *started)
                .map(|(peer, _)| *peer)
            {
                map.remove(&oldest_peer);
            }
        }
    }
    let entry = map.entry(peer).or_insert((0, now));
    if entry.1.elapsed() >= AUTH_FAILURE_WINDOW {
        *entry = (0, now);
    }
    entry.0 = entry.0.saturating_add(1);
}

fn clear_auth_failures(peer: IpAddr, failures: &AuthFailures) {
    failures.lock().unwrap().remove(&peer);
}

impl ServerHandle {
    pub fn stop(&self) {
        self.stop.store(1, Ordering::Relaxed);
        self.online.store(0, Ordering::Relaxed);
        self.audio_hub.stop();
        crate::protocol::set_bound_tcp_port(0);
        let mut s = self.shared.inner.lock().unwrap();
        s.running = false;
    }
    pub fn discovery_enabled(&self) -> bool {
        self.discovery.load(Ordering::Relaxed) == 1
    }
    pub fn set_discovery(&self, on: bool) {
        self.discovery
            .store(if on { 1 } else { 0 }, Ordering::Relaxed);
    }
    pub fn set_online(&self, on: bool) {
        self.online.store(if on { 1 } else { 0 }, Ordering::Relaxed);
    }
    pub fn set_require_password(&self, on: bool) {
        self.require_password
            .store(if on { 1 } else { 0 }, Ordering::Relaxed);
    }
    pub fn set_require_encryption(&self, on: bool) {
        self.require_encryption.store(on, Ordering::Relaxed);
    }
    pub fn set_password(&self, password: &str) {
        let mut p = self.password.lock().unwrap();
        *p = password.to_string();
    }
    pub fn set_default_monitor(&self, monitor_id: u32) {
        self.default_monitor.store(monitor_id, Ordering::Relaxed);
    }
    pub fn set_latency_profile(&self, profile: LatencyProfile) {
        self.latency_profile
            .store(profile.as_u8(), Ordering::Relaxed);
    }
    pub fn set_audio_enabled(&self, on: bool) {
        self.audio_hub.set_enabled(on);
    }
    pub fn audio_capturing(&self) -> bool {
        self.audio_hub.is_capturing()
    }
    pub fn set_client_monitor(&self, client_id: &str, monitor_id: u32) {
        let mut map = self.client_monitors.lock().unwrap();
        if monitor_id == 0 {
            map.remove(client_id);
        } else {
            map.insert(client_id.to_string(), monitor_id);
        }
    }
}

/// Bind `preferred` TCP port, automatically falling back to the next free port
/// in `preferred+1..=preferred+30` (or an OS-assigned ephemeral port) if busy.
pub fn bind_with_fallback(preferred: u16) -> Result<(TcpListener, u16, Option<u16>), String> {
    let mut last_err = None;
    let max_offset = 30u16;
    for offset in 0..=max_offset {
        let Some(candidate) = preferred.checked_add(offset) else {
            break;
        };
        match TcpListener::bind(SocketAddr::new(
            IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            candidate,
        )) {
            Ok(listener) => {
                let switched = if offset == 0 { None } else { Some(preferred) };
                return Ok((listener, candidate, switched));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                last_err = Some(e);
                continue;
            }
            Err(e) => return Err(format!("bind {candidate}: {e}")),
        }
    }
    let listener = TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0))
        .map_err(|e| {
            let prev = last_err
                .map(|p| format!(" (preferred {preferred}: {p})"))
                .unwrap_or_default();
            format!("bind fallback port: {e}{prev}")
        })?;
    let actual = listener
        .local_addr()
        .map(|a| a.port())
        .map_err(|e| format!("local_addr: {e}"))?;
    Ok((listener, actual, Some(preferred)))
}

/// Start the TCP listener (default port 29452 with automatic free-port fallback).
pub fn start_server(
    shared: ServerShared,
    password: Arc<Mutex<String>>,
) -> Result<ServerHandle, String> {
    start_server_with_config(shared, password, true, true, true)
}

/// Start the TCP listener with explicit initial server/auth/discovery flags so
/// there is no startup window before the UI syncs persisted state.
pub fn start_server_with_config(
    shared: ServerShared,
    password: Arc<Mutex<String>>,
    initial_online: bool,
    initial_require_password: bool,
    initial_discovery: bool,
) -> Result<ServerHandle, String> {
    let preferred = crate::protocol::tcp_port();
    let (listener, bound_port, auto_switched_from) = bind_with_fallback(preferred)?;
    crate::protocol::set_bound_tcp_port(bound_port);
    let stop = Arc::new(AtomicU64::new(0));
    let discovery = Arc::new(AtomicU64::new(if initial_discovery { 1 } else { 0 }));
    let online = Arc::new(AtomicU64::new(if initial_online { 1 } else { 0 }));
    let require_password = Arc::new(AtomicU64::new(if initial_require_password { 1 } else { 0 }));
    let require_encryption = Arc::new(AtomicBool::new(true));
    let default_monitor = Arc::new(AtomicU32::new(0));
    let client_monitors: Arc<Mutex<HashMap<String, u32>>> = Arc::new(Mutex::new(HashMap::new()));
    let active_connections = Arc::new(AtomicU32::new(0));
    let auth_failures: AuthFailures = Arc::new(Mutex::new(HashMap::new()));
    let latency_profile = Arc::new(AtomicU8::new(LatencyProfile::UltraLow.as_u8()));
    let audio_hub = Arc::new(AudioHub::new(false));
    {
        let mut s = shared.inner.lock().unwrap();
        s.running = true;
    }

    let handle = ServerHandle {
        shared: shared.clone(),
        stop: stop.clone(),
        discovery: discovery.clone(),
        online: online.clone(),
        require_password: require_password.clone(),
        require_encryption: require_encryption.clone(),
        password: password.clone(),
        default_monitor: default_monitor.clone(),
        client_monitors: client_monitors.clone(),
        latency_profile: latency_profile.clone(),
        audio_hub: audio_hub.clone(),
        bound_port,
        auto_switched_from,
    };

    let broadcaster = Arc::new(FrameBroadcaster::new());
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
                        let Some(connection_permit) =
                            ConnectionPermit::try_acquire(active_connections.clone())
                        else {
                            continue;
                        };
                        let shared = shared.clone();
                        let password = password.clone();
                        let stop = stop.clone();
                        let broadcaster = broadcaster.clone();
                        let online = online.clone();
                        let require_password = require_password.clone();
                        let require_encryption = require_encryption.clone();
                        let default_monitor = default_monitor.clone();
                        let client_monitors = client_monitors.clone();
                        let latency_profile = latency_profile.clone();
                        let audio_hub = audio_hub.clone();
                        let auth_failures = auth_failures.clone();
                        thread::Builder::new()
                            .name("viewer-conn".into())
                            .spawn(move || {
                                let _connection_permit = connection_permit;
                                if let Err(e) = handle_connection(
                                    stream,
                                    addr,
                                    shared,
                                    password,
                                    broadcaster,
                                    stop,
                                    online,
                                    require_password,
                                    require_encryption,
                                    default_monitor,
                                    client_monitors,
                                    latency_profile,
                                    audio_hub,
                                    auth_failures,
                                ) {
                                    eprintln!("viewer connection ended: {e}");
                                }
                            })
                            .ok();
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(20));
                    }
                    Err(_) => break,
                }
            }
            let mut s = shared.inner.lock().unwrap();
            s.running = false;
        })
        .map_err(|e| format!("spawn server: {e}"))?;

    // Discovery broadcast thread: announce on UDP so a viewer on the LAN
    // can find this console without typing an address.
    thread::Builder::new()
        .name("discovery".into())
        .spawn(move || loop {
            if stop_discovery.load(Ordering::Relaxed) != 0 {
                break;
            }
            if discovery.load(Ordering::Relaxed) == 1 {
                announce(bound_port);
            }
            thread::sleep(Duration::from_secs(2));
        })
        .ok();

    Ok(handle)
}

fn announce(bound_port: u16) {
    use std::net::UdpSocket;
    let Ok(sock) = UdpSocket::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0)) else {
        return;
    };
    sock.set_broadcast(true).ok();
    let text = format!(
        "DISPLAY-CONSOLE v{APP_VERSION} host={} ip={} port={bound_port}",
        hostname(),
        primary_ipv4(),
    );
    let _ = sock.send_to(
        text.as_bytes(),
        SocketAddr::new(
            IpAddr::V4(Ipv4Addr::BROADCAST),
            crate::protocol::DISCOVERY_PORT,
        ),
    );
    let _ = sock.send_to(
        text.as_bytes(),
        SocketAddr::new(
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            crate::protocol::DISCOVERY_PORT,
        ),
    );
}

enum ReaderEvent {
    Msg(Message),
    Eof(String),
}

struct SessionGuard {
    shared: ServerShared,
    audio_hub: Arc<AudioHub>,
    client_id: String,
    description: String,
    os: String,
    ip: String,
    connected_at: String,
    reason: String,
    active: bool,
}

impl Drop for SessionGuard {
    fn drop(&mut self) {
        if !self.active {
            return;
        }
        self.audio_hub.remove_target(&self.client_id);
        let mut s = self.shared.inner.lock().unwrap();
        s.viewers.remove(&self.client_id);
        s.disconnected.push(DisconnectedEvent {
            client_id: self.client_id.clone(),
            description: self.description.clone(),
            os: self.os.clone(),
            ip: self.ip.clone(),
            connected_at: self.connected_at.clone(),
            disconnected_at: now_stamp(),
            reason: self.reason.clone(),
        });
    }
}

fn write_line(msg: &Message, w: &mut dyn Write) -> Result<(), String> {
    w.write_all(&crate::protocol::encode(msg))
        .map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())
}

fn write_control(
    binary_mode: bool,
    tx_cipher: &mut Option<StreamCipher>,
    msg: &Message,
    w: &mut dyn Write,
) -> Result<(), String> {
    if let Some(c) = tx_cipher.as_mut() {
        let json = serde_json::to_vec(msg).map_err(|e| e.to_string())?;
        c.write_record(w, FRAME_TAG_JSON, &json)
            .map_err(|e| e.to_string())
    } else if binary_mode {
        crate::protocol::write_binary_json(w, msg).map_err(|e| e.to_string())
    } else {
        write_line(msg, w)
    }
}

fn check_stop_or_rx(
    stop: &AtomicU64,
    online: &AtomicU64,
    binary_mode: bool,
    tx_cipher: &mut Option<StreamCipher>,
    audio_cipher: &Option<Arc<AudioCipher>>,
    stream: &mut TcpStream,
    rx: &mpsc::Receiver<ReaderEvent>,
    last_rtt_bits: &AtomicU32,
    shared: &ServerShared,
    cid: &str,
    peer_ip: IpAddr,
    viewer_audio_port: u16,
    audio_hub: &AudioHub,
    latency_profile: &AtomicU8,
    client_monitors: &Mutex<HashMap<String, u32>>,
    guard: &mut SessionGuard,
) -> bool {
    if stop.load(Ordering::Relaxed) != 0 || online.load(Ordering::Relaxed) == 0 {
        let _ = write_control(
            binary_mode,
            tx_cipher,
            &Message::Bye {
                reason: "Console server stopped.".to_string(),
            },
            stream,
        );
        guard.reason = "Disconnected properly".to_string();
        return true;
    }

    while let Ok(evt) = rx.try_recv() {
        match evt {
            ReaderEvent::Msg(Message::Bye { .. }) => {
                guard.reason = "Disconnected properly".to_string();
                return true;
            }
            ReaderEvent::Eof(reason) => {
                guard.reason = reason;
                return true;
            }
            ReaderEvent::Msg(Message::SelectMonitor { monitor_id }) => {
                let mut map = client_monitors.lock().unwrap();
                if monitor_id == 0 {
                    map.remove(cid);
                } else {
                    map.insert(cid.to_string(), monitor_id);
                }
            }
            ReaderEvent::Msg(Message::SetAudio { enabled }) => {
                if enabled && viewer_audio_port > 0 {
                    audio_hub.register_target(
                        cid,
                        SocketAddr::new(peer_ip, viewer_audio_port),
                        audio_cipher.clone(),
                    );
                } else {
                    audio_hub.remove_target(cid);
                }
            }
            ReaderEvent::Msg(Message::SetLatencyProfile { profile }) => {
                latency_profile.store(
                    LatencyProfile::from_code(&profile).as_u8(),
                    Ordering::Relaxed,
                );
            }
            ReaderEvent::Msg(Message::Stats {
                latency_ms,
                frames_received,
                bytes_received,
                ack_seq,
                ..
            }) => {
                let measured = f32::from_bits(last_rtt_bits.load(Ordering::Relaxed));
                let rtt = if ack_seq > 0 && measured > 0.0 {
                    measured
                } else if latency_ms > 0.0 {
                    latency_ms
                } else {
                    measured
                };
                let mut s = shared.inner.lock().unwrap();
                if let Some(v) = s.viewers.get_mut(cid) {
                    v.latency_ms = rtt;
                    v.frames = frames_received.max(v.frames);
                    v.bytes = bytes_received.max(v.bytes);
                    v.last_seen = Instant::now();
                }
            }
            ReaderEvent::Msg(_) => {}
        }
    }
    false
}

fn resolve_target_monitor(
    cid: &str,
    client_monitors: &Mutex<HashMap<String, u32>>,
    default_monitor: &AtomicU32,
) -> Option<u32> {
    if let Some(&m) = client_monitors.lock().unwrap().get(cid) {
        if m > 0 {
            return Some(m);
        }
    }
    let def = default_monitor.load(Ordering::Relaxed);
    if def > 0 {
        return Some(def);
    }
    None
}

fn handle_connection(
    mut stream: TcpStream,
    addr: SocketAddr,
    shared: ServerShared,
    password: Arc<Mutex<String>>,
    broadcaster: Arc<FrameBroadcaster>,
    stop: Arc<AtomicU64>,
    online: Arc<AtomicU64>,
    require_password: Arc<AtomicU64>,
    require_encryption: Arc<AtomicBool>,
    default_monitor: Arc<AtomicU32>,
    client_monitors: Arc<Mutex<HashMap<String, u32>>>,
    latency_profile: Arc<AtomicU8>,
    audio_hub: Arc<AudioHub>,
    auth_failures: AuthFailures,
) -> Result<(), String> {
    stream.set_nonblocking(false).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(15)))
        .map_err(|e| e.to_string())?;
    stream.set_nodelay(true).ok();

    if auth_is_rate_limited(addr.ip(), &auth_failures) {
        return Err("authentication temporarily rate-limited".to_string());
    }

    let local_addr_str = stream
        .local_addr()
        .map(|a| a.to_string())
        .unwrap_or_default();
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);

    // Expect Hello (always JSON line so E2EE capability can be negotiated cleanly).
    let first =
        crate::protocol::read_bounded_line(&mut reader, crate::protocol::MAX_HANDSHAKE_LINE_BYTES)
            .map_err(|e| format!("read hello: {e}"))?
            .ok_or_else(|| "viewer closed before hello".to_string())?;
    let hello: Message =
        crate::protocol::decode(first.trim()).ok_or_else(|| "bad hello".to_string())?;
    let (
        cid,
        desc,
        os,
        hello_monitor_id,
        binary_mode,
        viewer_audio_port,
        wants_e2ee,
        client_pub,
        client_nonce,
    ) = match hello {
        Message::Hello {
            client_id,
            description,
            os,
            monitor_id,
            binary_frames,
            audio_port,
            e2ee,
            client_pub,
            client_nonce,
            ..
        } => (
            client_id,
            description,
            os,
            monitor_id,
            binary_frames,
            audio_port,
            e2ee,
            client_pub,
            client_nonce,
        ),
        _ => return Err("expected hello".to_string()),
    };

    let enc_required = require_encryption.load(Ordering::Relaxed);
    if enc_required && (!wants_e2ee || client_pub.is_none() || client_nonce.is_none()) {
        let _ = write_line(
            &Message::Error {
                message: "Encrypted transport (ECDH P-256 + AES-256-GCM) is required by this console. Update HKM Display Viewer.".to_string(),
            },
            &mut stream,
        );
        return Err("plaintext viewer rejected".to_string());
    }

    let salt = format!("{:x}", uuid::Uuid::new_v4().simple());
    let (mut tx_cipher, mut rx_cipher, audio_cipher, sas, server_pub_opt, client_pub_opt) =
        if wants_e2ee {
            let c_pub = client_pub.ok_or_else(|| "missing client_pub".to_string())?;
            let c_nonce = client_nonce.ok_or_else(|| "missing client_nonce".to_string())?;
            let kp = EphemeralKeyPair::generate()?;
            let s_pub = kp.public_b64.clone();
            let crypto = kp.derive_session(true, &salt, &c_nonce, &c_pub, &s_pub)?;
            (
                Some(crypto.tx),
                Some(crypto.rx),
                Some(Arc::new(crypto.audio)),
                crypto.sas,
                Some(s_pub),
                Some(c_pub),
            )
        } else {
            (None, None, None, String::new(), None, None)
        };
    let is_encrypted = tx_cipher.is_some();

    write_line(
        &Message::Challenge {
            protocol: crate::protocol::PROTOCOL.to_string(),
            salt: salt.clone(),
            server_name: hostname(),
            server_version: APP_VERSION.to_string(),
            e2ee: is_encrypted,
            server_pub: server_pub_opt.clone(),
        },
        &mut stream,
    )?;

    // Expect Auth (inside encrypted AES-256-GCM envelope when E2EE is negotiated).
    let auth: Message = if let Some(rx_c) = rx_cipher.as_mut() {
        let (tag, payload) = rx_c
            .read_record(&mut reader, crate::protocol::MAX_HANDSHAKE_LINE_BYTES)
            .map_err(|e| format!("read encrypted auth: {e}"))?
            .ok_or_else(|| "viewer closed before authentication".to_string())?;
        if tag != FRAME_TAG_JSON {
            return Err("expected json auth inside encrypted channel".to_string());
        }
        let text = std::str::from_utf8(&payload).map_err(|e| format!("utf8 auth: {e}"))?;
        crate::protocol::decode(text.trim()).ok_or_else(|| "bad auth".to_string())?
    } else {
        let auth_line = crate::protocol::read_bounded_line(
            &mut reader,
            crate::protocol::MAX_HANDSHAKE_LINE_BYTES,
        )
        .map_err(|e| format!("read auth: {e}"))?
        .ok_or_else(|| "viewer closed before authentication".to_string())?;
        crate::protocol::decode(auth_line.trim()).ok_or_else(|| "bad auth".to_string())?
    };

    let provided = match auth {
        Message::Auth { proof } => proof,
        _ => return Err("expected auth".to_string()),
    };
    let pw = password.lock().unwrap().clone();
    let expected =
        if let (Some(sp), Some(cp)) = (server_pub_opt.as_deref(), client_pub_opt.as_deref()) {
            channel_bound_proof(&salt, &pw, sp, cp)
        } else {
            proof(&salt, &pw)
        };
    let server_is_on = online.load(Ordering::Relaxed) == 1 && stop.load(Ordering::Relaxed) == 0;
    let needs_password = require_password.load(Ordering::Relaxed) == 1;
    if !server_is_on {
        write_control(
            binary_mode,
            &mut tx_cipher,
            &Message::AuthResult {
                ok: false,
                message: "The Console server is OFF. Turn the server ON on the Control page, then connect again."
                    .to_string(),
                client_id: cid,
            },
            &mut stream,
        )?;
        return Err("server off".to_string());
    }
    if needs_password && provided != expected {
        record_auth_failure(addr.ip(), &auth_failures);
        write_control(
            binary_mode,
            &mut tx_cipher,
            &Message::AuthResult {
                ok: false,
                message: "Invalid access code. Copy the current code shown on the Control page."
                    .to_string(),
                client_id: cid,
            },
            &mut stream,
        )?;
        return Err("auth failed".to_string());
    }
    clear_auth_failures(addr.ip(), &auth_failures);
    write_control(
        binary_mode,
        &mut tx_cipher,
        &Message::AuthResult {
            ok: true,
            message: "Authenticated".to_string(),
            client_id: cid.clone(),
        },
        &mut stream,
    )?;

    if let Some(req_mid) = hello_monitor_id.filter(|&m| m > 0) {
        let mut map = client_monitors.lock().unwrap();
        map.entry(cid.clone()).or_insert(req_mid);
    }

    // Session parameters including available host monitors, binary video, UDP audio & E2EE flags.
    let profile_now = LatencyProfile::from_u8(latency_profile.load(Ordering::Relaxed));
    let monitors = list_monitors();
    let target_mid = resolve_target_monitor(&cid, &client_monitors, &default_monitor);
    let active_mon = target_mid
        .and_then(|id| monitors.iter().find(|m| m.id == id))
        .or_else(|| monitors.iter().find(|m| m.is_primary))
        .or_else(|| monitors.first());
    let (mut active_mid, mut active_mname, w, h, fps) = if let Some(m) = active_mon {
        (
            m.id,
            m.name.clone(),
            m.width,
            m.height,
            profile_now.target_fps(),
        )
    } else {
        let (pw, ph, _pfps) = session_geometry();
        (0, "Primary".to_string(), pw, ph, profile_now.target_fps())
    };
    let audio_active = audio_hub.is_enabled() && viewer_audio_port > 0;
    if audio_active {
        audio_hub.register_target(
            &cid,
            SocketAddr::new(addr.ip(), viewer_audio_port),
            audio_cipher.clone(),
        );
    }
    write_control(
        binary_mode,
        &mut tx_cipher,
        &Message::Session {
            wall_index: None,
            width: w,
            height: h,
            fps,
            monitor_id: if active_mid > 0 {
                Some(active_mid)
            } else {
                None
            },
            monitors: monitors.clone(),
            binary_frames: binary_mode,
            audio_enabled: audio_active,
            audio_rate: AUDIO_SAMPLE_RATE,
            audio_channels: AUDIO_CHANNELS,
            latency_profile: profile_now.code().to_string(),
            encrypted: is_encrypted,
            sas: if is_encrypted {
                Some(sas.clone())
            } else {
                None
            },
        },
        &mut stream,
    )?;

    let ip = addr.ip().to_string();
    let connected_at = now_stamp();
    {
        let mut s = shared.inner.lock().unwrap();
        let v = s.viewers.entry(cid.clone()).or_default();
        v.client_id = cid.clone();
        v.description = desc.clone();
        v.os = os.clone();
        v.ip = ip.clone();
        v.remote_addr = addr.to_string();
        v.local_addr = local_addr_str;
        v.width = w;
        v.height = h;
        v.monitor_id = active_mid;
        v.monitor_name = active_mname.clone();
        v.connected_at = connected_at.clone();
        v.frames = 0;
        v.bytes = 0;
        v.bits_per_sec = 0;
        v.fps = 0.0;
        v.latency_ms = 0.0;
        v.last_seen = Instant::now();
        v.encrypted = is_encrypted;
        v.sas = sas.clone();
    }

    let mut guard = SessionGuard {
        shared: shared.clone(),
        audio_hub: audio_hub.clone(),
        client_id: cid.clone(),
        description: desc,
        os,
        ip,
        connected_at,
        reason: "Error: Connection Loss".to_string(),
        active: true,
    };

    // Dedicated non-stalling reader thread with instant RTT timestamp matching.
    let reader_stop = Arc::new(AtomicBool::new(false));
    let reader_stop_bg = reader_stop.clone();
    let sent_times: Arc<Mutex<VecDeque<(u64, Instant)>>> =
        Arc::new(Mutex::new(VecDeque::with_capacity(128)));
    let sent_times_bg = sent_times.clone();
    let last_rtt_bits = Arc::new(AtomicU32::new(0.0f32.to_bits()));
    let last_rtt_bg = last_rtt_bits.clone();
    let _ = reader
        .get_ref()
        .set_read_timeout(Some(Duration::from_millis(500)));
    let (rx_tx, rx) = mpsc::channel::<ReaderEvent>();
    let reader_handle = thread::Builder::new()
        .name("viewer-rx".into())
        .spawn(move || {
            let mut br = reader;
            let mut rx_c = rx_cipher;
            while !reader_stop_bg.load(Ordering::Relaxed) {
                let maybe_msg = if let Some(c) = rx_c.as_mut() {
                    match c.read_record(&mut br, crate::protocol::MAX_CONTROL_LINE_BYTES + 64) {
                        Ok(None) => Ok(None),
                        Ok(Some((FRAME_TAG_JSON, payload))) => {
                            match std::str::from_utf8(&payload) {
                                Ok(t) => Ok(crate::protocol::decode(t.trim())),
                                Err(e) => {
                                    Err(std::io::Error::new(std::io::ErrorKind::InvalidData, e))
                                }
                            }
                        }
                        Ok(Some(_)) => continue,
                        Err(e) => Err(e),
                    }
                } else if binary_mode {
                    match crate::protocol::read_binary_packet_with_limit(
                        &mut br,
                        crate::protocol::MAX_CONTROL_LINE_BYTES,
                    ) {
                        Ok(Some(BinaryPacket::Json(msg))) => Ok(Some(msg)),
                        Ok(Some(_)) => continue,
                        Ok(None) => Ok(None),
                        Err(e) => Err(e),
                    }
                } else {
                    match crate::protocol::read_bounded_line(
                        &mut br,
                        crate::protocol::MAX_CONTROL_LINE_BYTES,
                    ) {
                        Ok(None) => Ok(None),
                        Ok(Some(line)) => Ok(crate::protocol::decode(line.trim())),
                        Err(e) => Err(e),
                    }
                };
                match maybe_msg {
                    Ok(None) => {
                        let _ = rx_tx.send(ReaderEvent::Eof("Error: Connection Loss".to_string()));
                        break;
                    }
                    Ok(Some(msg)) => {
                        if let Message::Stats { ack_seq, .. } = &msg {
                            if *ack_seq > 0 {
                                let map = sent_times_bg.lock().unwrap();
                                if let Some((_, sent_at)) = map.iter().find(|(s, _)| *s == *ack_seq)
                                {
                                    let rtt = sent_at.elapsed().as_secs_f32() * 1000.0;
                                    last_rtt_bg.store(rtt.to_bits(), Ordering::Relaxed);
                                }
                            }
                        }
                        let is_bye = matches!(msg, Message::Bye { .. });
                        if rx_tx.send(ReaderEvent::Msg(msg)).is_err() || is_bye {
                            break;
                        }
                    }
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            || e.kind() == std::io::ErrorKind::TimedOut =>
                    {
                        continue;
                    }
                    Err(_) => {
                        let _ = rx_tx.send(ReaderEvent::Eof("Error: Connection Loss".to_string()));
                        break;
                    }
                }
            }
        })
        .ok();

    let mut frames_sent = 0u64;
    let mut total_bytes = 0u64;
    let mut last_seq = 0u64;
    let mut win_start = Instant::now();
    let mut win_bytes = 0u64;
    let mut win_frames = 0u64;
    let mut current_bps = 0u64;
    let mut current_fps = 0.0f32;
    let peer_ip = addr.ip();

    loop {
        if check_stop_or_rx(
            &stop,
            &online,
            binary_mode,
            &mut tx_cipher,
            &audio_cipher,
            &mut stream,
            &rx,
            &last_rtt_bits,
            &shared,
            &cid,
            peer_ip,
            viewer_audio_port,
            &audio_hub,
            &latency_profile,
            &client_monitors,
            &mut guard,
        ) {
            break;
        }

        let desired_mid = resolve_target_monitor(&cid, &client_monitors, &default_monitor);
        let cur_profile = LatencyProfile::from_u8(latency_profile.load(Ordering::Relaxed));
        let frame_start = Instant::now();
        let Ok((cap_mid, cap_name, seq, fw, fh, jpeg, cached)) =
            broadcaster.next_frame(desired_mid, cur_profile, last_seq)
        else {
            thread::sleep(Duration::from_millis(60));
            continue;
        };
        if cap_mid != active_mid {
            active_mid = cap_mid;
            active_mname = cap_name.clone();
            let _ = write_control(
                binary_mode,
                &mut tx_cipher,
                &Message::Session {
                    wall_index: None,
                    width: fw,
                    height: fh,
                    fps: cur_profile.target_fps(),
                    monitor_id: Some(active_mid),
                    monitors: list_monitors(),
                    binary_frames: binary_mode,
                    audio_enabled: audio_hub.is_enabled() && viewer_audio_port > 0,
                    audio_rate: AUDIO_SAMPLE_RATE,
                    audio_channels: AUDIO_CHANNELS,
                    latency_profile: cur_profile.code().to_string(),
                    encrypted: is_encrypted,
                    sas: if is_encrypted {
                        Some(sas.clone())
                    } else {
                        None
                    },
                },
                &mut stream,
            );
        }
        last_seq = seq;

        if check_stop_or_rx(
            &stop,
            &online,
            binary_mode,
            &mut tx_cipher,
            &audio_cipher,
            &mut stream,
            &rx,
            &last_rtt_bits,
            &shared,
            &cid,
            peer_ip,
            viewer_audio_port,
            &audio_hub,
            &latency_profile,
            &client_monitors,
            &mut guard,
        ) {
            break;
        }

        {
            let mut st = sent_times.lock().unwrap();
            if st.len() >= 128 {
                st.pop_front();
            }
            st.push_back((seq, Instant::now()));
        }

        let rtt_now = f32::from_bits(last_rtt_bits.load(Ordering::Relaxed));
        let send_res = if let Some(c) = tx_cipher.as_mut() {
            let payload = encode_binary_video_payload(seq, rtt_now, &jpeg);
            c.write_record(&mut stream, FRAME_TAG_VIDEO, &payload)
                .map_err(|e| e.to_string())
        } else if binary_mode {
            crate::protocol::write_binary_video(&mut stream, seq, rtt_now, &jpeg)
                .map_err(|e| e.to_string())
        } else {
            let b64 = cached.base64();
            write_line(
                &Message::Frame {
                    seq,
                    jpeg_b64: (*b64).clone(),
                    rtt_ms: rtt_now,
                },
                &mut stream,
            )
        };
        if let Err(e) = send_res {
            guard.reason = "Error: Connection Loss".to_string();
            drop(guard);
            reader_stop.store(true, Ordering::Relaxed);
            let _ = stream.shutdown(Shutdown::Both);
            if let Some(jh) = reader_handle {
                let _ = jh.join();
            }
            return Err(e);
        }

        let jpeg_len = jpeg.len();
        frames_sent += 1;
        total_bytes += jpeg_len as u64;
        win_frames += 1;
        win_bytes += jpeg_len as u64;
        let win_elapsed = win_start.elapsed().as_secs_f32();
        if win_elapsed >= 1.0 {
            current_bps = ((win_bytes as f64 * 8.0) / win_elapsed as f64) as u64;
            current_fps = win_frames as f32 / win_elapsed;
            win_start = Instant::now();
            win_bytes = 0;
            win_frames = 0;
        } else if current_bps == 0 && win_elapsed > 0.05 {
            current_bps = ((win_bytes as f64 * 8.0) / win_elapsed as f64) as u64;
            current_fps = win_frames as f32 / win_elapsed;
        }

        {
            let mut s = shared.inner.lock().unwrap();
            s.last_frame_seq = seq;
            if let Some(v) = s.viewers.get_mut(&cid) {
                v.width = fw;
                v.height = fh;
                v.monitor_id = active_mid;
                v.monitor_name = active_mname.clone();
                v.frames = frames_sent;
                v.bytes = total_bytes;
                v.bits_per_sec = current_bps;
                v.fps = current_fps;
                v.last_seen = Instant::now();
            }
        }

        let target = Duration::from_millis(cur_profile.tick_ms());
        let used = frame_start.elapsed();
        if used < target {
            thread::sleep(target - used);
        }
    }

    drop(guard);
    reader_stop.store(true, Ordering::Relaxed);
    let _ = stream.shutdown(Shutdown::Both);
    if let Some(jh) = reader_handle {
        let _ = jh.join();
    }
    Ok(())
}

fn session_geometry() -> (u32, u32, u32) {
    let (w, h) = primary_resolution();
    (w, h, 30)
}

/// List all captureable host monitors (primary first, then extended monitors
/// ordered left-to-right, top-to-bottom).
pub fn list_monitors() -> Vec<MonitorInfo> {
    let Ok(monitors) = xcap::Monitor::all() else {
        return Vec::new();
    };
    let mut out: Vec<MonitorInfo> = monitors
        .into_iter()
        .enumerate()
        .map(|(i, m)| {
            let id = m.id().unwrap_or((i + 1) as u32);
            let raw_name = m.name().unwrap_or_default().trim().to_string();
            let is_primary = m.is_primary().unwrap_or(false);
            let name = if raw_name.is_empty() {
                if is_primary {
                    format!("Display {} (Primary)", i + 1)
                } else {
                    format!("Display {}", i + 1)
                }
            } else {
                raw_name
            };
            let width = m.width().unwrap_or(1920);
            let height = m.height().unwrap_or(1080);
            let x = m.x().unwrap_or(0);
            let y = m.y().unwrap_or(0);
            MonitorInfo {
                id,
                name,
                width,
                height,
                x,
                y,
                is_primary,
            }
        })
        .collect();
    out.sort_by_key(|m| (!m.is_primary, m.x, m.y, m.id));
    out
}

/// Capture a specific monitor by `id` (or the primary monitor when `None` or missing).
pub fn capture_monitor(monitor_id: Option<u32>) -> Result<(u32, String, image::RgbaImage), String> {
    let monitors = xcap::Monitor::all().map_err(|e| format!("monitors: {e}"))?;
    let target = monitor_id
        .filter(|&id| id > 0)
        .and_then(|id| monitors.iter().find(|m| m.id().ok() == Some(id)))
        .or_else(|| monitors.iter().find(|m| m.is_primary().unwrap_or(false)))
        .or_else(|| monitors.first())
        .ok_or_else(|| "no monitors".to_string())?;
    let id = target.id().unwrap_or(1);
    let raw_name = target.name().unwrap_or_default().trim().to_string();
    let name = if raw_name.is_empty() {
        if target.is_primary().unwrap_or(false) {
            "Primary Display".to_string()
        } else {
            format!("Display {id}")
        }
    } else {
        raw_name
    };
    let img = target
        .capture_image()
        .map_err(|e| format!("capture: {e}"))?;
    Ok((id, name, img))
}

/// Capture a downscaled RGBA preview thumbnail for the console UI.
pub fn capture_preview_rgba(
    monitor_id: Option<u32>,
    max_width: u32,
) -> Result<(u32, String, u32, u32, Vec<u8>), String> {
    let (id, name, img) = capture_monitor(monitor_id)?;
    let (w, h) = (img.width(), img.height());
    let out = if w > max_width && max_width > 0 {
        let nh = ((h as u64 * max_width as u64) / w.max(1) as u64).max(1) as u32;
        image::imageops::resize(&img, max_width, nh, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let (pw, ph) = (out.width(), out.height());
    Ok((id, name, pw, ph, out.into_raw()))
}

/// Capture the primary monitor as an RGBA image (real screen capture via xcap).
pub fn capture_primary() -> Result<image::RgbaImage, String> {
    capture_monitor(None).map(|(_, _, img)| img)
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

/// Encode an RGBA image as JPEG bytes using a caller-owned reusable RGB buffer.
pub fn jpeg_bytes_with_scratch(img: &image::RgbaImage, quality: u8, rgb: &mut Vec<u8>) -> Vec<u8> {
    let (w, h) = (img.width(), img.height());
    let raw = img.as_raw();
    let needed = (w as usize) * (h as usize) * 3;
    if rgb.len() != needed {
        rgb.resize(needed, 0);
    }
    for (src, dst) in raw.chunks_exact(4).zip(rgb.chunks_exact_mut(3)) {
        dst[0] = src[0];
        dst[1] = src[1];
        dst[2] = src[2];
    }
    let mut out = Vec::with_capacity(needed / 12);
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    let _ = enc.encode(rgb, w, h, image::ExtendedColorType::Rgb8);
    out
}

/// Encode an RGBA image as JPEG bytes without cloning the full RGBA buffer.
pub fn jpeg_bytes(img: &image::RgbaImage, quality: u8) -> Vec<u8> {
    let mut scratch = Vec::new();
    jpeg_bytes_with_scratch(img, quality, &mut scratch)
}

/// Minimal base64 encoder.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_update_payload_handles_text_and_github_json() {
        assert_eq!(parse_update_payload("1.0.0\n", "1.0.0"), None);
        assert_eq!(parse_update_payload("0.9.5\n", "1.0.0"), None);
        let txt = parse_update_payload("1.2.0\n", "1.0.0").expect("plain version");
        assert_eq!(txt.version, "1.2.0");
        assert_eq!(txt.release_url, format!("{RELEASES_PAGE_URL}/tag/v1.2.0"));
        assert_eq!(
            txt.console_asset_url.as_deref(),
            Some("https://github.com/abazion6-maker/display-console/releases/download/v1.2.0/display-console.exe")
        );
        let gh = r#"{"tag_name":"v1.3.4","html_url":"https://github.com/abazion6-maker/display-console/releases/tag/v1.3.4","assets":[{"name":"display-console.exe","browser_download_url":"https://example.test/dc.exe"},{"name":"display-viewer.exe","browser_download_url":"https://example.test/dv.exe"}]}"#;
        let parsed = parse_update_payload(gh, "1.0.0").expect("gh json");
        assert_eq!(parsed.version, "1.3.4");
        assert_eq!(
            parsed.console_asset_url.as_deref(),
            Some("https://example.test/dc.exe")
        );
        assert_eq!(
            parsed.viewer_asset_url.as_deref(),
            Some("https://example.test/dv.exe")
        );
        assert_eq!(parse_update_payload(gh, "v1.3.4"), None);
    }

    #[test]
    fn update_check_reads_http_version_endpoint() {
        use std::io::Read;
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf);
                let body = "1.1.0\n";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        let url = format!("http://127.0.0.1:{port}/version.txt");
        let res = update_check(&url, "1.0.0")
            .expect("http update check")
            .expect("newer version");
        handle.join().ok();
        assert_eq!(res.version, "1.1.0");
        assert_eq!(res.release_url, format!("{RELEASES_PAGE_URL}/tag/v1.1.0"));
    }

    #[test]
    fn download_file_and_updater_script_work() {
        use std::io::Read;
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = listener.local_addr().unwrap().port();
        let payload = b"MZ-HKM-UPDATE-TEST-PAYLOAD".to_vec();
        let payload_srv = payload.clone();
        let handle = thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf);
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    payload_srv.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&payload_srv);
                let _ = stream.flush();
            }
        });
        let dir =
            std::env::temp_dir().join(format!("hkm_upd_test_{}", uuid::Uuid::new_v4().simple()));
        let dest = dir.join("display-console-9.9.9.exe");
        let mut last_bytes = 0u64;
        let bytes = download_file_with_progress(
            &format!("http://127.0.0.1:{port}/display-console.exe"),
            &dest,
            true,
            |d, _t| last_bytes = d,
        )
        .expect("download update");
        handle.join().ok();
        assert_eq!(bytes, payload.len() as u64);
        assert_eq!(last_bytes, payload.len() as u64);
        assert_eq!(std::fs::read(&dest).unwrap(), payload);

        let script = dir.join("apply.cmd");
        write_updater_script(
            &script,
            12345,
            &dir.join("display-console.exe"),
            &dest,
            None,
        )
        .expect("write updater script");
        let text = std::fs::read_to_string(&script).unwrap();
        assert!(text.contains("PID=12345"));
        assert!(text.contains("move /Y \"%SRC%\" \"%DST%\""));
        assert!(text.contains("start \"\" \"%DST%\""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bind_with_fallback_skips_occupied_port() {
        let blocker = TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0))
            .expect("bind blocker");
        let busy_port = blocker.local_addr().unwrap().port();
        let (fallback, actual, switched_from) =
            bind_with_fallback(busy_port).expect("fallback should succeed");
        assert_ne!(actual, busy_port);
        assert_eq!(switched_from, Some(busy_port));
        drop(fallback);
        drop(blocker);
    }
}
