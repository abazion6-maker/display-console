//! Display Viewer: async discovery, manual :port support, off-thread JPEG decoding,
//! interactive stream overlay and HKM Blue UI.

use crate::audio::UdpAudioReceiver;
use crate::backend;
use crate::protocol::{LatencyProfile, Message, MonitorInfo};
use eframe::egui;
use egui::{Align2, Color32, CornerRadius, Frame, Id, Margin, RichText, Sense, Stroke};
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

enum ViewerCmd {
    SelectMonitor(u32),
    SetAudio(bool),
    SetLatencyProfile(LatencyProfile),
}

enum ViewerUpdateEvent {
    Checked(Result<Option<backend::UpdateInfo>, String>),
    Progress {
        downloaded: u64,
        total: u64,
        label: String,
    },
    Ready(PathBuf),
    Error(String),
}

#[derive(Clone, Debug)]
struct DiscoveredServer {
    addr: IpAddr,
    port: u16,
    name: String,
    host: String,
    version: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConnState {
    Idle,
    Connecting,
    WaitingChallenge,
    WaitingAuth,
    Streaming,
    Failed,
    Disconnected,
}

struct DecodedFrame {
    image: egui::ColorImage,
    w: u32,
    h: u32,
    jpeg_len: usize,
    latency_ms: f32,
}

struct StreamFrame {
    jpeg: Vec<u8>,
    rtt_ms: f32,
    arrived_at: Instant,
}

enum StreamEvent {
    Decoded(DecodedFrame),
    Stage(ConnState, String, u32),
    SessionMeta(
        Option<u32>,
        Vec<MonitorInfo>,
        bool,
        LatencyProfile,
        bool,
        String,
    ),
    Failed(String),
    Finished(String),
}

pub struct ViewerApp {
    ctx: Option<egui::Context>,
    shot: Option<ShotState>,
    brand_tex: Option<egui::TextureHandle>,
    // discovery
    servers: Vec<DiscoveredServer>,
    scanning: bool,
    scan_rx: Option<Receiver<Vec<DiscoveredServer>>>,
    last_scan: Instant,
    // connection
    selected: Option<DiscoveredServer>,
    manual_addr: String,
    password: String,
    state: ConnState,
    status: String,
    // stream
    rx: Option<Receiver<StreamEvent>>,
    cmd_tx: Option<Sender<ViewerCmd>>,
    stop: Option<Arc<AtomicBool>>,
    texture: Option<egui::TextureHandle>,
    frame_w: u32,
    frame_h: u32,
    fps: u32,
    frames_received: u64,
    bytes_received: u64,
    last_frame_at: Option<Instant>,
    latency_ms: f32,
    show_overlay: bool,
    monitors: Vec<MonitorInfo>,
    active_monitor_id: Option<u32>,
    // audio & latency
    audio_enabled: bool,
    audio_active_on_host: bool,
    latency_profile: LatencyProfile,
    encrypted: bool,
    sas: String,
    // auto-update
    update_url: String,
    update_rx: Option<Receiver<ViewerUpdateEvent>>,
    update_checked: bool,
    update_checking: bool,
    update_available: Option<backend::UpdateInfo>,
    update_downloading: bool,
    update_progress: f32,
    update_label: String,
    update_error: Option<String>,
    update_should_close: bool,
}

struct ShotState {
    path: PathBuf,
    frames: u32,
    requested: bool,
    written: bool,
}

impl ViewerApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        shot_path: Option<PathBuf>,
        auto_connect: Option<String>,
        auto_password: Option<String>,
    ) -> Self {
        crate::theme::setup_style(&cc.egui_ctx);
        let mut app = Self {
            ctx: Some(cc.egui_ctx.clone()),
            shot: shot_path.map(|path| ShotState {
                path,
                frames: 0,
                requested: false,
                written: false,
            }),
            brand_tex: Some(cc.egui_ctx.load_texture(
                "hkm-viewer-brand",
                crate::theme::hkm_header_color_image(),
                egui::TextureOptions::LINEAR,
            )),
            servers: Vec::new(),
            scanning: false,
            scan_rx: None,
            last_scan: Instant::now() - Duration::from_secs(30),
            selected: None,
            manual_addr: "127.0.0.1".to_string(),
            password: String::new(),
            state: ConnState::Idle,
            status: "Ready. Scan for HKM DISPLAY CONSOLE hosts on your LAN.".to_string(),
            rx: None,
            cmd_tx: None,
            stop: None,
            texture: None,
            frame_w: 0,
            frame_h: 0,
            fps: 60,
            frames_received: 0,
            bytes_received: 0,
            last_frame_at: None,
            latency_ms: 0.0,
            show_overlay: true,
            monitors: Vec::new(),
            active_monitor_id: None,
            audio_enabled: false,
            audio_active_on_host: false,
            latency_profile: LatencyProfile::UltraLow,
            encrypted: false,
            sas: String::new(),
            update_url: std::env::var("HKM_UPDATE_URL")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| backend::DEFAULT_UPDATE_URL.to_string()),
            update_rx: None,
            update_checked: false,
            update_checking: false,
            update_available: None,
            update_downloading: false,
            update_progress: 0.0,
            update_label: String::new(),
            update_error: None,
            update_should_close: false,
        };
        if let Some(addr) = auto_connect {
            app.manual_addr = addr;
            if let Some(pw) = auto_password {
                app.password = pw;
            }
            app.select_manual();
            if app.selected.is_some() {
                app.connect();
            }
        } else if let Some(pw) = auto_password {
            app.password = pw;
        }
        if app.shot.is_none() {
            app.start_update_check();
        }
        app
    }

    fn start_update_check(&mut self) {
        if self.update_checking || self.update_downloading {
            return;
        }
        self.update_checking = true;
        self.update_error = None;
        let (tx, rx) = channel();
        self.update_rx = Some(rx);
        let url = self.update_url.clone();
        std::thread::Builder::new()
            .name("viewer-update-check".into())
            .spawn(move || {
                let res = backend::update_check(&url, backend::APP_VERSION);
                let _ = tx.send(ViewerUpdateEvent::Checked(res));
            })
            .ok();
    }

    fn start_update_install(&mut self) {
        if self.update_downloading {
            return;
        }
        let Some(info) = self.update_available.clone() else {
            return;
        };
        let Some(url) = info.viewer_asset_url else {
            self.update_error = Some("No viewer binary URL in release.".to_string());
            return;
        };
        let Some(expected_sha256) = info.viewer_asset_sha256 else {
            self.update_error = Some("Release metadata has no trusted viewer SHA-256 digest; automatic install is blocked.".to_string());
            return;
        };
        let version = info.version;
        self.update_downloading = true;
        self.update_progress = 0.0;
        self.update_label = format!("Downloading v{version}...");
        self.update_error = None;
        let (tx, rx) = channel();
        self.update_rx = Some(rx);
        std::thread::Builder::new()
            .name("viewer-update-dl".into())
            .spawn(move || {
                let dir = std::env::temp_dir().join("hkm-display-viewer-update");
                let dest = dir.join(format!("display-viewer-{version}.exe"));
                let tx_prog = tx.clone();
                match backend::download_file_with_sha256(
                    &url,
                    &dest,
                    true,
                    &expected_sha256,
                    move |d, t| {
                        let label = if t > 0 {
                            let pct = (d as f64 / t as f64 * 100.0).min(100.0);
                            format!("Downloading v{version} ({pct:.0}%)")
                        } else {
                            format!("Downloading v{version} ({:.1} MB)", d as f64 / 1_048_576.0)
                        };
                        let _ = tx_prog.send(ViewerUpdateEvent::Progress {
                            downloaded: d,
                            total: t,
                            label,
                        });
                    },
                ) {
                    Ok(_) => {
                        let _ = tx.send(ViewerUpdateEvent::Ready(dest));
                    }
                    Err(e) => {
                        let _ = tx.send(ViewerUpdateEvent::Error(e));
                    }
                }
            })
            .ok();
    }

    fn poll_updates(&mut self) {
        let mut events = Vec::new();
        if let Some(rx) = &self.update_rx {
            while let Ok(ev) = rx.try_recv() {
                events.push(ev);
            }
        }
        for ev in events {
            match ev {
                ViewerUpdateEvent::Checked(Ok(Some(info))) => {
                    self.update_checking = false;
                    self.update_checked = true;
                    self.update_rx = None;
                    self.status = format!(
                        "Update v{} available — click Install v{} in the footer.",
                        info.version, info.version
                    );
                    self.update_available = Some(info);
                }
                ViewerUpdateEvent::Checked(Ok(None)) => {
                    self.update_checking = false;
                    self.update_checked = true;
                    self.update_rx = None;
                    self.update_available = None;
                }
                ViewerUpdateEvent::Checked(Err(e)) => {
                    self.update_checking = false;
                    self.update_checked = true;
                    self.update_rx = None;
                    self.update_error = Some(e);
                }
                ViewerUpdateEvent::Progress {
                    downloaded,
                    total,
                    label,
                } => {
                    self.update_progress = if total > 0 {
                        (downloaded as f32 / total as f32).clamp(0.0, 1.0)
                    } else {
                        0.5
                    };
                    self.update_label = label;
                }
                ViewerUpdateEvent::Ready(path) => {
                    self.update_downloading = false;
                    self.update_rx = None;
                    match backend::launch_self_updater(&path, None, "apply_hkm_viewer_update.cmd") {
                        Ok(()) => {
                            self.update_should_close = true;
                        }
                        Err(e) => {
                            self.update_error = Some(e);
                        }
                    }
                }
                ViewerUpdateEvent::Error(e) => {
                    self.update_downloading = false;
                    self.update_rx = None;
                    self.update_error = Some(e);
                }
            }
        }
    }

    fn start_scan(&mut self) {
        if self.scanning {
            return;
        }
        self.scanning = true;
        self.last_scan = Instant::now();
        if !matches!(
            self.state,
            ConnState::Connecting
                | ConnState::WaitingChallenge
                | ConnState::WaitingAuth
                | ConnState::Streaming
        ) {
            self.status = "Scanning the local network for HKM DISPLAY CONSOLE...".to_string();
        }
        let (tx, rx) = channel::<Vec<DiscoveredServer>>();
        self.scan_rx = Some(rx);
        std::thread::Builder::new()
            .name("viewer-discover".into())
            .spawn(move || {
                let found = discover();
                let _ = tx.send(found);
            })
            .ok();
    }

    fn poll_scan(&mut self) {
        let Some(rx) = &self.scan_rx else {
            return;
        };
        if let Ok(found) = rx.try_recv() {
            self.servers = found;
            self.scanning = false;
            self.scan_rx = None;
            if !matches!(
                self.state,
                ConnState::Connecting
                    | ConnState::WaitingChallenge
                    | ConnState::WaitingAuth
                    | ConnState::Streaming
            ) {
                if self.servers.is_empty() {
                    self.status =
                        "No consoles found. Ensure HKM DISPLAY CONSOLE is running with Sharing ON."
                            .to_string();
                } else {
                    self.status = format!("Found {} console(s).", self.servers.len());
                }
            }
        }
    }

    fn select_manual(&mut self) {
        use std::net::ToSocketAddrs;
        let text = self.manual_addr.trim().to_string();
        if text.is_empty() {
            self.state = ConnState::Failed;
            self.status =
                "Enter the Console address (for example 192.168.1.20 or 192.168.1.20:29452)."
                    .to_string();
            return;
        }
        let cleaned = text
            .trim_start_matches("http://")
            .trim_start_matches("https://")
            .split('/')
            .next()
            .unwrap_or(&text)
            .trim();

        let mut port = crate::protocol::tcp_port();
        let host_part = if let Some((h, p)) = cleaned.rsplit_once(':') {
            if let Ok(parsed_port) = p.trim().parse::<u16>() {
                if parsed_port > 0 {
                    port = parsed_port;
                    h.trim()
                } else {
                    cleaned
                }
            } else {
                cleaned
            }
        } else {
            cleaned
        };

        let ip: Option<IpAddr> = host_part.parse::<IpAddr>().ok().or_else(|| {
            (host_part, port)
                .to_socket_addrs()
                .ok()
                .and_then(|mut addrs| {
                    let mut fallback = None;
                    for a in addrs.by_ref() {
                        let ip = a.ip();
                        if let IpAddr::V4(v4) = ip {
                            if !v4.is_loopback() {
                                return Some(ip);
                            }
                        }
                        fallback.get_or_insert(ip);
                    }
                    fallback
                })
        });
        let Some(addr) = ip else {
            self.state = ConnState::Failed;
            self.status = format!(
                "Could not resolve \"{}\". Check the address shown on HKM DISPLAY CONSOLE -> Connect Viewer.",
                text
            );
            return;
        };
        let server = DiscoveredServer {
            addr,
            port,
            name: format!("HKM Console at {addr}:{port}"),
            host: text.clone(),
            version: "-".to_string(),
        };
        self.servers.retain(|s| !(s.addr == addr && s.port == port));
        self.servers.push(server.clone());
        self.selected = Some(server);
        self.state = ConnState::Idle;
        self.status = format!("Using {addr}:{port}. Click Connect to link to {text}.");
    }

    fn connect(&mut self) {
        if let Some(prev_stop) = &self.stop {
            prev_stop.store(true, Ordering::Relaxed);
        }
        let Some(server) = self.selected.clone() else {
            self.status =
                "Select a console above, or enter its address and click Use address.".to_string();
            return;
        };
        self.state = ConnState::Connecting;
        self.status = format!(
            "Connecting to {} ({}:{})...",
            server.name, server.addr, server.port
        );
        self.frames_received = 0;
        self.bytes_received = 0;
        self.latency_ms = 0.0;
        self.last_frame_at = None;
        self.texture = None;
        self.show_overlay = true;

        let password = self.password.clone();
        let initial_audio = self.audio_enabled;
        let (tx, rx) = channel::<StreamEvent>();
        let (cmd_tx, cmd_rx) = channel::<ViewerCmd>();
        self.rx = Some(rx);
        self.cmd_tx = Some(cmd_tx);
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Some(stop.clone());
        let addr = server.addr;
        let port = server.port;

        std::thread::Builder::new()
            .name("viewer-stream".into())
            .spawn(move || {
                let tx_done = tx.clone();
                match run_stream(addr, port, &password, initial_audio, tx, cmd_rx, stop) {
                    Ok(reason) => {
                        let _ = tx_done.send(StreamEvent::Finished(reason));
                    }
                    Err(e) => {
                        let _ = tx_done.send(StreamEvent::Failed(e));
                    }
                }
            })
            .ok();
    }

    fn disconnect(&mut self) {
        if let Some(stop) = &self.stop {
            stop.store(true, Ordering::Relaxed);
        }
        self.rx = None;
        self.cmd_tx = None;
        self.stop = None;
        self.texture = None;
        self.monitors.clear();
        self.active_monitor_id = None;
        self.encrypted = false;
        self.sas.clear();
        self.state = ConnState::Disconnected;
        self.status = "Disconnected.".to_string();
    }

    fn poll_stream(&mut self) {
        let mut events = Vec::new();
        if let Some(rx) = &self.rx {
            while let Ok(event) = rx.try_recv() {
                events.push(event);
            }
        }
        for event in events {
            match event {
                StreamEvent::Decoded(frame) => {
                    self.frames_received += 1;
                    self.bytes_received += frame.jpeg_len as u64;
                    if let Some(tex) = &mut self.texture {
                        tex.set(frame.image, egui::TextureOptions::LINEAR);
                    } else if let Some(ctx) = self.ctx.as_ref() {
                        let tex = ctx.load_texture(
                            "viewer-frame",
                            frame.image,
                            egui::TextureOptions::LINEAR,
                        );
                        self.texture = Some(tex);
                    }
                    self.frame_w = frame.w;
                    self.frame_h = frame.h;
                    let now = Instant::now();
                    if frame.latency_ms > 0.0 {
                        self.latency_ms = frame.latency_ms;
                    } else if let Some(prev) = self.last_frame_at {
                        self.latency_ms = now.duration_since(prev).as_secs_f32() * 1000.0;
                    }
                    self.last_frame_at = Some(now);
                    self.state = ConnState::Streaming;
                    self.status = if self.encrypted {
                        format!(
                            "Streaming · AES-256-GCM · SAS {} · up to {} fps",
                            self.sas, self.fps
                        )
                    } else {
                        format!("Streaming · up to {} fps", self.fps)
                    };
                }
                StreamEvent::Stage(stage, msg, fps) => {
                    if fps > 0 {
                        self.fps = fps;
                    }
                    if self.state != ConnState::Streaming {
                        self.state = stage;
                    }
                    self.status = msg;
                }
                StreamEvent::SessionMeta(mid, mons, audio_on, profile, encrypted, sas) => {
                    self.active_monitor_id = mid;
                    if !mons.is_empty() {
                        self.monitors = mons;
                    }
                    self.audio_active_on_host = audio_on;
                    self.latency_profile = profile;
                    self.encrypted = encrypted;
                    if !sas.is_empty() {
                        self.sas = sas;
                    }
                }
                StreamEvent::Failed(msg) => {
                    self.state = ConnState::Failed;
                    self.status = format!("Connection failed: {msg}");
                    self.rx = None;
                    self.cmd_tx = None;
                    self.stop = None;
                    self.texture = None;
                    self.monitors.clear();
                    self.active_monitor_id = None;
                }
                StreamEvent::Finished(reason) => {
                    if self.state != ConnState::Failed {
                        self.state = ConnState::Disconnected;
                        self.status = reason;
                    }
                    self.rx = None;
                    self.stop = None;
                    self.texture = None;
                }
            }
        }
    }

    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(shot) = self.shot.as_mut() else {
            return;
        };
        shot.frames += 1;
        if shot.frames >= 120 && !shot.requested {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            shot.requested = true;
        }
        let mut captured: Option<Arc<egui::ColorImage>> = None;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Screenshot { image, .. } = ev {
                    captured = Some(image.clone());
                }
            }
        });
        if let Some(img) = captured {
            if !shot.written {
                if let Some(parent) = shot.path.parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                }
                let [w, h] = img.size;
                let mut rgba = Vec::with_capacity(w * h * 4);
                for px in &img.pixels {
                    rgba.extend_from_slice(&px.to_array());
                }
                let saved = image::save_buffer(
                    &shot.path,
                    &rgba,
                    w as u32,
                    h as u32,
                    image::ColorType::Rgba8,
                );
                if let Err(e) = saved {
                    eprintln!("screenshot save failed: {e}");
                }
                shot.written = true;
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn draw(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("viewer_header")
            .exact_height(58.0)
            .frame(
                Frame::NONE
                    .fill(crate::theme::HEADER_BG)
                    .inner_margin(Margin::symmetric(16, 8))
                    .stroke(Stroke::new(1.0_f32, crate::theme::BORDER)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), Sense::hover());
                    if let Some(tex) = &self.brand_tex {
                        ui.painter().image(
                            tex.id(),
                            rect,
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }

                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("HKM Display Viewer")
                                .size(18.0)
                                .strong()
                                .color(Color32::WHITE),
                        );
                        ui.label(
                            RichText::new("HKM DISPLAY CONSOLE · Ultra-low-latency screen & audio")
                                .size(11.0)
                                .color(crate::theme::TEXT_TITLE),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let streaming = self.state == ConnState::Streaming;
                        let busy = matches!(
                            self.state,
                            ConnState::Connecting
                                | ConnState::WaitingChallenge
                                | ConnState::WaitingAuth
                        );
                        let (color, text) = if streaming {
                            (crate::theme::ACCENT_BRIGHT, "Streaming")
                        } else if busy {
                            (crate::theme::WARN, "Connecting...")
                        } else if self.state == ConnState::Failed {
                            (crate::theme::ERROR, "Connection failed")
                        } else {
                            (crate::theme::TEXT_MUTED, "Idle")
                        };
                        Frame::NONE
                            .fill(Color32::from_rgba_unmultiplied(
                                color.r(),
                                color.g(),
                                color.b(),
                                32,
                            ))
                            .stroke(Stroke::new(1.0_f32, color))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::symmetric(10, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    crate::widgets::pulse_dot(ui, color, streaming || busy);
                                    ui.label(
                                        RichText::new(text)
                                            .size(12.0)
                                            .strong()
                                            .color(Color32::WHITE),
                                    );
                                });
                            });
                    });
                });
            });

        egui::TopBottomPanel::bottom("viewer_footer")
            .exact_height(42.0)
            .frame(
                Frame::NONE
                    .fill(crate::theme::BG_SIDEBAR)
                    .inner_margin(Margin::symmetric(14, 7))
                    .stroke(Stroke::new(1.0_f32, crate::theme::BORDER_SOFT)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("HKM v{}", backend::APP_VERSION))
                            .size(10.5)
                            .strong()
                            .color(crate::theme::TEXT_TITLE),
                    );
                    ui.label(RichText::new("·").color(crate::theme::TEXT_MUTED));
                    ui.label(
                        RichText::new(&self.status)
                            .size(11.0)
                            .color(crate::theme::TEXT_SECONDARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.update_downloading {
                            ui.add(
                                egui::ProgressBar::new(self.update_progress)
                                    .desired_width(96.0)
                                    .fill(crate::theme::ACCENT),
                            );
                            ui.label(
                                RichText::new(&self.update_label)
                                    .size(10.5)
                                    .color(crate::theme::ACCENT_BRIGHT),
                            );
                        } else if let Some(info) = self.update_available.clone() {
                            if crate::widgets::accent_button(
                                ui,
                                &format!("Install v{}", info.version),
                            )
                            .on_hover_text("Auto-downloads and installs the latest HKM Display Viewer, then restarts")
                            .clicked()
                            {
                                self.start_update_install();
                            }
                            if self.update_error.is_some()
                                && crate::widgets::action_button(ui, "Release").clicked()
                            {
                                let url = info.release_url;
                                std::thread::spawn(move || {
                                    let _ = webbrowser::open(&url);
                                });
                            }
                        } else if self.update_checking {
                            ui.label(
                                RichText::new("Checking updates...")
                                    .size(10.5)
                                    .color(crate::theme::ACCENT_BRIGHT),
                            );
                        } else if crate::widgets::action_button(ui, "Check updates").clicked() {
                            self.start_update_check();
                        }
                        ui.label(
                            RichText::new(format!(
                                "{} frames · {:.1} MB · {:.0} ms",
                                self.frames_received,
                                self.bytes_received as f64 / 1_048_576.0,
                                self.latency_ms
                            ))
                            .size(11.0)
                            .monospace()
                            .color(crate::theme::TEXT_MUTED),
                        );
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(crate::theme::BG_MAIN)
                    .inner_margin(Margin::symmetric(16, 12)),
            )
            .show(ctx, |ui| {
                if let Some(tex) = &self.texture {
                    let avail = ui.available_size();
                    let aspect = self.frame_w as f32 / self.frame_h.max(1) as f32;
                    let mut w = avail.x;
                    let mut h = w / aspect;
                    if h > avail.y {
                        h = avail.y;
                        w = h * aspect;
                    }
                    let resp = ui.centered_and_justified(|ui| {
                        ui.add(
                            egui::Image::from_texture(egui::load::SizedTexture::new(
                                tex.id(),
                                egui::vec2(w, h),
                            ))
                            .corner_radius(8)
                            .sense(Sense::click()),
                        )
                    });
                    if resp.inner.clicked() {
                        self.show_overlay = !self.show_overlay;
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        self.disconnect();
                    }
                    if self.show_overlay {
                        let mut disconnect_now = false;
                        let mut select_mon: Option<u32> = None;
                        let mut toggle_audio: Option<bool> = None;
                        let mut pick_profile: Option<LatencyProfile> = None;
                        egui::Area::new(Id::new("stream_overlay"))
                            .order(egui::Order::Foreground)
                            .anchor(Align2::CENTER_BOTTOM, [0.0, -40.0])
                            .show(ctx, |ui| {
                                Frame::NONE
                                    .fill(Color32::from_rgba_unmultiplied(7, 13, 24, 228))
                                    .stroke(Stroke::new(1.0_f32, crate::theme::BORDER))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(14, 8))
                                    .show(ui, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            crate::widgets::signal_bars(
                                                ui,
                                                true,
                                                crate::theme::ACCENT_BRIGHT,
                                            );
                                            ui.label(
                                                RichText::new(if self.encrypted {
                                                    format!(
                                                        "{}x{} · {} fps · {:.0} ms · E2EE {}",
                                                        self.frame_w,
                                                        self.frame_h,
                                                        self.fps,
                                                        self.latency_ms,
                                                        self.sas
                                                    )
                                                } else {
                                                    format!(
                                                        "{}x{} · {} fps · {:.0} ms",
                                                        self.frame_w,
                                                        self.frame_h,
                                                        self.fps,
                                                        self.latency_ms
                                                    )
                                                })
                                                .size(11.5)
                                                .color(crate::theme::TEXT_PRIMARY),
                                            );
                                            if self.monitors.len() > 1 {
                                                ui.add_space(4.0);
                                                for (idx, m) in self.monitors.iter().enumerate() {
                                                    let sel = self.active_monitor_id == Some(m.id);
                                                    let tag = if m.is_primary { "P" } else { "E" };
                                                    let btn = format!("S{}{}", idx + 1, tag);
                                                    if crate::widgets::tab_button(ui, &btn, sel)
                                                        .on_hover_text(format!(
                                                            "{} ({}x{})",
                                                            m.name, m.width, m.height
                                                        ))
                                                        .clicked()
                                                    {
                                                        select_mon = Some(m.id);
                                                    }
                                                }
                                            }
                                            ui.add_space(4.0);
                                            let next_prof = match self.latency_profile {
                                                LatencyProfile::UltraLow => {
                                                    LatencyProfile::Balanced
                                                }
                                                LatencyProfile::Balanced => LatencyProfile::Sharp,
                                                LatencyProfile::Sharp => LatencyProfile::UltraLow,
                                            };
                                            if crate::widgets::tab_button(
                                                ui,
                                                self.latency_profile.short_label(),
                                                self.latency_profile == LatencyProfile::UltraLow,
                                            )
                                            .on_hover_text("Click to cycle video latency profile")
                                            .clicked()
                                            {
                                                pick_profile = Some(next_prof);
                                            }
                                            let audio_lbl = if self.audio_enabled {
                                                if self.audio_active_on_host {
                                                    "Audio: ON"
                                                } else {
                                                    "Audio: Wait"
                                                }
                                            } else {
                                                "Audio: Muted"
                                            };
                                            if crate::widgets::tab_button(
                                                ui,
                                                audio_lbl,
                                                self.audio_enabled,
                                            )
                                            .clicked()
                                            {
                                                toggle_audio = Some(!self.audio_enabled);
                                            }
                                            ui.add_space(4.0);
                                            if crate::widgets::danger_button(ui, "Disconnect")
                                                .clicked()
                                            {
                                                disconnect_now = true;
                                            }
                                        });
                                    });
                            });
                        if let Some(mid) = select_mon {
                            if let Some(cmd_tx) = &self.cmd_tx {
                                let _ = cmd_tx.send(ViewerCmd::SelectMonitor(mid));
                                self.active_monitor_id = Some(mid);
                            }
                        }
                        if let Some(on) = toggle_audio {
                            self.audio_enabled = on;
                            if let Some(cmd_tx) = &self.cmd_tx {
                                let _ = cmd_tx.send(ViewerCmd::SetAudio(on));
                            }
                        }
                        if let Some(p) = pick_profile {
                            self.latency_profile = p;
                            if let Some(cmd_tx) = &self.cmd_tx {
                                let _ = cmd_tx.send(ViewerCmd::SetLatencyProfile(p));
                            }
                        }
                        if disconnect_now {
                            self.disconnect();
                        }
                    }
                } else {
                    self.draw_connect_panel(ui);
                }
            });
    }

    fn draw_connect_panel(&mut self, ui: &mut egui::Ui) {
        let mut action: Option<&'static str> = None;
        let status_text = self.status.clone();
        let state_now = self.state;
        let (bcolor, bfill, btext) = match state_now {
            ConnState::Failed => (
                crate::theme::ERROR,
                Color32::from_rgb(48, 20, 24),
                crate::theme::ERROR,
            ),
            ConnState::Connecting | ConnState::WaitingChallenge | ConnState::WaitingAuth => (
                crate::theme::WARN,
                Color32::from_rgb(42, 34, 16),
                crate::theme::TEXT_PRIMARY,
            ),
            ConnState::Streaming => (
                crate::theme::ACCENT_BRIGHT,
                crate::theme::BG_CARD_SOFT,
                crate::theme::TEXT_PRIMARY,
            ),
            _ => (
                crate::theme::BORDER_SOFT,
                crate::theme::BG_CARD_SOFT,
                crate::theme::TEXT_SECONDARY,
            ),
        };
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Frame::NONE
                    .fill(bfill)
                    .stroke(Stroke::new(1.0_f32, bcolor))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_min_width((ui.available_width() - 1.0).max(0.0));
                        ui.horizontal(|ui| {
                            if matches!(
                                state_now,
                                ConnState::Connecting
                                    | ConnState::WaitingChallenge
                                    | ConnState::WaitingAuth
                            ) {
                                ui.spinner();
                            }
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&status_text).size(12.5).color(btext),
                                )
                                .wrap(),
                            );
                        });
                    });
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if crate::widgets::action_button(ui, "Scan for consoles").clicked() {
                        action = Some("scan");
                    }
                    if self.scanning {
                        ui.spinner();
                        ui.label(
                            RichText::new("Scanning LAN...")
                                .size(12.0)
                                .color(crate::theme::ACCENT_BRIGHT),
                        );
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Console address:")
                            .size(12.0)
                            .color(crate::theme::TEXT_SECONDARY),
                    );
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.manual_addr)
                            .desired_width(180.0)
                            .hint_text("192.168.1.20 or 192.168.1.20:29452"),
                    );
                    if crate::widgets::action_button(ui, "Use address").clicked()
                        || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        action = Some("manual");
                    }
                });
                ui.label(
                    RichText::new(
                        "Enter the IPv4 address (with optional :port) shown on HKM DISPLAY CONSOLE -> Connect Viewer.",
                    )
                    .size(10.5)
                    .color(crate::theme::TEXT_MUTED),
                );
                ui.add_space(10.0);

                if !self.servers.is_empty() {
                    crate::widgets::section_header(ui, "CONSOLES FOUND");
                    for s in self.servers.clone() {
                        let is_sel = self
                            .selected
                            .as_ref()
                            .map(|sel| sel.addr == s.addr && sel.port == s.port)
                            .unwrap_or(false);
                        crate::widgets::soft_card(ui, |ui| {
                            ui.horizontal(|ui| {
                                crate::widgets::pulse_dot(
                                    ui,
                                    if is_sel {
                                        crate::theme::ACCENT_BRIGHT
                                    } else {
                                        crate::theme::TEXT_MUTED
                                    },
                                    is_sel,
                                );
                                ui.label(
                                    RichText::new(format!("{}  (v{})", s.name, s.version))
                                        .size(14.0)
                                        .strong()
                                        .color(crate::theme::TEXT_TITLE),
                                );
                                ui.label(
                                    RichText::new(format!("{} · {}:{}", s.host, s.addr, s.port))
                                        .size(11.5)
                                        .color(crate::theme::TEXT_SECONDARY),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if crate::widgets::action_button(ui, "Select").clicked() {
                                            self.selected = Some(s.clone());
                                        }
                                    },
                                );
                            });
                        });
                        ui.add_space(6.0);
                    }
                } else if !self.scanning {
                    ui.label(
                        RichText::new("No consoles found yet. Click Scan for consoles.")
                            .size(12.5)
                            .color(crate::theme::TEXT_MUTED),
                    );
                }

                ui.add_space(12.0);
                crate::widgets::section_header(ui, "CONNECT");
                crate::widgets::card(ui, |ui| {
                    if let Some(sel) = &self.selected {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Target:")
                                    .size(12.5)
                                    .color(crate::theme::TEXT_SECONDARY),
                            );
                            ui.label(
                                RichText::new(format!("{} ({}:{})", sel.name, sel.addr, sel.port))
                                    .size(13.0)
                                    .color(crate::theme::TEXT_PRIMARY),
                            );
                        });
                        ui.add_space(4.0);
                    } else {
                        ui.label(
                            RichText::new("Select a console from the list above to connect.")
                                .size(12.0)
                                .color(crate::theme::TEXT_MUTED),
                        );
                        ui.add_space(4.0);
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Access code (blank if OFF):")
                                .size(12.5)
                                .color(crate::theme::TEXT_SECONDARY),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.password)
                                .desired_width(120.0)
                                .font(egui::TextStyle::Monospace)
                                .char_limit(16),
                        );
                        ui.label(
                            RichText::new("16 hex characters from HKM DISPLAY CONSOLE")
                                .size(10.5)
                                .color(crate::theme::TEXT_MUTED),
                        );
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if crate::widgets::accent_button(ui, "Connect").clicked() {
                            action = Some("connect");
                        }
                        if crate::widgets::action_button(ui, "Disconnect").clicked() {
                            action = Some("disconnect");
                        }
                    });
                });
            });

        match action {
            Some("scan") => self.start_scan(),
            Some("manual") => self.select_manual(),
            Some("connect") => self.connect(),
            Some("disconnect") => self.disconnect(),
            _ => {}
        }
    }
}

impl eframe::App for ViewerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_scan();
        self.poll_updates();
        if self.update_should_close {
            self.update_should_close = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if !self.scanning
            && self.servers.is_empty()
            && self.last_scan.elapsed() > Duration::from_secs(6)
        {
            self.start_scan();
        }
        self.poll_stream();
        self.handle_screenshot(ctx);
        self.draw(ctx);

        if self.shot.is_some() {
            ctx.request_repaint();
        } else if matches!(self.state, ConnState::Streaming)
            || self.scanning
            || self.update_downloading
        {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(stop) = &self.stop {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

// ---------------------------------------------------------------------------
// Async discovery + off-thread decode streaming client
// ---------------------------------------------------------------------------

fn discover() -> Vec<DiscoveredServer> {
    let mut out: Vec<DiscoveredServer> = Vec::new();
    if let Ok(sock) = UdpSocket::bind(SocketAddr::new(
        IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        crate::protocol::DISCOVERY_PORT,
    )) {
        sock.set_read_timeout(Some(Duration::from_millis(450))).ok();
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(900) {
            let mut buf = [0u8; 512];
            match sock.recv_from(&mut buf) {
                Ok((n, _)) => {
                    let text = String::from_utf8_lossy(&buf[..n]);
                    if text.starts_with("DISPLAY-CONSOLE") {
                        if let Some(s) = parse_announcement(&text) {
                            if !out.iter().any(|o| o.addr == s.addr && o.port == s.port) {
                                out.push(s);
                            }
                        }
                    }
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(_) => break,
            }
        }
    }
    let port = crate::protocol::tcp_port();
    if TcpStream::connect_timeout(
        &SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port),
        Duration::from_millis(200),
    )
    .is_ok()
    {
        let s = DiscoveredServer {
            addr: IpAddr::V4(Ipv4Addr::LOCALHOST),
            port,
            name: "This PC (HKM DISPLAY CONSOLE)".to_string(),
            host: backend::hostname(),
            version: backend::APP_VERSION.to_string(),
        };
        if !out.iter().any(|o| o.addr == s.addr && o.port == s.port) {
            out.push(s);
        }
    }
    out
}

fn parse_announcement(text: &str) -> Option<DiscoveredServer> {
    let mut name = String::new();
    let mut host = String::new();
    let mut version = String::new();
    let mut addr: Option<IpAddr> = None;
    let mut port = crate::protocol::tcp_port();
    for part in text.split_whitespace() {
        if let Some(v) = part.strip_prefix('v') {
            if !part.contains('=') {
                version = v.to_string();
            }
        }
        if let Some(h) = part.strip_prefix("host=") {
            host = h.to_string();
        }
        if let Some(ip) = part.strip_prefix("ip=") {
            addr = ip.parse().ok();
        }
        if let Some(p) = part.strip_prefix("port=") {
            if let Ok(parsed) = p.parse::<u16>() {
                if parsed > 0 {
                    port = parsed;
                }
            }
        }
        if let Some(n) = part.strip_prefix("name=") {
            name = n.to_string();
        }
    }
    let addr = addr?;
    if name.is_empty() {
        name = format!("HKM Console @ {addr}");
    }
    Some(DiscoveredServer {
        addr,
        port,
        name,
        host,
        version,
    })
}

fn run_stream(
    addr: IpAddr,
    port: u16,
    password: &str,
    initial_audio: bool,
    tx: std::sync::mpsc::Sender<StreamEvent>,
    cmd_rx: Receiver<ViewerCmd>,
    stop: Arc<AtomicBool>,
) -> Result<String, String> {
    let mut audio_rx = UdpAudioReceiver::start(!initial_audio).ok();
    let audio_port = audio_rx.as_ref().map(|a| a.local_port()).unwrap_or(0);

    let sock_addr = SocketAddr::new(addr, port);
    let mut stream = TcpStream::connect_timeout(&sock_addr, Duration::from_secs(5)).map_err(|e| {
        format!(
            "Could not reach {addr}:{port} ({e}). Ensure HKM DISPLAY CONSOLE is open with Sharing ON."
        )
    })?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    stream.set_nodelay(true).ok();

    let _ = tx.send(StreamEvent::Stage(
        ConnState::WaitingChallenge,
        format!("Reached {addr}:{port}. Waiting for HKM DISPLAY CONSOLE..."),
        60,
    ));

    let mut reader =
        BufReader::with_capacity(65536, stream.try_clone().map_err(|e| e.to_string())?);
    let client_id = uuid::Uuid::new_v4().simple().to_string();
    let description = backend::hostname();
    let kp = crate::crypto::EphemeralKeyPair::generate()?;
    let client_pub_b64 = kp.public_b64.clone();
    let client_nonce = crate::crypto::random_nonce_hex()?;

    let hello = Message::Hello {
        protocol: crate::protocol::PROTOCOL.to_string(),
        client_id: client_id.clone(),
        description,
        os: std::env::consts::OS.to_string(),
        version: backend::APP_VERSION.to_string(),
        monitor_id: None,
        binary_frames: true,
        audio_port,
        e2ee: true,
        client_pub: Some(client_pub_b64.clone()),
        client_nonce: Some(client_nonce.clone()),
    };
    stream
        .write_all(&crate::protocol::encode(&hello))
        .map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;

    let mut line = String::new();
    reader
        .read_line(&mut line)
        .map_err(|e| format!("challenge: {e}"))?;
    let challenge =
        crate::protocol::decode(line.trim()).ok_or_else(|| "bad challenge".to_string())?;
    let (salt, server_name, server_version, ch_e2ee, server_pub_opt) = match challenge {
        Message::Challenge {
            salt,
            server_name,
            server_version,
            e2ee,
            server_pub,
            ..
        } => (salt, server_name, server_version, e2ee, server_pub),
        Message::Error { message } => return Err(message),
        _ => return Err("expected challenge".to_string()),
    };
    if !ch_e2ee {
        return Err("Console does not support ECDH P-256 + AES-256-GCM encryption; update HKM DISPLAY CONSOLE.".to_string());
    }
    let server_pub_b64 = server_pub_opt.ok_or_else(|| "console missing server_pub".to_string())?;
    let mut crypto = kp.derive_session(
        false,
        &salt,
        &client_nonce,
        &client_pub_b64,
        &server_pub_b64,
    )?;
    if let Some(a) = audio_rx.as_ref() {
        a.set_cipher(Arc::new(crypto.audio));
    }
    let sas = crypto.sas.clone();
    let _ = tx.send(StreamEvent::Stage(
        ConnState::WaitingAuth,
        format!("Encrypted link established (SAS {sas}). Signing into {server_name} (v{server_version})..."),
        60,
    ));

    let proof =
        crate::crypto::channel_bound_proof(&salt, password, &server_pub_b64, &client_pub_b64);
    let auth_bytes = serde_json::to_vec(&Message::Auth { proof }).map_err(|e| e.to_string())?;
    crypto
        .tx
        .write_record(&mut stream, crate::protocol::FRAME_TAG_JSON, &auth_bytes)
        .map_err(|e| e.to_string())?;

    let (auth_tag, auth_payload) = crypto
        .rx
        .read_record(&mut reader, crate::protocol::MAX_HANDSHAKE_LINE_BYTES + 64)
        .map_err(|e| format!("auth: {e}"))?
        .ok_or_else(|| "console closed during auth".to_string())?;
    if auth_tag != crate::protocol::FRAME_TAG_JSON {
        return Err("expected json auth_result".to_string());
    }
    let auth_text = std::str::from_utf8(&auth_payload).map_err(|e| e.to_string())?;
    let auth = crate::protocol::decode(auth_text.trim()).ok_or_else(|| "bad auth".to_string())?;
    match auth {
        Message::AuthResult { ok: true, .. } => {}
        Message::AuthResult {
            ok: false, message, ..
        } => return Err(format!("Authentication failed: {message}")),
        _ => return Err("expected auth result".to_string()),
    }
    let (sess_tag, sess_payload) = crypto
        .rx
        .read_record(&mut reader, crate::protocol::MAX_HANDSHAKE_LINE_BYTES + 64)
        .map_err(|e| format!("session: {e}"))?
        .ok_or_else(|| "console closed before session".to_string())?;
    if sess_tag != crate::protocol::FRAME_TAG_JSON {
        return Err("expected json session".to_string());
    }
    let sess_text = std::str::from_utf8(&sess_payload).map_err(|e| e.to_string())?;
    let session =
        crate::protocol::decode(sess_text.trim()).ok_or_else(|| "bad session".to_string())?;
    let (fps, _binary_mode) = match session {
        Message::Session {
            fps,
            monitor_id,
            monitors,
            binary_frames,
            audio_enabled,
            latency_profile,
            encrypted,
            sas: sess_sas,
            ..
        } => {
            let prof = LatencyProfile::from_code(&latency_profile);
            let _ = tx.send(StreamEvent::SessionMeta(
                monitor_id,
                monitors,
                audio_enabled,
                prof,
                encrypted,
                sess_sas.unwrap_or_else(|| sas.clone()),
            ));
            (fps.max(1), binary_frames)
        }
        _ => (30, false),
    };
    let _ = tx.send(StreamEvent::Stage(
        ConnState::Connecting,
        format!("Encrypted session ready (SAS {sas}) with {server_name} (v{server_version}) at up to {fps} fps."),
        fps,
    ));

    // Off-thread JPEG decoder (latest-frame-wins, drops intermediate frames when busy).
    let slot: Arc<(Mutex<Option<StreamFrame>>, Condvar)> =
        Arc::new((Mutex::new(None), Condvar::new()));
    let slot_dec = slot.clone();
    let stop_dec = stop.clone();
    let tx_dec = tx.clone();
    let decode_handle = std::thread::Builder::new()
        .name("viewer-decode".into())
        .spawn(move || loop {
            let frame = {
                let (lock, cv) = &*slot_dec;
                let mut guard = lock.lock().unwrap();
                while guard.is_none() && !stop_dec.load(Ordering::Relaxed) {
                    let (g, _) = cv.wait_timeout(guard, Duration::from_millis(200)).unwrap();
                    guard = g;
                }
                if stop_dec.load(Ordering::Relaxed) {
                    break;
                }
                guard.take()
            };
            let Some(frame) = frame else {
                continue;
            };
            if let Ok(img) = image::load_from_memory(&frame.jpeg) {
                let (w, h) = (img.width(), img.height());
                let rgba = img.to_rgba8();
                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                    [w as usize, h as usize],
                    rgba.as_raw(),
                );
                let _ = tx_dec.send(StreamEvent::Decoded(DecodedFrame {
                    image: color_image,
                    w,
                    h,
                    jpeg_len: frame.jpeg.len(),
                    latency_ms: if frame.rtt_ms > 0.0 {
                        frame.rtt_ms
                    } else {
                        frame.arrived_at.elapsed().as_secs_f32() * 1000.0
                    },
                }));
            }
        })
        .ok();

    let mut tx_cipher = crypto.tx;
    let mut rx_cipher = crypto.rx;
    let send_ctrl = |tx_c: &mut crate::crypto::StreamCipher, s: &mut TcpStream, msg: &Message| {
        if let Ok(json) = serde_json::to_vec(msg) {
            let _ = tx_c.write_record(s, crate::protocol::FRAME_TAG_JSON, &json);
        }
    };

    let mut seq_expected: Option<u64> = None;
    let mut frames_received = 0u64;
    let mut bytes_received = 0u64;
    let mut close_reason = "Disconnected by HKM DISPLAY CONSOLE.".to_string();

    loop {
        if stop.load(Ordering::Relaxed) {
            send_ctrl(
                &mut tx_cipher,
                &mut stream,
                &Message::Bye {
                    reason: "viewer closed".to_string(),
                },
            );
            close_reason = "Disconnected.".to_string();
            break;
        }
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                ViewerCmd::SelectMonitor(mid) => {
                    send_ctrl(
                        &mut tx_cipher,
                        &mut stream,
                        &Message::SelectMonitor { monitor_id: mid },
                    );
                    seq_expected = None;
                }
                ViewerCmd::SetAudio(on) => {
                    if let Some(a) = audio_rx.as_ref() {
                        a.set_muted(!on);
                    }
                    send_ctrl(
                        &mut tx_cipher,
                        &mut stream,
                        &Message::SetAudio { enabled: on },
                    );
                }
                ViewerCmd::SetLatencyProfile(prof) => {
                    send_ctrl(
                        &mut tx_cipher,
                        &mut stream,
                        &Message::SetLatencyProfile {
                            profile: prof.code().to_string(),
                        },
                    );
                }
            }
        }

        let evt = match rx_cipher.read_record(&mut reader, 32 * 1024 * 1024 + 64) {
            Ok(None) => break,
            Ok(Some((crate::protocol::FRAME_TAG_VIDEO, payload))) => {
                if payload.len() < 12 {
                    continue;
                }
                let seq = u64::from_be_bytes(payload[0..8].try_into().unwrap());
                let rtt_x100 = u32::from_be_bytes(payload[8..12].try_into().unwrap());
                let jpeg = payload[12..].to_vec();
                Some((Some((seq, rtt_x100 as f32 / 100.0, jpeg)), None))
            }
            Ok(Some((crate::protocol::FRAME_TAG_JSON, payload))) => {
                match std::str::from_utf8(&payload)
                    .ok()
                    .and_then(|t| crate::protocol::decode(t.trim()))
                {
                    Some(msg) => Some((None, Some(msg))),
                    None => continue,
                }
            }
            Ok(Some(_)) => continue,
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(_) => break,
        };

        let Some((video, json_msg)) = evt else {
            continue;
        };

        if let Some((seq, rtt_ms, jpeg)) = video {
            if let Some(expected) = seq_expected {
                if seq < expected {
                    continue;
                }
            }
            seq_expected = Some(seq);
            let jpeg_len = jpeg.len() as u64;
            frames_received += 1;
            bytes_received += jpeg_len;
            {
                let (lock, cv) = &*slot;
                let mut guard = lock.lock().unwrap();
                *guard = Some(StreamFrame {
                    jpeg,
                    rtt_ms,
                    arrived_at: Instant::now(),
                });
                cv.notify_one();
            }
            send_ctrl(
                &mut tx_cipher,
                &mut stream,
                &Message::Stats {
                    client_id: client_id.clone(),
                    frames_received,
                    bytes_received,
                    latency_ms: rtt_ms,
                    ack_seq: seq,
                },
            );
            continue;
        }

        if let Some(msg) = json_msg {
            match msg {
                Message::Session {
                    fps,
                    monitor_id,
                    monitors,
                    audio_enabled,
                    latency_profile,
                    encrypted,
                    sas: sess_sas,
                    ..
                } => {
                    seq_expected = None;
                    let prof = LatencyProfile::from_code(&latency_profile);
                    let _ = tx.send(StreamEvent::SessionMeta(
                        monitor_id,
                        monitors,
                        audio_enabled,
                        prof,
                        encrypted,
                        sess_sas.unwrap_or_else(|| sas.clone()),
                    ));
                    let _ = tx.send(StreamEvent::Stage(
                        ConnState::Streaming,
                        format!("Switched screen · up to {} fps", fps.max(1)),
                        fps.max(1),
                    ));
                }
                Message::Frame {
                    seq,
                    jpeg_b64,
                    rtt_ms,
                } => {
                    if let Some(expected) = seq_expected {
                        if seq < expected {
                            continue;
                        }
                    }
                    seq_expected = Some(seq);
                    let jpeg = backend::base64_decode(&jpeg_b64);
                    let jpeg_len = jpeg.len() as u64;
                    frames_received += 1;
                    bytes_received += jpeg_len;
                    {
                        let (lock, cv) = &*slot;
                        let mut guard = lock.lock().unwrap();
                        *guard = Some(StreamFrame {
                            jpeg,
                            rtt_ms,
                            arrived_at: Instant::now(),
                        });
                        cv.notify_one();
                    }
                    send_ctrl(
                        &mut tx_cipher,
                        &mut stream,
                        &Message::Stats {
                            client_id: client_id.clone(),
                            frames_received,
                            bytes_received,
                            latency_ms: rtt_ms,
                            ack_seq: seq,
                        },
                    );
                }
                Message::Bye { reason } => {
                    if !reason.is_empty() {
                        close_reason = reason;
                    }
                    break;
                }
                Message::Error { message } => {
                    stop.store(true, Ordering::Relaxed);
                    slot.1.notify_all();
                    if let Some(dh) = decode_handle {
                        let _ = dh.join();
                    }
                    if let Some(mut a) = audio_rx.take() {
                        a.stop();
                    }
                    return Err(message);
                }
                _ => {}
            }
        }
    }

    stop.store(true, Ordering::Relaxed);
    slot.1.notify_all();
    if let Some(dh) = decode_handle {
        let _ = dh.join();
    }
    if let Some(mut a) = audio_rx.take() {
        a.stop();
    }
    Ok(close_reason)
}
