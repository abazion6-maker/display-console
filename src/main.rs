#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backend;
mod db;
mod model;
mod panels;
mod protocol;
mod theme;
mod widgets;

use eframe::egui;
use egui::{
    Align, Align2, Color32, CornerRadius, Frame, Id, Key, Layout, Margin, RichText, Sense, Stroke,
    Ui, Vec2,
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
    pending_save: bool,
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
        // Start the TCP server so real viewers can connect; it runs in a
        // background thread and stays in sync with the UI state.
        let password = std::sync::Arc::new(std::sync::Mutex::new(
            crate::model::random_password(),
        ));
        let (server, server_error) = match crate::backend::start_server(shared.clone(), password) {
            Ok(handle) => (Some(handle), None),
            Err(e) => {
                eprintln!("Display Console server could not start: {e}");
                (None, Some(e))
            }
        };
        let db = crate::db::Db::open(&crate::model::data_dir()).ok();
        let mut state = State::new();
        state.server_link_error = server_error;
        if no_tour {
            state.tour_active = false;
        }
        if let Some(page) = startup_page {
            state.page = page;
            // An explicit startup page asks for that page directly, not the tour overlay.
            state.tour_active = false;
        }
        if force_tour {
            state.start_tour();
            if let Some(step) = tour_step {
                state.tour_goto(step);
            }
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
            pending_save: false,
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

    /// Cheap change detection: returns true when the persisted settings
    /// snapshot differs from the current UI state, so we only write the DB
    /// when something actually changed.
    fn state_should_save(&self) -> bool {
        let s = &self.state;
        let d = self.db.as_ref();
        let Some(d) = d else { return false };
        let now_on = if s.server_on { "1" } else { "0" };
        let now_enc = if s.encryption_enabled { "1" } else { "0" };
        let now_lan = if s.lan_enabled { "1" } else { "0" };
        let now_ua = if s.usb_android_enabled { "1" } else { "0" };
        let now_ui = if s.usb_ios_enabled { "1" } else { "0" };
        let now_vw = if s.videowall_enabled { "1" } else { "0" };
        d.setting_get("server_on", "1") != now_on
            || d.setting_get("encryption_enabled", "0") != now_enc
            || d.setting_get("lan_enabled", "1") != now_lan
            || d.setting_get("usb_android_enabled", "0") != now_ua
            || d.setting_get("usb_ios_enabled", "0") != now_ui
            || d.setting_get("videowall_enabled", "1") != now_vw
            || d.setting_get("tour_done", "0") != if s.tour_done { "1" } else { "0" }
            || d.setting_get("password", "") != s.password
            || d.setting_get("loss_delay_ms", &crate::model::DEFAULT_LOSS_DELAY_MS.to_string())
                != s.loss_delay_ms.to_string()
            || d.setting_get("close_delay_s", &crate::model::DEFAULT_CLOSE_DELAY_S.to_string())
                != s.close_delay_s.to_string()
    }

    fn chrome(&mut self, ctx: &egui::Context) {
        let compact = ctx.screen_rect().height() < 450.0;
        let header_h = if compact { 60.0 } else { 72.0 };

        egui::TopBottomPanel::top("app_header")
            .exact_height(header_h)
            .frame(
                Frame::none()
                    .fill(HEADER_BG)
                    .inner_margin(Margin::symmetric(16, 8))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(0, 78, 25))),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let icon_size = if compact { 30.0 } else { 38.0 };
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(icon_size, icon_size), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(
                        rect,
                        CornerRadius::same(8),
                        Color32::from_rgb(1, 82, 28),
                    );
                    p.rect_stroke(
                        rect,
                        CornerRadius::same(8),
                        Stroke::new(1.0, ACCENT_BRIGHT),
                        egui::StrokeKind::Inside,
                    );
                    // Simple monitor glyph
                    let c = rect.center();
                    let screen = egui::Rect::from_center_size(
                        c + Vec2::new(0.0, -2.5),
                        Vec2::new(icon_size * 0.55, icon_size * 0.38),
                    );
                    p.rect_stroke(
                        screen,
                        CornerRadius::same(2),
                        Stroke::new(1.6, Color32::WHITE),
                        egui::StrokeKind::Inside,
                    );
                    p.line_segment(
                        [
                            c + Vec2::new(0.0, screen.bottom() - c.y),
                            c + Vec2::new(0.0, screen.bottom() - c.y + 4.0),
                        ],
                        Stroke::new(1.6, Color32::WHITE),
                    );
                    p.line_segment(
                        [
                            c + Vec2::new(-5.0, screen.bottom() - c.y + 4.0),
                            c + Vec2::new(5.0, screen.bottom() - c.y + 4.0),
                        ],
                        Stroke::new(1.6, Color32::WHITE),
                    );

                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        if compact {
                            ui.add_space(4.0);
                        }
                        ui.label(
                            RichText::new("Display Console")
                                .size(if compact { 17.0 } else { 21.0 })
                                .strong()
                                .color(TEXT_TITLE),
                        );
                        if !compact {
                            ui.label(
                                RichText::new(
                                    "Share this computer's desktop with tablets, phones and other PCs",
                                )
                                .size(11.5)
                                .color(Color32::from_rgb(196, 230, 204)),
                            );
                        }
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let status = self.state.status_text();
                        let (color, bg) = if self.state.is_switching() {
                            (WARN, Color32::from_rgba_unmultiplied(236, 184, 82, 36))
                        } else if self.state.server_on {
                            (
                                ACCENT_BRIGHT,
                                Color32::from_rgba_unmultiplied(108, 191, 130, 36),
                            )
                        } else {
                            (TEXT_MUTED, Color32::from_rgba_unmultiplied(120, 146, 126, 36))
                        };
                        Frame::none()
                            .fill(bg)
                            .stroke(Stroke::new(1.0, color))
                            .corner_radius(CornerRadius::same(11))
                            .inner_margin(Margin::symmetric(10, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(
                                        Vec2::new(9.0, 9.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().circle_filled(r.center(), 3.5, color);
                                    ui.label(
                                        RichText::new(status)
                                            .size(12.0)
                                            .strong()
                                            .color(Color32::WHITE),
                                    );
                                });
                            });
                        ui.add_space(8.0);
                        if action_button(ui, "Take the tour").clicked() {
                            self.state.start_tour();
                        }
                        if !compact && self.state.diagnostic_on {
                            ui.add_space(8.0);
                            Frame::none()
                                .fill(Color32::from_rgba_unmultiplied(236, 184, 82, 28))
                                .stroke(Stroke::new(1.0, WARN))
                                .corner_radius(CornerRadius::same(11))
                                .inner_margin(Margin::symmetric(10, 5))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("Diagnostic collection ON")
                                            .size(11.5)
                                            .color(WARN),
                                    );
                                });
                        }
                    });
                });
            });

        egui::TopBottomPanel::bottom("app_footer")
            .exact_height(30.0)
            .frame(
                Frame::none()
                    .fill(BG_CARD_SOFT)
                    .inner_margin(Margin::symmetric(12, 5))
                    .stroke(Stroke::new(1.0, BORDER_SOFT)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    footer_indicator(
                        ui,
                        "USB Android",
                        !self.state.is_switching() && self.state.effective_usb_android_enabled(),
                    );
                    footer_indicator(
                        ui,
                        "USB iOS",
                        !self.state.is_switching() && self.state.effective_usb_ios_enabled(),
                    );
                    // Diagnostic light is not server-gated; it follows DiagnosticEnabled only
                    // (MainWindow.StatusBarUpdate 0x060001a5 @ 0x4144ac).
                    footer_indicator(
                        ui,
                        "Diagnostic",
                        !self.state.is_switching() && self.state.diagnostic_on,
                    );
                    footer_indicator(
                        ui,
                        "Videowall",
                        !self.state.is_switching() && self.state.effective_videowall_enabled(),
                    );
                    footer_indicator(
                        ui,
                        "Server",
                        !self.state.is_switching() && self.state.effective_server_running(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.horizontal(|ui| {
                            if self.state.update_available {
                                if action_button(
                                    ui,
                                    &format!("New version {} available", self.state.update_version),
                                )
                                .clicked()
                                {
                                    let msi = self.state.update_msi.clone();
                                    let _ = std::thread::spawn(move || {
                                        let _ = webbrowser::open(&msi);
                                    });
                                    self.state.notice = Some(model::Notice::ok(format!(
                                        "Opening the download for version {}...",
                                        self.state.update_version
                                    )));
                                }
                            } else if self.state.update_error.is_some() {
                                ui.label(
                                    RichText::new("Update check failed")
                                        .size(10.5)
                                        .color(WARN),
                                );
                            }
                            if action_button(ui, "Check for updates").clicked() {
                                self.state.check_for_updates();
                            }
                            ui.label(
                                RichText::new(format!(
                                    "Version {} (Expiry of free version: Dec 31, 2027)",
                                    model::APP_VERSION
                                ))
                                .size(10.5)
                                .color(TEXT_MUTED),
                            );
                        });
                    });
                });
            });

        egui::SidePanel::left("nav_sidebar")
            .resizable(true)
            .default_width(272.0)
            .min_width(200.0)
            .max_width(440.0)
            .frame(
                Frame::none()
                    .fill(BG_SIDEBAR)
                    .inner_margin(Margin::symmetric(8, 6))
                    .stroke(Stroke::new(1.0, BORDER_SOFT)),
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
                Frame::none()
                    .fill(BG_MAIN)
                    .inner_margin(Margin::symmetric(18, 14)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let state = &mut self.state;
                        match state.page {
                            Page::Control => panels::control::ui(ui, state),
                            Page::ConnectViewer => panels::connect::ui(ui, state),
                            Page::Interfaces(tab) => panels::interfaces::ui(ui, state, tab),
                            Page::Connections => panels::connections::ui(ui, state),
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

fn footer_indicator(ui: &mut Ui, label: &str, on: bool) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
        ui.painter().circle_filled(
            rect.center(),
            3.5,
            if on { FOOTER_LIT } else { FOOTER_DIM },
        );
        ui.label(
            RichText::new(format!("{}: {}", label, if on { "ON" } else { "OFF" }))
                .size(10.5)
                .color(if on { TEXT_SECONDARY } else { TEXT_MUTED }),
        );
    });
    ui.add_space(2.0);
}

impl eframe::App for ConsoleApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Keep the viewer-session list and the SQLite store in sync.
        self.state.sync_viewer_sessions(&self.shared);
        if let Some(server) = &self.server {
            server.set_password(&self.state.password);
            server.set_require_password(self.state.encryption_enabled);
            server.set_online(self.state.effective_server_running());
            server.set_discovery(
                self.state.effective_server_running() && self.state.lan_enabled,
            );
        }
        self.state.apply_pending_update_result();
        self.state.tick();
        self.handle_screenshot(ctx);

        self.chrome(ctx);
        panels::modals(ctx, &mut self.state);
        panels::tour::ui(ctx, &mut self.state);

        // Persist on user-visible changes (compare a cheap snapshot).
        if self.pending_save || self.state_should_save() {
            self.state.save_persisted();
            self.pending_save = false;
        }

        // Transient notice toast
        if let Some(notice) = self.state.notice.clone() {
            let color = if notice.error { ERROR } else { ACCENT_BRIGHT };
            let bg = if notice.error {
                Color32::from_rgb(52, 20, 18)
            } else {
                Color32::from_rgb(12, 46, 20)
            };
            egui::Area::new(Id::new("notice_toast"))
                .order(egui::Order::Foreground)
                .anchor(Align2::CENTER_BOTTOM, [0.0, -42.0])
                .show(ctx, |ui| {
                    Frame::none()
                        .fill(bg)
                        .stroke(Stroke::new(1.0, color))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(14, 9))
                        .show(ui, |ui| {
                            ui.set_max_width(560.0);
                            ui.horizontal(|ui| {
                                let (r, _) =
                                    ui.allocate_exact_size(Vec2::new(9.0, 9.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 4.0, color);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&notice.text)
                                            .size(12.5)
                                            .color(Color32::from_rgb(232, 244, 234)),
                                    )
                                    .wrap(),
                                );
                            });
                        });
                });
        }

        // Keep the event loop alive: continuous frames for screenshot capture,
        // faster ticks while animating, otherwise a light periodic refresh.
        if self.shot.is_some() {
            ctx.request_repaint();
        } else if self.state.needs_animation() || self.state.diag_progress.is_some() {
            ctx.request_repaint_after(Duration::from_millis(30));
        } else {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}

fn main() -> eframe::Result<()> {
    let opts = parse_options();
    let shot_mode = opts.screenshot.is_some();

    let size = opts.size.unwrap_or([920.0, 700.0]);
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(size)
        .with_min_inner_size([480.0, 400.0])
        .with_title("Display Console")
        .with_app_id("display-console");

    if shot_mode {
        // Screenshot mode: never steal focus, and stay behind other windows on Windows.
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
        "Display Console",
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
