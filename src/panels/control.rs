use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{RichText, TextEdit, Ui};

pub fn ui(ui: &mut Ui, state: &mut State) {
    page_title(ui, "Control", "Server, startup, encryption and maintenance");
    ui.add_space(6.0);

    section_header(ui, "SERVER");
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                let (label, color) = if state.is_switching() {
                    ("Server: switching...", WARN)
                } else if state.server_on {
                    (state.status_text(), ACCENT_BRIGHT)
                } else {
                    ("Server: OFF", TEXT_SECONDARY)
                };
                ui.label(RichText::new(label).size(18.0).strong().color(color));
                ui.label(
                    RichText::new(format!(
                        "{} connected device(s)  ·  TCP port {}  ·  Video wall mode {}",
                        state.connected_count(),
                        TCP_PORT,
                        if state.videowall_enabled { "ON" } else { "OFF" }
                    ))
                    .size(12.0)
                    .color(TEXT_SECONDARY),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut on = state.server_toggle_on();
                if toggle(ui, &mut on).changed() {
                    state.request_server_toggle(on);
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(if state.server_toggle_on() {
                        "Server ON"
                    } else {
                        "Server OFF"
                    })
                    .size(13.0)
                    .color(TEXT_PRIMARY),
                );
            });
        });
        if state.is_switching() {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new("Applying change and restarting the server...")
                        .size(12.0)
                        .color(WARN),
                );
            });
        }
        if let Some(msg) = &state.control_message {
            ui.add_space(4.0);
            hint_text(ui, msg);
        }
    });

    ui.add_space(12.0);
    section_header(ui, "CONNECT A VIEWER");
    card(ui, |ui| {
        let host = crate::backend::hostname();
        let ip = crate::backend::primary_ipv4();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{host}  ·  {ip}:{}", TCP_PORT))
                    .size(14.0)
                    .strong()
                    .monospace()
                    .color(TEXT_TITLE),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if state.encryption_enabled {
                    status_pill(ui, "Password required", WARN);
                } else {
                    status_pill(ui, "No password needed", ACCENT_BRIGHT);
                }
            });
        });
        let pw = if state.encryption_enabled {
            format!("Password required: {}", state.password)
        } else {
            "Password: not required (protection is OFF)".to_string()
        };
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "Open Display Viewer, scan for this PC or type the address, then connect. {pw}"
                ))
                .size(12.0)
                .color(TEXT_SECONDARY),
            )
            .wrap(),
        );
        ui.add_space(6.0);
        if state.server_link_error.is_some() {
            error_text(
                ui,
                &format!(
                    "Viewer link unavailable: port {TCP_PORT} is already in use by another program. Close it and restart Display Console."
                ),
            );
            ui.add_space(4.0);
        }
        ui.horizontal_wrapped(|ui| {
            if accent_button(ui, "Open connection guide").clicked() {
                state.page = Page::ConnectViewer;
            }
            if action_button(ui, "Open Display Viewer").clicked() {
                super::connect::open_viewer_app(state);
            }
        });
    });

    ui.add_space(12.0);
    section_header(ui, "STARTUP & ACCESS");
    card(ui, |ui| {
        let mut auto = state.auto_start;
        let auto_trailing = if auto { "Automatic" } else { "Manual" };
        if toggle_row(
            ui,
            "Automatic start at system boot",
            &mut auto,
            auto_trailing,
        ) {
            state.auto_start = auto;
            state.control_message = Some(format!(
                "Start type set to {}.",
                if auto { "Automatic" } else { "Manual" }
            ));
        }

        ui.add_space(4.0);
        let mut enc = state.encryption_enabled;
        let enc_trailing = if enc { "ON" } else { "OFF" };
        if toggle_row(
            ui,
            "Password protection and encryption",
            &mut enc,
            enc_trailing,
        ) {
            state.set_encryption(enc);
        }

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Encryption password")
                    .size(12.5)
                    .color(TEXT_SECONDARY),
            );
            ui.add_space(6.0);
            ui.add_enabled_ui(state.encryption_enabled, |ui| {
                ui.add(
                    TextEdit::singleline(&mut state.password)
                        .desired_width(110.0)
                        .font(egui::TextStyle::Monospace)
                        .char_limit(8),
                );
            });
            if action_button(ui, "New").clicked() {
                state.generate_password();
            }
        });
        hint_text(
            ui,
            "8 uppercase hexadecimal characters (0-9, A-F). Toggling restarts the server.",
        );

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);

        ui.label(
            RichText::new("CONNECTION DELAYS")
                .size(12.5)
                .strong()
                .color(ACCENT),
        );
        hint_text(
            ui,
            "Press Enter to apply. Use -1 for infinite delay; invalid values keep the previous setting.",
        );
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.add_sized(
                [170.0, 20.0],
                egui::Label::new(
                    RichText::new("Connection loss delay")
                        .size(13.0)
                        .color(TEXT_PRIMARY),
                ),
            );
            let resp = ui.add(
                TextEdit::singleline(&mut state.loss_delay_input)
                    .desired_width(64.0)
                    .font(egui::TextStyle::Monospace),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                state.apply_loss_delay();
            }
            ui.label(RichText::new("sec").size(12.0).color(TEXT_SECONDARY));
            ui.label(
                RichText::new(format!("Current: {}", delay_label(state.loss_delay_ms)))
                    .size(11.5)
                    .color(TEXT_MUTED),
            );
        });
        if let Some(h) = &state.loss_delay_hint {
            if h.starts_with('*') {
                error_text(ui, h);
            } else {
                ok_text(ui, h);
            }
        }

        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.add_sized(
                [170.0, 20.0],
                egui::Label::new(
                    RichText::new("Connection close delay")
                        .size(13.0)
                        .color(TEXT_PRIMARY),
                ),
            );
            let resp = ui.add(
                TextEdit::singleline(&mut state.close_delay_input)
                    .desired_width(64.0)
                    .font(egui::TextStyle::Monospace),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                state.apply_close_delay();
            }
            ui.label(RichText::new("sec").size(12.0).color(TEXT_SECONDARY));
            ui.label(
                RichText::new(format!("Current: {}", seconds_label(state.close_delay_s)))
                    .size(11.5)
                    .color(TEXT_MUTED),
            );
        });
        if let Some(h) = &state.close_delay_hint {
            if h.starts_with('*') {
                error_text(ui, h);
            } else {
                ok_text(ui, h);
            }
        }
    });

    ui.add_space(12.0);
    section_header(ui, "MAINTENANCE");
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if action_button(ui, "Clear console settings").clicked() {
                state.confirm = Some(ConfirmDialog {
                    kind: ConfirmKind::ClearSettings,
                });
            }
            if action_button(ui, "Clear Windows display settings").clicked() {
                state.confirm = Some(ConfirmDialog {
                    kind: ConfirmKind::ClearDisplaySettings,
                });
            }
            if action_button(ui, "Export console settings").clicked() {
                state.export_settings();
            }
        });
        ui.add_space(6.0);
        hint_text(
            ui,
            "Export saves a JSON snapshot (display-console-settings.json) in the current folder.",
        );
        hint_text(
            ui,
            "This version is a local simulation: it does not change Windows services, registry entries or display drivers.",
        );
        if let Some(msg) = &state.control_message {
            if msg.starts_with("Export") || msg.starts_with("Console settings cleared") {
                ui.add_space(5.0);
                ui.label(RichText::new(msg).size(12.0).color(ACCENT_BRIGHT));
            }
        }
    });
}
