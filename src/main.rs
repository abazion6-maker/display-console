#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub use display_console::{audio, backend, crypto, db, model, protocol, theme, widgets};
mod panels;

use eframe::egui;
use egui::{
    Align, Align2, Color32, CornerRadius, Frame, Id, Layout, Margin, Pos2, Rect, RichText, Sense,
    Stroke, Ui, Vec2,
};
use model::*;
use std::path::PathBuf;
use std::time::Duration;
use theme::*;
use widgets::*;

struct Options {
    screenshot: Option<PathBuf>,
    no_tour: bool,
    force_tour: bool,
    page: Option<Page>,
    size: Option<[f32; 2]>,
    tour_step: Option<usize>,
}

fn parse_page(name: &str) -> Option<Page> {
    match name.to_ascii_lowercase().as_str() {
        "control" => Some(Page::Control),
        "connect" | "viewer" | "connect-viewer" => Some(Page::ConnectViewer),
        "interfaces" | "lan" => Some(Page::Interfaces(InterfaceTab::Lan)),
        "connections" => Some(Page::Connections),
        "videowall" | "wall" => Some(Page::Videowall),
        "diagnostics" => Some(Page::Diagnostics),
        "systeminfo" | "system" => Some(Page::SystemInfo),
        "incompatible" => Some(Page::Incompatible),
        "security" => Some(Page::Security),
        "troubleshoot" => Some(Page::Troubleshoot),
        _ => None,
    }
}

fn parse_options() -> Options {
    let mut screenshot = None;
    let mut no_tour = false;
    let mut force_tour = false;
    let mut page = None;
    let mut size = None;
    let mut tour_step = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--screenshot" {
            if let Some(p) = args.next() {
                screenshot = Some(PathBuf::from(p));
            }
        } else if let Some(rest) = a.strip_prefix("--screenshot=") {
            if !rest.is_empty() {
                screenshot = Some(PathBuf::from(rest));
            }
        } else if a == "--no-tour" {
            no_tour = true;
        } else if a == "--tour" {
            force_tour = true;
        } else if a == "--page" {
            if let Some(p) = args.next() {
                page = parse_page(&p);
            }
        } else if let Some(rest) = a.strip_prefix("--page=") {
            page = parse_page(rest);
        } else if a == "--size" {
            if let Some(v) = args.next() {
                size = parse_size(&v);
            }
        } else if let Some(rest) = a.strip_prefix("--size=") {
            size = parse_size(rest);
        } else if a == "--tour-step" {
            if let Some(v) = args.next() {
                tour_step = v.parse::<usize>().ok();
            }
        } else if let Some(rest) = a.strip_prefix("--tour-step=") {
            tour_step = rest.parse::<usize>().ok();
        }
    }
    Options {
        screenshot,
        no_tour,
        force_tour,
        page,
        size,
        tour_step,
    }
}

fn parse_size(text: &str) -> Option<[f32; 2]> {
    let (w, h) = text.split_once(['x', 'X'])?;
    let w: f32 = w.trim().parse().ok()?;
    let h: f32 = h.trim().parse().ok()?;
    if w >= 480.0 && h >= 400.0 {
        Some([w, h])
    } else {
        None
    }
}

struct ShotState {
    path: PathBuf,
    frames: u32,
    requested: bool,
    written: bool,
}

struct ConsoleApp {
    state: State,
    shot: Option<ShotState>,
    server: Option<crate::backend::ServerHandle>,
    shared: crate::backend::ServerShared,
    db: Option<crate::db::Db>,
    last_saved_fp: String,
    preview_target: std::sync::Arc<std::sync::atomic::AtomicU32>,
    preview_enabled: std::sync::Arc<std::sync::atomic::AtomicBool>,
    preview_stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    preview_rx: std::sync::mpsc::Receiver<Result<(u32, String, u32, u32, Vec<u8>), String>>,
    preview_tex: Option<egui::TextureHandle>,
    preview_meta: Option<(u32, String, u32, u32)>,
    preview_error: Option<String>,
}

impl ConsoleApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        shot_path: Option<PathBuf>,
        no_tour: bool,
        force_tour: bool,
        startup_page: Option<Page>,
        tour_step: Option<usize>,
    ) -> Self {
        theme::setup_style(&cc.egui_ctx);
        let shared = crate::backend::ServerShared {
            inner: std::sync::Arc::new(std::sync::Mutex::new(Default::default())),
        };

        let (mut db, db_err) = match crate::db::Db::open(&crate::model::data_dir()) {
            Ok(d) => (Some(d), None),
            Err(e) => {
                eprintln!("HKM DISPLAY CONSOLE database error: {e}");
                (None, Some(e))
            }
        };

        let mut state = State::new_with_db(db.as_ref());
        state.db_error = db_err;

        // Flush initial persisted defaults once so DB reflects current password/walls.
        if let Some(d) = db.as_mut() {
            if let Err(e) = state.flush_to_db(d) {
                state.db_error = Some(e);
            }
        }
        let last_saved_fp = state.persisted_fingerprint();

        let password = std::sync::Arc::new(std::sync::Mutex::new(state.password.clone()));
        let (server, server_error) = match crate::backend::start_server_with_config(
            shared.clone(),
            password,
            state.effective_server_running(),
            state.encryption_enabled,
            state.effective_server_running() && state.lan_enabled,
        ) {
            Ok(handle) => {
                if let Some(orig) = handle.auto_switched_from {
                    state.notice = Some(model::Notice::ok(format!(
                        "Port {orig} was busy — auto-switched HKM DISPLAY CONSOLE to free port {}.",
                        handle.bound_port
                    )));
                }
                (Some(handle), None)
            }
            Err(e) => {
                eprintln!("HKM DISPLAY CONSOLE server could not start: {e}");
                (None, Some(e))
            }
        };
        state.server_link_error = server_error;

        if no_tour {
            state.tour_active = false;
        }
        if let Some(page) = startup_page {
            state.page = page;
            state.tour_active = false;
        }
        if force_tour {
            state.start_tour();
            if let Some(step) = tour_step {
                state.tour_goto(step);
            }
        }

        let preview_target = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(
            state.effective_preview_monitor_id(),
        ));
        let preview_stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let preview_enabled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(matches!(
            state.page,
            Page::Control | Page::Connections
        )));
        let (preview_tx, preview_rx) = std::sync::mpsc::sync_channel(1);
        {
            let target_bg = preview_target.clone();
            let enabled_bg = preview_enabled.clone();
            let stop_bg = preview_stop.clone();
            let _ = std::thread::Builder::new()
                .name("hkm-preview".into())
                .spawn(move || {
                    while !stop_bg.load(std::sync::atomic::Ordering::Relaxed) {
                        if !enabled_bg.load(std::sync::atomic::Ordering::Relaxed) {
                            std::thread::sleep(Duration::from_secs(1));
                            continue;
                        }
                        let mid = target_bg.load(std::sync::atomic::Ordering::Relaxed);
                        let req = if mid > 0 { Some(mid) } else { None };
                        let res = crate::backend::capture_preview_rgba(req, 520);
                        match preview_tx.try_send(res) {
                            Ok(()) | Err(std::sync::mpsc::TrySendError::Full(_)) => {}
                            Err(std::sync::mpsc::TrySendError::Disconnected(_)) => break,
                        }
                        // A one-frame-per-second preview keeps the dashboard useful while
                        // leaving capture and JPEG work dormant on unrelated pages.
                        for _ in 0..19 {
                            if stop_bg.load(std::sync::atomic::Ordering::Relaxed) {
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(50));
                        }
                    }
                });
        }

        Self {
            state,
            shot: shot_path.map(|path| ShotState {
                path,
                frames: 0,
                requested: false,
                written: false,
            }),
            server,
            shared,
            db,
            last_saved_fp,
            preview_target,
            preview_enabled,
            preview_stop,
            preview_rx,
            preview_tex: None,
            preview_meta: None,
            preview_error: None,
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

    fn chrome(&mut self, ctx: &egui::Context) {
        let compact = ctx.screen_rect().height() < 470.0;
        let header_h = if compact { 58.0 } else { 68.0 };

        egui::TopBottomPanel::top("hkm_header")
            .exact_height(header_h)
            .frame(
                Frame::NONE
                    .fill(HEADER_BG)
                    .inner_margin(Margin::symmetric(18, 9))
                    .stroke(Stroke::new(1.0_f32, BORDER)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    paint_hkm_logo(
                        ui,
                        if compact { 32.0 } else { 40.0 },
                        self.state.effective_server_running(),
                    );
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        if compact {
                            ui.add_space(2.0);
                        }
                        ui.label(
                            RichText::new("HKM DISPLAY CONSOLE")
                                .size(if compact { 16.5 } else { 20.0 })
                                .strong()
                                .color(Color32::WHITE),
                        );
                        if !compact {
                            ui.label(
                                RichText::new(
                                    "Multi-display workspace streaming & video wall control",
                                )
                                .size(11.5)
                                .color(TEXT_TITLE),
                            );
                        }
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let status = self.state.status_text();
                        let active = self.state.effective_server_running();
                        let (color, bg) = if self.state.is_switching() {
                            (WARN, Color32::from_rgba_unmultiplied(245, 158, 11, 32))
                        } else if active {
                            (
                                ACCENT_BRIGHT,
                                Color32::from_rgba_unmultiplied(56, 189, 248, 32),
                            )
                        } else {
                            (
                                TEXT_MUTED,
                                Color32::from_rgba_unmultiplied(100, 118, 148, 32),
                            )
                        };
                        Frame::NONE
                            .fill(bg)
                            .stroke(Stroke::new(1.0_f32, color))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::symmetric(11, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    pulse_dot(ui, color, active && !self.state.is_switching());
                                    if active && self.state.connected_count() > 0 {
                                        signal_bars(ui, true, ACCENT_BRIGHT);
                                    }
                                    ui.label(
                                        RichText::new(status)
                                            .size(12.0)
                                            .strong()
                                            .color(Color32::WHITE),
                                    );
                                });
                            });
                        ui.add_space(8.0);
                        if action_button(ui, "Guided Tour").clicked() {
                            self.state.start_tour();
                        }
                        if !compact && self.state.diagnostic_on {
                            ui.add_space(8.0);
                            status_pill(ui, "Diagnostic Recording", WARN);
                        }
                    });
                });
            });

        egui::TopBottomPanel::bottom("hkm_telemetry_bar")
            .exact_height(42.0)
            .frame(
                Frame::NONE
                    .fill(BG_SIDEBAR)
                    .inner_margin(Margin::symmetric(14, 7))
                    .stroke(Stroke::new(1.0_f32, BORDER_SOFT)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("HKM DISPLAY CONSOLE v{}", model::APP_VERSION))
                            .size(11.0)
                            .strong()
                            .color(TEXT_TITLE),
                    );
                    ui.label(RichText::new("·").color(TEXT_MUTED));
                    if self.state.db_error.is_some() {
                        ui.label(
                            RichText::new("Persistence degraded (DB error)")
                                .size(11.0)
                                .color(ERROR),
                        );
                    } else {
                        ui.label(
                            RichText::new("SQLite synced")
                                .size(11.0)
                                .color(ACCENT_BRIGHT),
                        );
                    }
                    let bps = self.state.total_bitrate_bps();
                    if bps > 0 {
                        ui.label(RichText::new("·").color(TEXT_MUTED));
                        ui.label(
                            RichText::new(format!(
                                "{} · {:.1} fps",
                                format_bits(bps),
                                self.state.avg_fps()
                            ))
                            .size(11.0)
                            .monospace()
                            .color(TEXT_PRIMARY),
                        );
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.horizontal(|ui| {
                            if self.state.update_downloading || self.state.update_installing {
                                ui.label(
                                    RichText::new(&self.state.update_progress_label)
                                        .size(10.5)
                                        .color(ACCENT_BRIGHT),
                                );
                                let bar = egui::ProgressBar::new(self.state.update_progress)
                                    .desired_width(110.0)
                                    .fill(ACCENT);
                                ui.add(bar);
                            } else if self.state.update_available {
                                if accent_button(
                                    ui,
                                    &format!("Install v{}", self.state.update_version),
                                )
                                .on_hover_text("Automatically downloads and installs the update, then restarts HKM DISPLAY CONSOLE")
                                .clicked()
                                {
                                    self.state.start_update_download_and_install();
                                }
                                if self.state.update_error.is_some()
                                    && action_button(ui, "Release page").clicked()
                                {
                                    let url = self.state.update_msi.clone();
                                    let _ = std::thread::spawn(move || {
                                        let _ = webbrowser::open(&url);
                                    });
                                }
                            } else if self.state.update_checking {
                                ui.label(
                                    RichText::new("Checking releases...")
                                        .size(10.5)
                                        .color(ACCENT_BRIGHT),
                                );
                            } else if self.state.update_error.is_some() {
                                ui.label(
                                    RichText::new("Update server unreachable")
                                        .size(10.5)
                                        .color(WARN),
                                );
                            } else if self.state.update_checked {
                                ui.label(
                                    RichText::new(format!(
                                        "Up to date (v{})",
                                        backend::APP_VERSION
                                    ))
                                    .size(10.5)
                                    .color(ACCENT_BRIGHT),
                                );
                            }
                            if !self.state.update_downloading && !self.state.update_installing {
                                let btn_label = if self.state.update_checking {
                                    "Checking..."
                                } else {
                                    "Check updates"
                                };
                                if action_button(ui, btn_label).clicked() {
                                    self.state.check_for_updates();
                                }
                            }
                        });
                    });
                });
            });

        egui::SidePanel::left("hkm_workspace_rail")
            .resizable(true)
            .default_width(248.0)
            .min_width(205.0)
            .max_width(340.0)
            .frame(
                Frame::NONE
                    .fill(BG_SIDEBAR)
                    .inner_margin(Margin::symmetric(10, 10))
                    .stroke(Stroke::new(1.0_f32, BORDER_SOFT)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        panels::nav::ui(ui, &mut self.state);
                    });
            });

        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(BG_MAIN)
                    .inner_margin(Margin::symmetric(20, 16)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let state = &mut self.state;
                        let preview_snap = self
                            .preview_tex
                            .as_ref()
                            .zip(self.preview_meta.as_ref())
                            .map(|(tex, (mid, name, w, h))| (tex, *mid, name.as_str(), *w, *h));
                        match state.page {
                            Page::Control => panels::control::ui(
                                ui,
                                state,
                                preview_snap,
                                self.preview_error.as_deref(),
                            ),
                            Page::ConnectViewer => panels::connect::ui(ui, state),
                            Page::Interfaces(tab) => panels::interfaces::ui(ui, state, tab),
                            Page::Connections => panels::connections::ui(
                                ui,
                                state,
                                preview_snap,
                                self.preview_error.as_deref(),
                            ),
                            Page::Videowall => panels::videowall::ui(ui, state),
                            Page::Diagnostics
                            | Page::Incompatible
                            | Page::SystemInfo
                            | Page::Security => panels::diagnostics::ui(ui, state),
                            Page::Troubleshoot => panels::troubleshoot::ui(ui, state),
                        }
                    });
            });
    }
}

fn paint_hkm_logo(ui: &mut Ui, size: f32, active: bool) {
    let key = Id::new("hkm_brand_tex");
    let existing = ui
        .ctx()
        .data(|d| d.get_temp::<egui::TextureHandle>(key).map(|h| h.id()));
    let tex_id = if let Some(id) = existing {
        id
    } else {
        let h = ui.ctx().load_texture(
            "hkm-brand-logo",
            hkm_header_color_image(),
            egui::TextureOptions::LINEAR,
        );
        let id = h.id();
        ui.ctx().data_mut(|d| d.insert_temp(key, h));
        id
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(size, size), Sense::hover());
    ui.painter().image(
        tex_id,
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    if active {
        let t = ui.input(|i| i.time) as f32;
        let alpha = (70.0 + 75.0 * (t * 2.4).sin().abs()) as u8;
        ui.painter().rect_stroke(
            rect.expand(1.5),
            CornerRadius::same(11),
            Stroke::new(
                1.4_f32,
                Color32::from_rgba_unmultiplied(56, 189, 248, alpha),
            ),
            egui::StrokeKind::Outside,
        );
    }
}

impl eframe::App for ConsoleApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.state.sync_viewer_sessions(&self.shared);
        if let Some(server) = &self.server {
            server.set_password(&self.state.password);
            server.set_require_password(self.state.encryption_enabled);
            server.set_online(self.state.effective_server_running());
            server.set_discovery(self.state.effective_server_running() && self.state.lan_enabled);
            server.set_default_monitor(self.state.default_monitor_id);
            server.set_latency_profile(self.state.latency_profile);
            server.set_audio_enabled(self.state.audio_enabled);
            self.state.audio_capturing = server.audio_capturing();
            for (cid, mid) in std::mem::take(&mut self.state.pending_monitor_updates) {
                server.set_client_monitor(&cid, mid);
            }
        }
        self.preview_target.store(
            self.state.effective_preview_monitor_id(),
            std::sync::atomic::Ordering::Relaxed,
        );
        self.preview_enabled.store(
            matches!(self.state.page, Page::Control | Page::Connections),
            std::sync::atomic::Ordering::Relaxed,
        );
        let mut latest_preview = None;
        while let Ok(res) = self.preview_rx.try_recv() {
            latest_preview = Some(res);
        }
        if let Some(res) = latest_preview {
            match res {
                Ok((mid, name, w, h, rgba)) => {
                    let img =
                        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                    if let Some(tex) = &mut self.preview_tex {
                        tex.set(img, egui::TextureOptions::LINEAR);
                    } else {
                        self.preview_tex = Some(ctx.load_texture(
                            "hkm-monitor-preview",
                            img,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                    self.preview_meta = Some((mid, name, w, h));
                    self.preview_error = None;
                }
                Err(e) => {
                    self.preview_error = Some(e);
                }
            }
        }
        self.state.apply_pending_update_result();
        if self.state.update_should_close {
            self.state.update_should_close = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        self.state.tick();
        self.handle_screenshot(ctx);

        self.chrome(ctx);
        panels::modals(ctx, &mut self.state);
        panels::tour::ui(ctx, &mut self.state);

        // Persist only when the persisted state fingerprint actually changed.
        let fp = self.state.persisted_fingerprint();
        if fp != self.last_saved_fp {
            if let Some(db) = self.db.as_mut() {
                match self.state.flush_to_db(db) {
                    Ok(()) => {
                        self.state.db_error = None;
                        self.last_saved_fp = self.state.persisted_fingerprint();
                    }
                    Err(e) => {
                        self.state.db_error = Some(e);
                    }
                }
            } else {
                self.last_saved_fp = fp;
            }
        }

        if let Some(notice) = self.state.notice.clone() {
            let color = if notice.error { ERROR } else { ACCENT_BRIGHT };
            let bg = if notice.error {
                Color32::from_rgb(56, 20, 26)
            } else {
                Color32::from_rgb(13, 34, 68)
            };
            egui::Area::new(Id::new("notice_toast"))
                .order(egui::Order::Foreground)
                .anchor(Align2::CENTER_BOTTOM, [0.0, -44.0])
                .show(ctx, |ui| {
                    Frame::NONE
                        .fill(bg)
                        .stroke(Stroke::new(1.2_f32, color))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(14, 9))
                        .show(ui, |ui| {
                            ui.set_max_width(560.0);
                            ui.horizontal(|ui| {
                                pulse_dot(ui, color, true);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&notice.text).size(12.5).color(TEXT_PRIMARY),
                                    )
                                    .wrap(),
                                );
                            });
                        });
                });
        }

        if self.shot.is_some() {
            ctx.request_repaint();
        } else if self.state.needs_animation()
            || self.state.diag_progress.is_some()
            || self.state.update_downloading
            || self.state.update_checking
            || (self.state.effective_server_running()
                && self.state.clients.iter().any(|client| client.connected))
        {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.preview_stop
            .store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(db) = self.db.as_mut() {
            for c in &mut self.state.clients {
                c.connected = false;
            }
            let _ = self.state.flush_to_db(db);
        }
        if let Some(server) = &self.server {
            server.stop();
        }
    }
}

fn main() -> eframe::Result<()> {
    let opts = parse_options();
    let shot_mode = opts.screenshot.is_some();

    let size = opts.size.unwrap_or([1040.0, 720.0]);
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(size)
        .with_min_inner_size([540.0, 440.0])
        .with_title("HKM DISPLAY CONSOLE")
        .with_app_id("hkm-display-console")
        .with_icon(std::sync::Arc::new(hkm_window_icon()));

    if shot_mode {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let shot_path = opts.screenshot.clone();
    let no_tour = opts.no_tour;
    let force_tour = opts.force_tour;
    let startup_page = opts.page;
    let tour_step = opts.tour_step;
    eframe::run_native(
        "HKM DISPLAY CONSOLE",
        options,
        Box::new(move |cc| {
            Ok(Box::new(ConsoleApp::new(
                cc,
                shot_path,
                no_tour,
                force_tour,
                startup_page,
                tour_step,
            )))
        }),
    )
}
