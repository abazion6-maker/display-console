use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{
    Align2, Color32, Context, CornerRadius, Frame, Id, Key, Label, Layout, Margin, Order, RichText,
    Sense, Stroke, Ui, Vec2,
};

struct TourStep {
    eyebrow: &'static str,
    title: &'static str,
    body: &'static str,
    bullets: &'static [&'static str],
    note: Option<&'static str>,
}

const CONTROL_BULLETS: &[&str] = &[
    "Sharing ON listens for HKM Display Viewers over TCP (default port 29452, auto-fallback if busy)",
    "Password protection uses an 8-character hex code with SHA-256 verification",
    "Timeout timers and SQLite snapshot export sit directly below",
];

const INTERFACE_BULLETS: &[&str] = &[
    "LAN & Wi-Fi — network adapters, active sockets and UDP discovery",
    "Android USB — USB tethering guidance and connected Android devices",
    "iOS USB — Apple Mobile Device USB status and connected devices",
];

const WALL_BULLETS: &[&str] = &[
    "Assign viewers to any Video Wall index from 0 to 100",
    "Inspect live layouts on the animated blue Blueprint Preview",
    "Calibrate per-display origin, rotation, brightness, contrast and quality",
];

const DIAG_BULLETS: &[&str] = &[
    "Runtime Capture records a 5-second diagnostic bundle to disk",
    "System Info & Security display host OS, network adapters and firewall tips",
    "Health Check inspects server status, VPN adapters and flagged apps",
];

fn step_info(step: usize) -> TourStep {
    match step {
        0 => TourStep {
            eyebrow: "WELCOME TO HKM",
            title: "Share this desktop on any screen",
            body: "HKM DISPLAY CONSOLE streams this PC's desktop and live system audio to HKM Display Viewer apps on laptops, tablets, Android phones, and Smart TVs over your local network.",
            bullets: &[
                "Control sharing state, SHA-256 access codes and timeout rules",
                "Pair desktop, Android, or Smart TV HKM Display Viewers in seconds",
                "Organize multi-screen Video Walls and inspect live telemetry",
            ],
            note: None,
        },
        1 => TourStep {
            eyebrow: "DASHBOARD & CONTROL",
            title: "Manage sharing & access security",
            body: "Dashboard & Control is your command center. Use the Sharing switch to accept or drop viewer streams, and configure access codes or disconnect delays.",
            bullets: CONTROL_BULLETS,
            note: None,
        },
        2 => TourStep {
            eyebrow: "CONNECT VIEWER",
            title: "Pair HKM Display Viewer clients",
            body: "Open Connect Viewer any time to view your workstation's IPv4 address, port and access code, or launch the local HKM Display Viewer directly.",
            bullets: &[],
            note: None,
        },
        3 => TourStep {
            eyebrow: "NETWORK & USB CHANNELS",
            title: "Monitor adapters & active sockets",
            body: "Under Network & USB you can inspect active network adapters, verify live TCP connections on your console port and toggle channel availability.",
            bullets: INTERFACE_BULLETS,
            note: None,
        },
        4 => TourStep {
            eyebrow: "DEVICES & VIDEO WALL STUDIO",
            title: "Track telemetry & build walls",
            body: "Connected viewers appear in Devices & Sessions with real-time bitrate, FPS and RTT. Video Wall Studio arranges displays onto shared wall canvases.",
            bullets: WALL_BULLETS,
            note: None,
        },
        _ => TourStep {
            eyebrow: "DIAGNOSTICS & HEALTH",
            title: "Verify health and export reports",
            body: "Diagnostics & Logs and Health Check run system checks and export clean runtime diagnostic bundles whenever you need to troubleshoot.",
            bullets: DIAG_BULLETS,
            note: Some("Setup complete. Click Finish to start sharing with HKM DISPLAY CONSOLE."),
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TourAction {
    Next,
    Back,
    Skip,
    Goto(usize),
    Copy,
    OpenViewer,
}

pub fn ui(ctx: &Context, state: &mut State) {
    if !state.tour_active {
        return;
    }
    let step_idx = state.tour_step.min(TOUR_STEPS - 1);
    let step = step_info(step_idx);
    let is_last = step_idx + 1 >= TOUR_STEPS;

    let mut action: Option<TourAction> = None;

    ctx.input(|i| {
        if i.key_pressed(Key::Escape) {
            action = Some(TourAction::Skip);
        } else if i.key_pressed(Key::Enter) || i.key_pressed(Key::ArrowRight) {
            action = Some(TourAction::Next);
        } else if i.key_pressed(Key::ArrowLeft) {
            action = Some(TourAction::Back);
        }
    });

    let screen = ctx.screen_rect();
    egui::Area::new(Id::new("tour_backdrop"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(4, 9, 18, 184));
        });

    let host = crate::backend::hostname();
    let ip = crate::backend::primary_ipv4();
    let password_line = if state.encryption_enabled {
        format!("{}  ·  required", state.password)
    } else {
        "Not required — protection is OFF".to_string()
    };
    let server_line = if state.server_link_error.is_some() {
        "Port unavailable — check another service"
    } else if state.effective_server_running() {
        "Sharing ON"
    } else {
        "Sharing OFF - switch ON first"
    };
    let card_width = (screen.width() * 0.66).clamp(420.0, 640.0);

    egui::Area::new(Id::new("tour_card"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            Frame::NONE
                .fill(BG_CARD)
                .stroke(Stroke::new(1.5_f32, ACCENT_BRIGHT))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(card_width);
                    draw_card(
                        ui,
                        state,
                        step_idx,
                        &step,
                        is_last,
                        &host,
                        &ip,
                        &password_line,
                        server_line,
                        &mut action,
                    );
                });
        });

    match action {
        Some(TourAction::Next) => state.tour_next(),
        Some(TourAction::Back) => state.tour_back(),
        Some(TourAction::Skip) => state.finish_tour(),
        Some(TourAction::Goto(i)) => state.tour_goto(i),
        Some(TourAction::Copy) => ui_copy_details(ctx, state),
        Some(TourAction::OpenViewer) => super::connect::open_viewer_app(state),
        None => {}
    }
}

fn ui_copy_details(ctx: &Context, state: &mut State) {
    ctx.copy_text(super::connect::connection_details_text(state));
    state.notice = Some(Notice::ok("Connection details copied to the clipboard."));
}

#[allow(clippy::too_many_arguments)]
fn draw_card(
    ui: &mut Ui,
    state: &mut State,
    step_idx: usize,
    step: &TourStep,
    is_last: bool,
    host: &str,
    ip: &str,
    password_line: &str,
    server_line: &str,
    action: &mut Option<TourAction>,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("HKM DISPLAY CONSOLE TOUR")
                .size(11.0)
                .strong()
                .color(ACCENT_BRIGHT),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new(format!("STEP {} OF {}", step_idx + 1, TOUR_STEPS))
                .size(10.5)
                .color(TEXT_MUTED),
        );
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            for i in (0..TOUR_STEPS).rev() {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(18.0, 16.0), Sense::click());
                let c = rect.center();
                if i == step_idx {
                    let pill = egui::Rect::from_center_size(c, Vec2::new(16.0, 6.0));
                    ui.painter()
                        .rect_filled(pill, CornerRadius::same(3), ACCENT_BRIGHT);
                } else if i < step_idx {
                    ui.painter().circle_filled(c, 3.0, ACCENT);
                } else {
                    ui.painter()
                        .circle_stroke(c, 3.0, Stroke::new(1.2_f32, TEXT_MUTED));
                }
                if resp.clicked() {
                    *action = Some(TourAction::Goto(i));
                }
            }
        });
    });

    ui.add_space(6.0);
    ui.label(
        RichText::new(step.eyebrow)
            .size(11.0)
            .strong()
            .color(ACCENT_BRIGHT),
    );
    ui.add_space(2.0);
    ui.add(
        Label::new(
            RichText::new(step.title)
                .size(20.5)
                .strong()
                .color(TEXT_TITLE),
        )
        .wrap(),
    );
    ui.add_space(4.0);
    ui.add(Label::new(RichText::new(step.body).size(12.5).color(TEXT_SECONDARY)).wrap());

    if step_idx == 2 {
        let port = active_tcp_port();
        ui.add_space(10.0);
        Frame::NONE
            .fill(BG_CARD_SOFT)
            .stroke(Stroke::new(1.0_f32, BORDER_SOFT))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("ADDRESS")
                                .size(9.5)
                                .strong()
                                .color(TEXT_MUTED),
                        );
                        ui.label(
                            RichText::new(format!("{ip}:{port}"))
                                .size(17.0)
                                .strong()
                                .monospace()
                                .color(TEXT_TITLE),
                        );
                    });
                    ui.add_space(14.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("PASSWORD")
                                .size(9.5)
                                .strong()
                                .color(TEXT_MUTED),
                        );
                        ui.label(
                            RichText::new(password_line)
                                .size(12.5)
                                .monospace()
                                .color(if state.encryption_enabled {
                                    ACCENT_BRIGHT
                                } else {
                                    TEXT_SECONDARY
                                }),
                        );
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "Host: {host}  ·  Same PC: 127.0.0.1  ·  {server_line}"
                    ))
                    .size(10.5)
                    .color(TEXT_MUTED),
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if accent_button(ui, "Copy pairing details").clicked() {
                        *action = Some(TourAction::Copy);
                    }
                    if action_button(ui, "Launch HKM Display Viewer").clicked() {
                        *action = Some(TourAction::OpenViewer);
                    }
                });
            });
        ui.add_space(6.0);
        ui.add(
            Label::new(
                RichText::new(
                    "In HKM Display Viewer: click Scan for consoles and select this PC, or enter the address above and click Connect.",
                )
                .size(11.5)
                .color(TEXT_SECONDARY),
            )
            .wrap(),
        );
    } else {
        ui.add_space(8.0);
        for b in step.bullets {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 18.0), Sense::hover());
                let c = rect.center();
                ui.painter()
                    .circle_filled(c, 5.5, Color32::from_rgb(20, 48, 96));
                ui.painter().circle_filled(c, 2.4, ACCENT_BRIGHT);
                ui.add_space(3.0);
                ui.add(Label::new(RichText::new(*b).size(12.0).color(TEXT_PRIMARY)).wrap());
            });
            ui.add_space(3.0);
        }
    }

    if let Some(note) = step.note {
        ui.add_space(6.0);
        ui.add(Label::new(RichText::new(note).size(11.5).color(OK)).wrap());
    }

    ui.add_space(12.0);
    let (line, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(line, 0.0, BORDER_SOFT);
    ui.add_space(8.0);

    ui.horizontal(|ui| {
        if action_button(ui, "Skip tour").clicked() {
            *action = Some(TourAction::Skip);
        }
        ui.label(
            RichText::new("Esc skips · Arrows move · Enter next")
                .size(10.0)
                .color(TEXT_MUTED),
        );
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            let next_label = if is_last { "Finish" } else { "Next" };
            if accent_button(ui, next_label).clicked() {
                *action = Some(TourAction::Next);
            }
            if step_idx > 0 && action_button(ui, "Back").clicked() {
                *action = Some(TourAction::Back);
            }
        });
    });
}
