//! The Viewer app: discovery, connection, stream rendering and screenshot mode.

use crate::backend;
use crate::protocol::Message;
use eframe::egui;
use egui::{Align2, Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke};
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
struct DiscoveredServer {
    addr: IpAddr,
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

pub struct ViewerApp {
    ctx: Option<egui::Context>,
    shot: Option<ShotState>,
    // discovery
    servers: Vec<DiscoveredServer>,
    scanning: bool,
    last_scan: Instant,
    // connection
    selected: Option<DiscoveredServer>,
    manual_addr: String,
    password: String,
    state: ConnState,
    status: String,
    // stream
    rx: Option<Receiver<StreamEvent>>,
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    texture: Option<egui::TextureHandle>,
    frame_w: u32,
    frame_h: u32,
    fps: u32,
    frames_received: u64,
    bytes_received: u64,
    connected_since: Option<Instant>,
    last_frame_at: Option<Instant>,
    latency_ms: f32,
    server_name: String,
    server_version: String,
}

struct ShotState {
    path: PathBuf,
    frames: u32,
    requested: bool,
    written: bool,
}

struct StreamFrame {
    seq: u64,
    jpeg: Vec<u8>,
    at: Instant,
}

/// Messages from the background connection thread back to the viewer UI.
enum StreamEvent {
    Frame(StreamFrame),
    Stage(ConnState, String),
    Failed(String),
    Finished,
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
            servers: Vec::new(),
            scanning: false,
            last_scan: Instant::now() - Duration::from_secs(30),
            selected: None,
            manual_addr: "127.0.0.1".to_string(),
            password: String::new(),
            state: ConnState::Idle,
            status: "Ready. Scan for consoles to find your PC.".to_string(),
            rx: None,
            stop: None,
            texture: None,
            frame_w: 0,
            frame_h: 0,
            fps: 30,
            frames_received: 0,
            bytes_received: 0,
            connected_since: None,
            last_frame_at: None,
            latency_ms: 0.0,
            server_name: String::new(),
            server_version: String::new(),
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
        app
    }

    fn start_scan(&mut self) {
        self.servers.clear();
        self.scanning = true;
        self.last_scan = Instant::now();
        self.status = "Scanning the local network for Display Consoles...".to_string();
    }

    fn scan_now(&mut self) {
        let servers = discover();
        self.servers = servers;
        self.scanning = false;
        if self.servers.is_empty() {
            self.status = "No consoles found. Make sure the Console is running with the server ON.".to_string();
        } else {
            self.status = format!("Found {} console(s).", self.servers.len());
        }
    }

    fn select_manual(&mut self) {
        use std::net::ToSocketAddrs;
        let text = self.manual_addr.trim().to_string();
        if text.is_empty() {
            self.state = ConnState::Failed;
            self.status = "Type the Console's address (for example 192.168.1.20 or its PC name) first.".to_string();
            return;
        }
        let cleaned = text
            .trim_start_matches("http://")
            .trim_start_matches("https://");
        let host_part = cleaned
            .split('/')
            .next()
            .unwrap_or(cleaned)
            .split(':')
            .next()
            .unwrap_or(cleaned)
            .trim();
        let port = crate::protocol::tcp_port();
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
                "Could not find \"{}\". Check the address shown on the Console's Connect a Viewer page.",
                text
            );
            return;
        };
        let server = DiscoveredServer {
            addr,
            name: format!("Console at {addr}"),
            host: text.clone(),
            version: "-".to_string(),
        };
        self.servers.retain(|s| s.addr != addr);
        self.servers.push(server.clone());
        self.selected = Some(server);
        self.state = ConnState::Idle;
        self.status = format!(
            "Using {addr}:{port}. Click Connect to link to {text}."
        );
    }

    fn connect(&mut self) {
        let Some(server) = self.selected.clone() else {
            self.status = "Select a console first, or type its address in Console address and click Use address.".to_string();
            return;
        };
        self.state = ConnState::Connecting;
        self.status = format!("Connecting to {} ({})...", server.name, server.addr);
        self.frames_received = 0;
        self.bytes_received = 0;
        self.latency_ms = 0.0;
        self.connected_since = Some(Instant::now());
        self.texture = None;
        let password = self.password.clone();
        let (tx, rx) = channel::<StreamEvent>();
        self.rx = Some(rx);
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.stop = Some(stop.clone());
        let addr = server.addr;
        std::thread::Builder::new()
            .name("viewer-stream".into())
            .spawn(move || {
                let tx_done = tx.clone();
                match run_stream(addr, &password, tx, stop) {
                    Ok(()) => {
                        let _ = tx_done.send(StreamEvent::Finished);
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
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.rx = None;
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
                StreamEvent::Frame(frame) => {
                    self.frames_received += 1;
                    self.bytes_received += frame.jpeg.len() as u64;
                    if let Ok(img) = image::load_from_memory(&frame.jpeg) {
                        let (w, h) = (img.width(), img.height());
                        let rgba = img.to_rgba8();
                        let pixel_data: Vec<u8> = rgba
                            .pixels()
                            .flat_map(|p| [p[0], p[1], p[2], p[3]])
                            .collect();
                        let color_image = egui::ColorImage::from_rgba_unmultiplied(
                            [w as usize, h as usize],
                            &pixel_data,
                        );
                        if let Some(tex) = &mut self.texture {
                            tex.set(color_image, egui::TextureOptions::LINEAR);
                        } else if let Some(ctx) = self.ctx.as_ref() {
                            let tex = ctx.load_texture(
                                "viewer-frame",
                                color_image,
                                egui::TextureOptions::LINEAR,
                            );
                            self.texture = Some(tex);
                        }
                        self.frame_w = w;
                        self.frame_h = h;
                    }
                    self.last_frame_at = Some(Instant::now());
                    if let Some(start) = self.connected_since {
                        self.latency_ms = frame.at.duration_since(start).as_millis() as f32;
                    }
                    self.state = ConnState::Streaming;
                    self.status = format!("Connected · receiving frames at {} fps", self.fps);
                }
                StreamEvent::Stage(stage, msg) => {
                    if self.state != ConnState::Streaming {
                        self.state = stage;
                    }
                    self.status = msg;
                }
                StreamEvent::Failed(msg) => {
                    self.state = ConnState::Failed;
                    self.status = format!("Connection failed: {msg}");
                    self.rx = None;
                    self.stop = None;
                }
                StreamEvent::Finished => {
                    if self.state != ConnState::Failed {
                        self.state = ConnState::Disconnected;
                        self.status = "Disconnected by the console.".to_string();
                    }
                    self.rx = None;
                    self.stop = None;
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
        let mut captured: Option<std::sync::Arc<egui::ColorImage>> = None;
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
            .exact_height(54.0)
            .frame(
                Frame::none()
                    .fill(crate::theme::HEADER_BG)
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(rect, CornerRadius::same(7), Color32::from_rgb(1, 82, 28));
                    p.rect_stroke(
                        rect,
                        CornerRadius::same(7),
                        Stroke::new(1.0, crate::theme::ACCENT_BRIGHT),
                        egui::StrokeKind::Inside,
                    );
                    // eye / screen glyph
                    let c = rect.center();
                    p.circle_stroke(c, 7.0, Stroke::new(1.6, Color32::WHITE));
                    p.circle_filled(c, 2.0, Color32::WHITE);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Display Viewer")
                                .size(18.0)
                                .strong()
                                .color(crate::theme::TEXT_TITLE),
                        );
                        ui.label(
                            RichText::new("Connects to a Display Console on your network")
                                .size(11.0)
                                .color(Color32::from_rgb(196, 230, 204)),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (color, text) = match self.state {
                            ConnState::Streaming => (crate::theme::ACCENT_BRIGHT, "Streaming".to_string()),
                            ConnState::Connecting | ConnState::WaitingChallenge | ConnState::WaitingAuth => {
                                (crate::theme::WARN, "Connecting...".to_string())
                            }
                            ConnState::Failed => (crate::theme::ERROR, "Connection failed".to_string()),
                            _ => (crate::theme::TEXT_MUTED, "Idle".to_string()),
                        };
                        Frame::none()
                            .fill(Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 36))
                            .stroke(Stroke::new(1.0, color))
                            .corner_radius(CornerRadius::same(11))
                            .inner_margin(Margin::symmetric(10, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(egui::vec2(9.0, 9.0), Sense::hover());
                                    ui.painter().circle_filled(r.center(), 3.5, color);
                                    ui.label(RichText::new(text).size(12.0).strong().color(Color32::WHITE));
                                });
                            });
                    });
                });
            });

        egui::TopBottomPanel::bottom("viewer_footer")
            .exact_height(28.0)
            .frame(
                Frame::none()
                    .fill(crate::theme::BG_CARD_SOFT)
                    .inner_margin(Margin::symmetric(12, 5))
                    .stroke(Stroke::new(1.0, crate::theme::BORDER_SOFT)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&self.status)
                            .size(11.5)
                            .color(crate::theme::TEXT_SECONDARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} frames · {} MB · {} ms",
                                self.frames_received,
                                self.bytes_received / 1_048_576,
                                self.latency_ms.round()
                            ))
                            .size(11.0)
                            .color(crate::theme::TEXT_MUTED),
                        );
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(crate::theme::BG_MAIN)
                    .inner_margin(Margin::symmetric(16, 12)),
            )
            .show(ctx, |ui| {
                if let Some(tex) = &self.texture {
                    // Streaming view
                    let avail = ui.available_size();
                    let aspect = self.frame_w as f32 / self.frame_h.max(1) as f32;
                    let mut w = avail.x;
                    let mut h = w / aspect;
                    if h > avail.y {
                        h = avail.y;
                        w = h * aspect;
                    }
                    ui.centered_and_justified(|ui| {
                        ui.add(
                            egui::Image::from_texture(egui::load::SizedTexture::new(
                                tex.id(),
                                egui::vec2(w, h),
                            ))
                            .corner_radius(6),
                        );
                    });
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
                Color32::from_rgb(48, 20, 18),
                crate::theme::ERROR,
            ),
            ConnState::Connecting | ConnState::WaitingChallenge | ConnState::WaitingAuth => (
                crate::theme::WARN,
                Color32::from_rgb(46, 36, 14),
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
                Frame::none()
                    .fill(bfill)
                    .stroke(Stroke::new(1.0, bcolor))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(10, 7))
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
                                    RichText::new(&status_text).size(12.0).color(btext),
                                )
                                .wrap(),
                            );
                        });
                    });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if crate::widgets::action_button(ui, "Scan for consoles").clicked() {
                        action = Some("scan");
                    }
                    if self.scanning {
                        ui.spinner();
                        ui.label(RichText::new("Scanning...").size(12.0).color(crate::theme::TEXT_MUTED));
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Console address:")
                            .size(12.0)
                            .color(crate::theme::TEXT_SECONDARY),
                    );
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.manual_addr)
                            .desired_width(150.0)
                            .hint_text("192.168.1.20 or PC name"),
                    );
                    if crate::widgets::action_button(ui, "Use address").clicked()
                        || (resp.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        action = Some("manual");
                    }
                });
                ui.label(
                    RichText::new(
                        "Use the address shown on the Console's \"Connect a Viewer\" page if this PC isn't listed.",
                    )
                    .size(10.5)
                    .color(crate::theme::TEXT_MUTED),
                );
                ui.add_space(8.0);

                // Console list
                if !self.servers.is_empty() {
                    ui.label(
                        RichText::new("CONSOLES FOUND")
                            .size(13.0)
                            .strong()
                            .color(crate::theme::ACCENT),
                    );
                    ui.add_space(4.0);
                    for (i, s) in self.servers.iter().cloned().collect::<Vec<_>>().iter().enumerate() {
                        let is_sel = self.selected.as_ref().map(|sel| sel.addr == s.addr).unwrap_or(false);
                        crate::widgets::soft_card(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 4.5, if is_sel { crate::theme::ACCENT_BRIGHT } else { crate::theme::TEXT_MUTED });
                                ui.label(
                                    RichText::new(format!("{}  (v{})", s.name, s.version))
                                        .size(14.0)
                                        .strong()
                                        .color(crate::theme::TEXT_TITLE),
                                );
                                ui.label(
                                    RichText::new(format!("{} · {}", s.host, s.addr))
                                        .size(11.5)
                                        .color(crate::theme::TEXT_SECONDARY),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if crate::widgets::action_button(ui, "Select").clicked() {
                                        self.selected = Some(s.clone());
                                    }
                                });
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
                ui.label(
                    RichText::new("CONNECT")
                        .size(13.0)
                        .strong()
                        .color(crate::theme::ACCENT),
                );
                ui.add_space(4.0);
                crate::widgets::card(ui, |ui| {
                    if let Some(sel) = &self.selected {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Console:")
                                    .size(12.5)
                                    .color(crate::theme::TEXT_SECONDARY),
                            );
                            ui.label(
                                RichText::new(format!("{} ({})", sel.name, sel.addr))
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
                            RichText::new("Encryption password (blank if OFF):")
                                .size(12.5)
                                .color(crate::theme::TEXT_SECONDARY),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.password)
                                .desired_width(120.0)
                                .font(egui::TextStyle::Monospace)
                                .char_limit(8),
                        );
                        ui.label(
                            RichText::new("8 hex chars from the Console")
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

                ui.add_space(8.0);
                ui.label(
                    RichText::new(
                        "How it works: 1) Make sure the Console's server is ON. 2) Scan and pick this PC, \
                         or type its address above. 3) Enter the password only if password protection is ON \
                         in the Console, then click Connect.",
                    )
                    .size(11.0)
                    .color(crate::theme::TEXT_MUTED),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Tip: on this same PC the address is 127.0.0.1. Another device needs the Console's \
                         network address, shown on its Connect a Viewer page.",
                    )
                    .size(11.0)
                    .color(crate::theme::TEXT_MUTED),
                );
            });

        match action {
            Some("scan") => self.scan_now(),
            Some("manual") => self.select_manual(),
            Some("connect") => self.connect(),
            Some("disconnect") => self.disconnect(),
            _ => {}
        }
    }
}

impl eframe::App for ViewerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Auto-rescan periodically so the list stays fresh.
        if !self.scanning && self.servers.is_empty() && self.last_scan.elapsed() > Duration::from_secs(6) {
            self.start_scan();
            self.scan_now();
        }
        self.poll_stream();
        self.handle_screenshot(ctx);
        self.draw(ctx);

        if self.shot.is_some() {
            ctx.request_repaint();
        } else if matches!(self.state, ConnState::Streaming) {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}

// ---------------------------------------------------------------------------
// Discovery + streaming client
// ---------------------------------------------------------------------------

/// Discover consoles by listening for the console's UDP announcements.
fn discover() -> Vec<DiscoveredServer> {
    let mut out: Vec<DiscoveredServer> = Vec::new();
    // First: listen briefly for broadcast announcements (best-effort).
    if let Ok(sock) = UdpSocket::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), crate::protocol::DISCOVERY_PORT)) {
        sock.set_read_timeout(Some(Duration::from_millis(600))).ok();
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(800) {
            let mut buf = [0u8; 512];
            match sock.recv_from(&mut buf) {
                Ok((n, _)) => {
                    let text = String::from_utf8_lossy(&buf[..n]);
                    if text.starts_with("DISPLAY-CONSOLE") {
                        if let Some(s) = parse_announcement(&text) {
                            if !out.iter().any(|o| o.addr == s.addr) {
                                out.push(s);
                            }
                        }
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(_) => break,
            }
        }
    }
    // Fallback: also probe the local machine's own console (localhost).
    if TcpStream::connect_timeout(
        &SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), crate::protocol::tcp_port()),
        Duration::from_millis(200),
    )
    .is_ok()
    {
        let s = DiscoveredServer {
            addr: IpAddr::V4(Ipv4Addr::LOCALHOST),
            name: "This PC (Display Console)".to_string(),
            host: backend::hostname(),
            version: backend::APP_VERSION.to_string(),
        };
        if !out.iter().any(|o| o.addr == s.addr) {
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
    for part in text.split_whitespace() {
        if let Some(v) = part.strip_prefix("v") {
            version = v.to_string();
        }
        if let Some(h) = part.strip_prefix("host=") {
            host = h.to_string();
        }
        if let Some(ip) = part.strip_prefix("ip=") {
            addr = ip.parse().ok();
        }
        if let Some(n) = part.strip_prefix("name=") {
            name = n.to_string();
        }
    }
    let addr = addr?;
    if name.is_empty() {
        name = format!("Console @ {addr}");
    }
    Some(DiscoveredServer {
        addr,
        name,
        host,
        version,
    })
}

/// Connect and stream until stopped or the connection drops.
fn run_stream(
    addr: IpAddr,
    password: &str,
    tx: std::sync::mpsc::Sender<StreamEvent>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Result<(), String> {
    let port = crate::protocol::tcp_port();
    let sock_addr = SocketAddr::new(addr, port);
    let mut stream = TcpStream::connect_timeout(&sock_addr, Duration::from_secs(5))
        .map_err(|e| {
            format!(
                "Could not reach {addr}:{port} ({e}). Make sure the Console is open, the server is ON, and both devices are on the same network."
            )
        })?;
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;

    let _ = tx.send(StreamEvent::Stage(
        ConnState::WaitingChallenge,
        format!("Reached {addr}:{port}. Waiting for the console..."),
    ));

    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let client_id = uuid::Uuid::new_v4().simple().to_string();
    let description = backend::hostname();

    let hello = Message::Hello {
        protocol: crate::protocol::PROTOCOL.to_string(),
        client_id: client_id.clone(),
        description,
        os: std::env::consts::OS.to_string(),
        version: backend::APP_VERSION.to_string(),
    };
    stream
        .write_all(&crate::protocol::encode(&hello))
        .map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;

    // Challenge
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .map_err(|e| format!("challenge: {e}"))?;
    let challenge = crate::protocol::decode(line.trim()).ok_or_else(|| "bad challenge".to_string())?;
    let (salt, server_name, server_version) = match challenge {
        Message::Challenge { salt, server_name, server_version, .. } => (salt, server_name, server_version),
        _ => return Err("expected challenge".to_string()),
    };
    let _ = tx.send(StreamEvent::Stage(
        ConnState::WaitingAuth,
        format!("Found {server_name} (v{server_version}). Signing in..."),
    ));

    let proof = backend::proof(&salt, password);
    stream
        .write_all(&crate::protocol::encode(&Message::Auth { proof }))
        .map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;

    // AuthResult + Session
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .map_err(|e| format!("auth: {e}"))?;
    let auth = crate::protocol::decode(line.trim()).ok_or_else(|| "bad auth".to_string())?;
    match auth {
        Message::AuthResult { ok: true, .. } => {}
        Message::AuthResult { ok: false, message, .. } => return Err(format!("Authentication failed: {message}")),
        _ => return Err("expected auth result".to_string()),
    }
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .map_err(|e| format!("session: {e}"))?;
    let session = crate::protocol::decode(line.trim()).ok_or_else(|| "bad session".to_string())?;
    let fps = match session {
        Message::Session { fps, .. } => fps,
        _ => 30,
    };
    let _ = tx.send(StreamEvent::Stage(
        ConnState::Connecting,
        format!("Connected to {server_name} (v{server_version}) at up to {fps} fps. Waiting for the first frame..."),
    ));

    let mut reader = reader;
    let mut seq_expected: Option<u64> = None;
    loop {
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            let _ = stream.write_all(&crate::protocol::encode(&Message::Bye {
                reason: "viewer closed".to_string(),
            }));
            break;
        }
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => break, // server closed
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {
                continue;
            }
            Err(_) => break,
        }
        let Some(msg) = crate::protocol::decode(line.trim()) else {
            continue;
        };
        match msg {
            Message::Frame { seq, jpeg_b64 } => {
                // in-order guard (drop stale duplicates)
                if let Some(expected) = seq_expected {
                    if seq < expected {
                        continue;
                    }
                }
                seq_expected = Some(seq);
                let jpeg = backend::base64_decode(&jpeg_b64);
                let _ = tx.send(StreamEvent::Frame(StreamFrame { seq, jpeg, at: Instant::now() }));
            }
            Message::Bye { .. } | Message::Error { .. } => break,
            _ => {}
        }
        // report stats occasionally
        if self_stats_count(seq_expected.unwrap_or(0)) % 60 == 0 {
            let _ = stream.write_all(&crate::protocol::encode(&Message::Stats {
                client_id: client_id.clone(),
                frames_received: seq_expected.unwrap_or(0),
                bytes_received: 0,
                latency_ms: 0.0,
            }));
        }
    }
    Ok(())
}

fn self_stats_count(_x: u64) -> u64 {
    0
}
