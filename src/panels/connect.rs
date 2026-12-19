use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{
    Align2, Color32, CornerRadius, FontId, Frame, Label, Margin, Pos2, RichText, Sense, Stroke,
    Ui, Vec2,
};

/// Plain-text summary of everything a viewer needs. Used by the copy button
/// on this page and by the guided tour.
pub fn connection_details_text(state: &State) -> String {
    let host = crate::backend::hostname();
    let ip = crate::backend::primary_ipv4();
    let port = active_tcp_port();
    let password = if state.encryption_enabled {
        format!("{} (required)", state.password)
    } else {
        "Not required (password protection is OFF)".to_string()
    };
    format!(
        "HKM DISPLAY CONSOLE connection details\n\
         Computer: {host}\n\
         Address: {ip} (same PC: 127.0.0.1)\n\
         Port: {port} (TCP)\n\
         Password: {password}\n\
         Server: {}\n\
         Viewer app: HKM Display Viewer (display-viewer)",
        if state.effective_server_running() {
            "ON"
        } else {
            "OFF - switch sharing ON in Dashboard & Control"
        }
    )
}

/// Locate the bundled Display Viewer executable next to this console.
pub fn viewer_exe() -> Option<std::path::PathBuf> {
    let file = if cfg!(windows) {
        "display-viewer.exe"
    } else {
        "display-viewer"
    };
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(file));
        }
    }
    candidates.push(std::path::PathBuf::from(file));
    candidates.into_iter().find(|p| p.exists())
}

/// Launch the viewer app on this PC so the connection can be tried right away.
pub fn open_viewer_app(state: &mut State) {
    match viewer_exe() {
        Some(path) => match std::process::Command::new(&path)
            .env("DISPLAY_CONSOLE_PORT", active_tcp_port().to_string())
            .spawn()
        {
            Ok(_) => {
                state.notice = Some(Notice::ok(format!(
                    "HKM Display Viewer is opening for port {}. Click Scan for consoles, pick this PC, then Connect.",
                    active_tcp_port()
                )));
            }
            Err(e) => {
                state.notice = Some(Notice::error(format!(
                    "Could not open HKM Display Viewer: {e}"
                )));
            }
        },
        None => {
            state.notice = Some(Notice::error(
                "HKM Display Viewer was not found next to the console app. Build the project (or copy display-viewer next to display-console), then try again.",
            ));
        }
    }
}

pub fn ui(ui: &mut Ui, state: &mut State) {
    page_title(
        ui,
        "Connect Viewer",
        "Pair desktop, Android, or Smart TV HKM Display Viewer clients with HKM DISPLAY CONSOLE",
    );

    let port = active_tcp_port();
    let link_live = state.effective_server_running() && state.server_link_error.is_none();

    section_header(ui, "LIVE LINK TOPOLOGY");
    card(ui, |ui| {
        if ui.available_width() >= 540.0 {
            ui.horizontal(|ui| {
                flow_box(
                    ui,
                    "HOST WORKSTATION",
                    "HKM DISPLAY CONSOLE",
                    if state.server_link_error.is_some() {
                        "Listener error — port in use"
                    } else if link_live {
                        "Sharing ON · awaiting viewers"
                    } else {
                        "Sharing OFF · switch ON to host"
                    },
                    link_live,
                );
                animated_link_pipe(ui, "LAN / Wi-Fi", &format!("TCP {port}"), link_live);
                flow_box(
                    ui,
                    "VIEWER CLIENT",
                    "HKM Display Viewer",
                    &format!(
                        "Auto-discover on UDP {} or enter IP",
                        crate::protocol::DISCOVERY_PORT
                    ),
                    true,
                );
            });
        } else {
            flow_box(
                ui,
                "HOST WORKSTATION",
                "HKM DISPLAY CONSOLE",
                if link_live {
                    "Sharing ON · awaiting viewers"
                } else {
                    "Sharing OFF"
                },
                link_live,
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("TCP {port} stream · UDP {} discovery", crate::protocol::DISCOVERY_PORT))
                    .size(11.5)
                    .color(ACCENT_BRIGHT),
            );
            ui.add_space(4.0);
            flow_box(
                ui,
                "VIEWER CLIENT",
                "HKM Display Viewer",
                &format!(
                    "Auto-discover on UDP {} or enter IP",
                    crate::protocol::DISCOVERY_PORT
                ),
                true,
            );
        }
    });

    ui.add_space(12.0);
    section_header(ui, "PAIRING CREDENTIALS");
    let host = crate::backend::hostname();
    let ip = crate::backend::primary_ipv4();
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            Frame::NONE
                .fill(BG_CARD_SOFT)
                .stroke(Stroke::new(1.0_f32, ACCENT))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_min_width(235.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("PRIMARY LAN ADDRESS")
                                .size(10.0)
                                .strong()
                                .color(ACCENT_BRIGHT),
                        );
                        ui.label(
                            RichText::new(&ip)
                                .size(22.0)
                                .strong()
                                .monospace()
                                .color(TEXT_TITLE),
                        );
                        ui.label(
                            RichText::new(format!("TCP {port}  ·  Localhost: 127.0.0.1"))
                                .size(11.5)
                                .color(TEXT_SECONDARY),
                        );
                    });
                });

            ui.add_space(6.0);
            ui.vertical(|ui| {
                if state.server_link_error.is_some() {
                    status_pill(ui, "Port unavailable", WARN);
                } else if link_live {
                    status_pill(ui, "Sharing ON · Ready for viewers", ACCENT_BRIGHT);
                } else {
                    status_pill(ui, "Sharing OFF · Viewers blocked", WARN);
                }
                ui.add_space(6.0);
                if state.server_link_error.is_some() {
                    ui.add(
                        Label::new(
                            RichText::new(format!(
                                "Port {port} is currently used by another program. Free that port or set DISPLAY_CONSOLE_PORT and restart HKM DISPLAY CONSOLE."
                            ))
                            .size(11.5)
                            .color(WARN),
                        )
                        .wrap(),
                    );
                } else if state.is_switching() {
                    shimmer_progress(ui, 0.6, "Switching sharing state...");
                } else if !state.server_on {
                    if accent_button(ui, "Turn sharing ON").clicked() {
                        state.request_server_toggle(true);
                    }
                } else {
                    hint_text(
                        ui,
                        "Keep HKM DISPLAY CONSOLE open while viewers are streaming.",
                    );
                }
            });
        });

        ui.add_space(10.0);
        kv_row(ui, "Host workstation", &host);
        kv_row(ui, "Stream port", &format!("{port} (TCP)"));
        kv_row(
            ui,
            "Auto discovery",
            &format!("UDP broadcast on port {}", crate::protocol::DISCOVERY_PORT),
        );
        if state.encryption_enabled {
            kv_row_colored(
                ui,
                "Access code",
                &format!("{}  ·  required by viewer", state.password),
                ACCENT_BRIGHT,
            );
        } else {
            kv_row_colored(
                ui,
                "Access code",
                "Not required — password protection is OFF",
                TEXT_SECONDARY,
            );
        }

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            if accent_button(ui, "Copy pairing details").clicked() {
                ui.ctx().copy_text(connection_details_text(state));
                state.notice = Some(Notice::ok("Connection details copied to the clipboard."));
            }
            if action_button(ui, "Launch HKM Display Viewer").clicked() {
                open_viewer_app(state);
            }
            if action_button(ui, "Replay guided tour").clicked() {
                state.start_tour();
            }
        });
    });

    ui.add_space(12.0);
    section_header(ui, "QUICK CONNECTION GUIDE");
    card(ui, |ui| {
        step_row(
            ui,
            1,
            "Enable sharing on Dashboard & Control",
            "Confirm the status badge in the top bar reads Server: ON (idle) or Server: ON (connected).",
        );
        step_row(
            ui,
            2,
            "Open HKM Display Viewer on your target device",
            "Use HKM Display Viewer on Windows or DisplayViewer-1.1.0.apk on Android 7.0+ / Smart TV connected to the same Wi-Fi/LAN.",
        );
        step_row(
            ui,
            3,
            "Select this workstation or enter IP",
            "Click Scan for consoles in HKM Display Viewer, or enter the primary IP address above (127.0.0.1 on the same PC).",
        );
        step_row_last(
            ui,
            4,
            "Authenticate & start streaming",
            "Provide the 8-character code only if password protection is ON, then click Connect. Active streams appear under Devices & Sessions.",
        );
    });
}

fn flow_box(ui: &mut Ui, eyebrow: &str, title: &str, subtitle: &str, live: bool) {
    ui.allocate_ui_with_layout(
        Vec2::new(205.0, 86.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            Frame::NONE
                .fill(BG_CARD_SOFT)
                .stroke(Stroke::new(
                    1.2_f32,
                    if live { ACCENT_BRIGHT } else { BORDER_SOFT },
                ))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(11))
                .show(ui, |ui| {
                    ui.set_min_width(183.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(eyebrow)
                                .size(9.5)
                                .strong()
                                .color(if live { ACCENT_BRIGHT } else { WARN }),
                        );
                        ui.label(
                            RichText::new(title)
                                .size(13.5)
                                .strong()
                                .color(TEXT_TITLE),
                        );
                        ui.add(
                            Label::new(
                                RichText::new(subtitle)
                                    .size(10.5)
                                    .color(TEXT_SECONDARY),
                            )
                            .wrap(),
                        );
                    });
                });
        },
    );
}

fn animated_link_pipe(ui: &mut Ui, top: &str, bottom: &str, live: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(112.0, 86.0), Sense::hover());
    let p = ui.painter();
    let cy = rect.center().y;
    let x0 = rect.left() + 8.0;
    let x1 = rect.right() - 8.0;

    p.line_segment(
        [Pos2::new(x0, cy), Pos2::new(x1, cy)],
        Stroke::new(
            2.0_f32,
            if live { BORDER } else { BORDER_SOFT },
        ),
    );
    if live {
        let t = ui.input(|i| i.time) as f32;
        for idx in 0..3 {
            let phase = (t * 0.85 + idx as f32 * 0.33).fract();
            let px = egui::lerp(x0..=x1, phase);
            p.circle_filled(Pos2::new(px, cy), 3.2, ACCENT_BRIGHT);
        }
    }
    p.text(
        Pos2::new(rect.center().x, cy - 14.0),
        Align2::CENTER_CENTER,
        top,
        FontId::new(10.0, egui::FontFamily::Proportional),
        if live { ACCENT_BRIGHT } else { TEXT_MUTED },
    );
    p.text(
        Pos2::new(rect.center().x, cy + 14.0),
        Align2::CENTER_CENTER,
        bottom,
        FontId::new(10.0, egui::FontFamily::Monospace),
        TEXT_SECONDARY,
    );
}

fn step_row(ui: &mut Ui, n: u32, title: &str, body: &str) {
    step_inner(ui, n, title, body);
    ui.add_space(9.0);
}

fn step_row_last(ui: &mut Ui, n: u32, title: &str, body: &str) {
    step_inner(ui, n, title, body);
}

fn step_inner(ui: &mut Ui, n: u32, title: &str, body: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), Sense::hover());
        let c = rect.center();
        ui.painter().circle_filled(c, 11.5, ACCENT);
        ui.painter()
            .circle_stroke(c, 11.5, Stroke::new(1.0_f32, ACCENT_BRIGHT));
        ui.painter().text(
            c,
            Align2::CENTER_CENTER,
            n.to_string(),
            FontId::new(12.0, egui::FontFamily::Proportional),
            Color32::WHITE,
        );
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(13.0).strong().color(TEXT_TITLE));
            ui.add(Label::new(RichText::new(body).size(12.0).color(TEXT_SECONDARY)).wrap());
        });
    });
}
