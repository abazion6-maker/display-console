use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{
    Align2, Color32, CornerRadius, FontId, Frame, Label, Margin, RichText, Sense, Stroke, Ui, Vec2,
};

/// Plain-text summary of everything a viewer needs. Used by the copy button
/// on this page and by step 2 of the first-run tour.
pub fn connection_details_text(state: &State) -> String {
    let host = crate::backend::hostname();
    let ip = crate::backend::primary_ipv4();
    let password = if state.encryption_enabled {
        format!("{} (required)", state.password)
    } else {
        "Not required (password protection is OFF)".to_string()
    };
    format!(
        "Display Console connection details\n\
         Computer: {host}\n\
         Address: {ip} (same PC: 127.0.0.1)\n\
         Port: {TCP_PORT} (TCP)\n\
         Password: {password}\n\
         Server: {}\n\
         Viewer app: Display Viewer (display-viewer)",
        if state.effective_server_running() {
            "ON"
        } else {
            "OFF - turn it ON on the Control page"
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
        Some(path) => match std::process::Command::new(&path).spawn() {
            Ok(_) => {
                state.notice = Some(Notice::ok(
                    "Display Viewer is opening. Click Scan for consoles there, pick this PC, then Connect.",
                ));
            }
            Err(e) => {
                state.notice = Some(Notice::error(format!(
                    "Could not open Display Viewer: {e}"
                )));
            }
        },
        None => {
            state.notice = Some(Notice::error(
                "Display Viewer was not found next to the console app. Build the project (or copy display-viewer next to display-console), then try again.",
            ));
        }
    }
}

pub fn ui(ui: &mut Ui, state: &mut State) {
    page_title(
        ui,
        "Connect a Viewer",
        "How to open the viewer app and link it to this PC",
    );
    ui.add_space(6.0);

    section_header(ui, "HOW IT CONNECTS");
    card(ui, |ui| {
        if ui.available_width() >= 520.0 {
            ui.horizontal(|ui| {
                flow_box(
                    ui,
                    "THIS PC",
                    "Display Console",
                    if state.server_link_error.is_some() {
                        "Server ON - viewer link unavailable"
                    } else if state.effective_server_running() {
                        "Server ON - waiting for viewers"
                    } else {
                        "Server OFF - switch it ON"
                    },
                    state.effective_server_running() && state.server_link_error.is_none(),
                );
                flow_arrow(ui, "Wi-Fi / LAN", &format!("TCP {TCP_PORT}"));
                flow_box(
                    ui,
                    "VIEWER DEVICE",
                    "Display Viewer",
                    "Scan for consoles or type this PC's address",
                    true,
                );
            });
        } else {
            flow_box(
                ui,
                "THIS PC",
                "Display Console",
                if state.server_link_error.is_some() {
                    "Server ON - viewer link unavailable"
                } else if state.effective_server_running() {
                    "Server ON - waiting for viewers"
                } else {
                    "Server OFF - switch it ON"
                },
                state.effective_server_running() && state.server_link_error.is_none(),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Connection: Wi-Fi / LAN  ·  TCP {TCP_PORT}"))
                        .size(11.5)
                        .color(ACCENT_BRIGHT),
                );
            });
            ui.add_space(4.0);
            flow_box(
                ui,
                "VIEWER DEVICE",
                "Display Viewer",
                "Scan for consoles or type this PC's address",
                true,
            );
        }
    });

    ui.add_space(12.0);
    section_header(ui, "THIS PC'S CONNECTION DETAILS");
    let host = crate::backend::hostname();
    let ip = crate::backend::primary_ipv4();
    let server_on = state.effective_server_running() && state.server_link_error.is_none();
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(236.0, 84.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    soft_card(ui, |ui| {
                        ui.set_min_width(214.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("NETWORK ADDRESS")
                                    .size(10.5)
                                    .strong()
                                    .color(TEXT_MUTED),
                            );
                            ui.label(
                                RichText::new(&ip)
                                    .size(22.0)
                                    .strong()
                                    .monospace()
                                    .color(TEXT_TITLE),
                            );
                            ui.label(
                                RichText::new(format!("Port {TCP_PORT}  ·  same PC: 127.0.0.1"))
                                    .size(11.5)
                                    .color(TEXT_SECONDARY),
                            );
                        });
                    });
                },
            );
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    if state.server_link_error.is_some() {
                        status_pill(ui, "Viewer link unavailable", WARN);
                    } else if server_on {
                        status_pill(ui, "Server ON · ready for viewers", ACCENT_BRIGHT);
                    } else {
                        status_pill(ui, "Server OFF · viewers can't connect", WARN);
                    }
                });
                ui.add_space(4.0);
                if state.server_link_error.is_some() {
                    ui.add(
                        Label::new(
                            RichText::new(format!(
                                "The viewer link could not start on port {TCP_PORT} because another program is already using it. Close that program (for example another remote-screen service), then restart Display Console."
                            ))
                            .size(11.5)
                            .color(WARN),
                        )
                        .wrap(),
                    );
                } else if state.is_switching() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new("Applying server change...")
                                .size(11.5)
                                .color(WARN),
                        );
                    });
                } else if !state.server_on {
                    if accent_button(ui, "Turn server ON").clicked() {
                        state.request_server_toggle(true);
                    }
                } else {
                    ui.label(
                        RichText::new("Keep the Console open while viewers are connected.")
                            .size(11.0)
                            .color(TEXT_MUTED),
                    );
                }
            });
        });
        ui.add_space(8.0);
        kv_row(ui, "Computer name", &host);
        kv_row(ui, "Port", &format!("{TCP_PORT} (TCP)"));
        kv_row(ui, "Automatic discovery", "Broadcast on your local network (UDP 28253)");
        if state.encryption_enabled {
            kv_row_colored(
                ui,
                "Encryption password",
                &format!("{}  ·  required in the viewer", state.password),
                ACCENT_BRIGHT,
            );
        } else {
            kv_row_colored(
                ui,
                "Encryption password",
                "Not required — password protection is OFF",
                TEXT_SECONDARY,
            );
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if accent_button(ui, "Copy connection details").clicked() {
                ui.ctx().copy_text(connection_details_text(state));
                state.notice = Some(Notice::ok(
                    "Connection details copied to the clipboard.",
                ));
            }
            if action_button(ui, "Open Display Viewer on this PC").clicked() {
                open_viewer_app(state);
            }
            if action_button(ui, "Replay the tour").clicked() {
                state.start_tour();
            }
        });
        ui.add_space(4.0);
        hint_text(
            ui,
            "Change the password or turn password protection ON/OFF on the Control page.",
        );
    });

    ui.add_space(12.0);
    section_header(ui, "STEP BY STEP");
    card(ui, |ui| {
        step_row(
            ui,
            1,
            "Turn the server ON",
            "On the Control page, switch Server ON. The pill in the top-right corner should read \"Server: ON (idle)\" or \"Server: ON (connected)\".",
        );
        step_row(
            ui,
            2,
            "Open Display Viewer",
            "The viewer app is included with this project: run display-viewer (it sits in the same folder as the console app). On another device, copy that viewer app there and open it. To try it on this PC, use \"Open Display Viewer on this PC\" above.",
        );
        step_row(
            ui,
            3,
            "Find this PC",
            "In the viewer, click \"Scan for consoles\" and pick this PC from the list. If nothing appears, type the address shown above into \"Console address\" in the viewer and click \"Use address\".",
        );
        step_row(
            ui,
            4,
            "Enter the password (only if protection is ON)",
            "If \"Password protection and encryption\" is ON in the Console, type the 8-character password shown above into the viewer. If it is OFF, leave the password box empty.",
        );
        step_row(
            ui,
            5,
            "Click Connect",
            "The shared screen appears inside the viewer window. This PC then shows the device under Connections with live speed, frame rate and delay.",
        );
        step_row_last(
            ui,
            6,
            "Stop when you're done",
            "Click Disconnect in the viewer, or switch the server OFF on the Control page.",
        );
    });

    ui.add_space(12.0);
    section_header(ui, "IF IT DOESN'T CONNECT");
    card(ui, |ui| {
        tip_row(
            ui,
            "Viewer can't find this PC?",
            "Make sure both devices are on the same Wi-Fi or network, the server is ON, and LAN Network Adapters is enabled. Then type the address above into the viewer's Console address box.",
        );
        tip_row(
            ui,
            "Connection failed or timed out?",
            "Allow Display Console and Display Viewer through Windows Firewall when prompted (TCP 28252 for the stream, UDP 28253 for automatic discovery).",
        );
        tip_row(
            ui,
            "Password rejected?",
            "Copy the exact 8-character code shown above, or switch password protection OFF in the Console and leave the viewer's password box empty.",
        );
        tip_row(
            ui,
            "Server shows OFF?",
            "Viewers are refused while the server is OFF. Switch it ON on the Control page and wait for the status pill to turn green.",
        );
    });
}

fn flow_box(ui: &mut Ui, eyebrow: &str, title: &str, subtitle: &str, live: bool) {
    ui.allocate_ui_with_layout(
        Vec2::new(186.0, 82.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            Frame::none()
                .fill(BG_CARD_SOFT)
                .stroke(Stroke::new(1.0, if live { ACCENT } else { BORDER_SOFT }))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_width(164.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(eyebrow)
                                .size(9.5)
                                .strong()
                                .color(if live { ACCENT_BRIGHT } else { WARN }),
                        );
                        ui.label(
                            RichText::new(title)
                                .size(14.0)
                                .strong()
                                .color(TEXT_TITLE),
                        );
                        ui.add(
                            Label::new(RichText::new(subtitle).size(10.5).color(TEXT_SECONDARY))
                                .wrap(),
                        );
                    });
                });
        },
    );
}

fn flow_arrow(ui: &mut Ui, top: &str, bottom: &str) {
    ui.allocate_ui_with_layout(
        Vec2::new(96.0, 82.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            ui.add_space(16.0);
            ui.label(
                RichText::new(format!("{top}  ->"))
                    .size(10.5)
                    .color(ACCENT_BRIGHT),
            );
            ui.label(
                RichText::new(format!("{bottom}  ->"))
                    .size(10.5)
                    .color(TEXT_SECONDARY),
            );
        },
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
        ui.painter()
            .circle_filled(c, 11.5, Color32::from_rgb(20, 86, 36));
        ui.painter()
            .circle_stroke(c, 11.5, Stroke::new(1.0, ACCENT));
        ui.painter().text(
            c,
            Align2::CENTER_CENTER,
            n.to_string(),
            FontId::new(12.5, egui::FontFamily::Proportional),
            Color32::WHITE,
        );
        ui.add_space(2.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .size(13.0)
                    .strong()
                    .color(TEXT_TITLE),
            );
            ui.add(Label::new(RichText::new(body).size(12.0).color(TEXT_SECONDARY)).wrap());
        });
    });
}

fn tip_row(ui: &mut Ui, question: &str, answer: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 3.0, ACCENT);
        ui.vertical(|ui| {
            ui.label(
                RichText::new(question)
                    .size(12.5)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.add(Label::new(RichText::new(answer).size(11.5).color(TEXT_SECONDARY)).wrap());
        });
    });
    ui.add_space(6.0);
}
