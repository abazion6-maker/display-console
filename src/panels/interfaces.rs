use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{RichText, Ui};

pub fn ui(ui: &mut Ui, state: &mut State, tab: InterfaceTab) {
    page_title(
        ui,
        "Network & USB Channels",
        "Manage LAN adapters, active TCP sockets and USB driver links",
    );

    ui.horizontal(|ui| {
        if tab_button(ui, "LAN & Wi-Fi", tab == InterfaceTab::Lan).clicked() {
            state.page = Page::Interfaces(InterfaceTab::Lan);
        }
        if tab_button(ui, "Android USB", tab == InterfaceTab::Android).clicked() {
            state.page = Page::Interfaces(InterfaceTab::Android);
        }
        if tab_button(ui, "iOS USB", tab == InterfaceTab::Ios).clicked() {
            state.page = Page::Interfaces(InterfaceTab::Ios);
        }
    });
    ui.add_space(8.0);

    match tab {
        InterfaceTab::Lan => lan_tab(ui, state),
        InterfaceTab::Android => android_tab(ui, state),
        InterfaceTab::Ios => ios_tab(ui, state),
    }
}

fn lan_tab(ui: &mut Ui, state: &mut State) {
    let port = active_tcp_port();
    section_header(ui, "LOCAL AREA NETWORK");
    card(ui, |ui| {
        let server_ready =
            state.server_on && !state.is_switching() && state.switch_progress.is_none();
        let mut on = state.lan_enabled;
        let trailing = if on { "ON" } else { "OFF" };
        ui.add_enabled_ui(server_ready, |ui| {
            if toggle_row(
                ui,
                "Allow LAN discovery and viewer streaming",
                &mut on,
                trailing,
            ) {
                state.request_interface_toggle(SwitchKind::Lan);
            }
        });
        if let Some(prog) = state.switch_progress.filter(|p| p.kind == SwitchKind::Lan) {
            ui.add_space(8.0);
            shimmer_progress(
                ui,
                prog.fraction(),
                &format!(
                    "Applying {}... {:.1}s remaining, then refreshing listener.",
                    prog.kind.label(),
                    prog.remaining_secs()
                ),
            );
        } else if !state.server_on {
            ui.add_space(4.0);
            hint_text(
                ui,
                "Switch sharing ON in Dashboard & Control to modify LAN settings.",
            );
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("LAN channel:")
                    .size(12.0)
                    .color(TEXT_SECONDARY),
            );
            if state.lan_enabled && state.server_on {
                status_pill(ui, "Active", ACCENT_BRIGHT);
            } else {
                status_pill(ui, "Disabled", TEXT_MUTED);
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!(
                    "TCP {port} · UDP {} broadcast",
                    crate::protocol::DISCOVERY_PORT
                ))
                .size(12.0)
                .color(TEXT_SECONDARY),
            );
        });
        if !state.lan_enabled {
            ui.add_space(4.0);
            error_text(
                ui,
                "LAN discovery and network viewer connections are paused while disabled.",
            );
        }
    });

    ui.add_space(12.0);
    section_header(ui, "DETECTED NETWORK ADAPTERS");
    for adapter in &state.adapters {
        soft_card(ui, |ui| {
            ui.horizontal(|ui| {
                pulse_dot(
                    ui,
                    if state.lan_enabled {
                        ACCENT_BRIGHT
                    } else {
                        TEXT_MUTED
                    },
                    state.lan_enabled && state.server_on,
                );
                ui.label(
                    RichText::new(&adapter.name)
                        .size(14.0)
                        .strong()
                        .color(TEXT_TITLE),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    status_pill(
                        ui,
                        if state.lan_enabled {
                            "Enabled"
                        } else {
                            "Disabled"
                        },
                        if state.lan_enabled {
                            ACCENT_BRIGHT
                        } else {
                            TEXT_MUTED
                        },
                    );
                });
            });
            ui.label(
                RichText::new(&adapter.description)
                    .size(11.5)
                    .color(TEXT_SECONDARY),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                info_chip(ui, "IPv4", &adapter.ipv4);
                info_chip(ui, "Type", &adapter.interface_type);
                info_chip(ui, "Profile", &adapter.profile);
                if adapter.speed_mbps > 0 {
                    info_chip(ui, "Link", &format!("{} Mbps", adapter.speed_mbps));
                }
            });
        });
        ui.add_space(6.0);
    }

    ui.add_space(8.0);
    section_header(ui, "ACTIVE TCP CONNECTIONS");
    let active_net: Vec<&Client> = if state.lan_enabled && state.server_on {
        state
            .clients
            .iter()
            .filter(|c| c.conn == ConnType::Network && c.connected)
            .collect()
    } else {
        Vec::new()
    };
    let os_tcp = if state.lan_enabled && state.server_on {
        crate::backend::active_connections()
    } else {
        Vec::new()
    };
    card(ui, |ui| {
        let total = active_net.len().max(os_tcp.len());
        ui.label(
            RichText::new(format!("Active Connections on port {port}: {total}"))
                .size(13.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(4.0);
        if !active_net.is_empty() {
            for c in &active_net {
                let remote = if !c.remote_addr.is_empty() {
                    c.remote_addr.clone()
                } else {
                    format!("{}:{port}", c.ip)
                };
                let local = if !c.local_addr.is_empty() {
                    c.local_addr.clone()
                } else {
                    format!("0.0.0.0:{port}")
                };
                ui.horizontal(|ui| {
                    pulse_dot(ui, ACCENT_BRIGHT, true);
                    ui.label(
                        RichText::new(format!("{remote}  <==>  {local}"))
                            .size(12.5)
                            .monospace()
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new(format!("({})", c.description))
                            .size(11.5)
                            .color(TEXT_SECONDARY),
                    );
                });
            }
        } else if !os_tcp.is_empty() {
            for (remote, local) in &os_tcp {
                ui.horizontal(|ui| {
                    pulse_dot(ui, ACCENT_BRIGHT, true);
                    ui.label(
                        RichText::new(format!("{remote}  <==>  {local}"))
                            .size(12.5)
                            .monospace()
                            .color(TEXT_PRIMARY),
                    );
                });
            }
        } else {
            hint_text(ui, "No active TCP viewer streams on this port.");
        }
    });
}

fn android_tab(ui: &mut Ui, state: &mut State) {
    section_header(ui, "ANDROID USB CHANNEL · SIMULATION ONLY");
    card(ui, |ui| {
        let server_ready =
            state.server_on && !state.is_switching() && state.switch_progress.is_none();
        let mut on = state.usb_android_enabled;
        let trailing = if on { "ON" } else { "OFF" };
        ui.add_enabled_ui(server_ready, |ui| {
            if toggle_row(
                ui,
                "Simulate Android USB channel (no USB transport)",
                &mut on,
                trailing,
            ) {
                state.request_interface_toggle(SwitchKind::AndroidUsb);
            }
        });
        if let Some(prog) = state
            .switch_progress
            .filter(|p| p.kind == SwitchKind::AndroidUsb)
        {
            ui.add_space(8.0);
            shimmer_progress(
                ui,
                prog.fraction(),
                &format!(
                    "Applying {}... {:.1}s remaining, then refreshing listener.",
                    prog.kind.label(),
                    prog.remaining_secs()
                ),
            );
        } else if !state.server_on {
            ui.add_space(4.0);
            hint_text(
                ui,
                "Switch sharing ON in Dashboard & Control to change USB settings.",
            );
        }
        ui.add_space(6.0);
        let device_count = if state.effective_usb_android_enabled() {
            state
                .clients
                .iter()
                .filter(|c| c.os == OsType::Android && c.conn == ConnType::Usb && c.connected)
                .count()
        } else {
            0
        };
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Android USB status:")
                    .size(12.0)
                    .color(TEXT_SECONDARY),
            );
            if state.effective_usb_android_enabled() {
                status_pill(ui, &format!("Simulation ({})", device_count), WARN);
            } else {
                status_pill(ui, "Disabled", TEXT_MUTED);
            }
        });
        if !state.usb_android_enabled {
            ui.add_space(6.0);
            error_text(
                ui,
                "Android USB forwarding is not implemented. Viewers currently connect over the LAN.",
            );
        }
        ui.add_space(8.0);
        soft_card(ui, |ui| {
            ui.label(
                RichText::new("Android USB Status")
                    .size(12.5)
                    .strong()
                    .color(ACCENT_BRIGHT),
            );
            hint_text(
                ui,
                "This panel only changes a simulated setting; it does not detect or forward USB devices.",
            );
            hint_text(
                ui,
                "For a working connection today, use HKM Display Viewer over Wi-Fi or Ethernet.",
            );
            hint_text(
                ui,
                "USB tethering and ADB forwarding are planned, but are not available in this build.",
            );
        });
    });

    let devices: Vec<Client> = if state.effective_usb_android_enabled() {
        state
            .clients
            .iter()
            .filter(|c| c.os == OsType::Android && c.conn == ConnType::Usb && c.connected)
            .cloned()
            .collect()
    } else {
        Vec::new()
    };
    ui.add_space(12.0);
    section_header(ui, "CONNECTED ANDROID USB DEVICES");
    card(ui, |ui| {
        if devices.is_empty() {
            hint_text(ui, "No Android USB devices are connected.");
        } else {
            for c in &devices {
                device_row(ui, state, c);
            }
        }
    });
}

fn ios_tab(ui: &mut Ui, state: &mut State) {
    section_header(ui, "IOS USB CHANNEL · NOT IMPLEMENTED");
    card(ui, |ui| {
        let server_ready =
            state.server_on && !state.is_switching() && state.switch_progress.is_none();
        let mut on = state.usb_ios_enabled;
        let trailing = if on { "ON" } else { "OFF" };
        ui.add_enabled_ui(server_ready, |ui| {
            if toggle_row(
                ui,
                "Simulate iOS USB channel (no USB transport)",
                &mut on,
                trailing,
            ) {
                state.request_interface_toggle(SwitchKind::IosUsb);
            }
        });
        if let Some(prog) = state
            .switch_progress
            .filter(|p| p.kind == SwitchKind::IosUsb)
        {
            ui.add_space(8.0);
            shimmer_progress(
                ui,
                prog.fraction(),
                &format!(
                    "Applying {}... {:.1}s remaining, then refreshing listener.",
                    prog.kind.label(),
                    prog.remaining_secs()
                ),
            );
        } else if !state.server_on {
            ui.add_space(4.0);
            hint_text(
                ui,
                "Switch sharing ON in Dashboard & Control to change USB settings.",
            );
        }
        ui.add_space(6.0);
        let device_count = if state.effective_usb_ios_enabled() {
            state
                .clients
                .iter()
                .filter(|c| c.os == OsType::Ios && c.conn == ConnType::Usb && c.connected)
                .count()
        } else {
            0
        };
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("iOS USB status:")
                    .size(12.0)
                    .color(TEXT_SECONDARY),
            );
            if state.effective_usb_ios_enabled() {
                status_pill(ui, &format!("Simulation ({})", device_count), WARN);
            } else {
                status_pill(ui, "Disabled", TEXT_MUTED);
            }
        });
        if !state.usb_ios_enabled {
            ui.add_space(6.0);
            error_text(
                ui,
                "iOS USB device transport is not implemented. The panel does not attach or stream devices.",
            );
        }
        ui.add_space(8.0);
        soft_card(ui, |ui| {
            ui.label(
                RichText::new("Current iOS Support")
                    .size(12.5)
                    .strong()
                    .color(ACCENT_BRIGHT),
            );
            hint_text(ui, "iOS viewer streaming is not available in this release.");
            hint_text(
                ui,
                "The existing channel control is a UI simulation, not an Apple device check.",
            );
        });
    });

    let devices: Vec<Client> = if state.effective_usb_ios_enabled() {
        state
            .clients
            .iter()
            .filter(|c| c.os == OsType::Ios && c.conn == ConnType::Usb && c.connected)
            .cloned()
            .collect()
    } else {
        Vec::new()
    };
    ui.add_space(12.0);
    section_header(ui, "CONNECTED IOS USB DEVICES");
    card(ui, |ui| {
        if devices.is_empty() {
            hint_text(ui, "No iOS USB devices are connected.");
        } else {
            for c in &devices {
                device_row(ui, state, c);
            }
        }
    });
}

fn device_row(ui: &mut Ui, state: &mut State, c: &Client) {
    ui.horizontal(|ui| {
        pulse_dot(ui, ACCENT_BRIGHT, true);
        ui.label(
            RichText::new(&c.description)
                .size(13.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.label(
            RichText::new(format!("{}  ·  {}", c.id, c.resolution_text()))
                .size(11.5)
                .color(TEXT_SECONDARY),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if action_button(ui, "Inspect").clicked() {
                state.selected_client = Some(c.id.clone());
                state.conn_tab = ConnTab::Root;
                state.conn_filter = ConnFilter::Root;
                state.page = Page::Connections;
                state.ensure_client_edit();
            }
        });
    });
}

fn info_chip(ui: &mut Ui, label: &str, value: &str) {
    egui::Frame::NONE
        .fill(BG_CARD)
        .stroke(egui::Stroke::new(1.0_f32, BORDER_SOFT))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{}:", label))
                        .size(11.0)
                        .color(TEXT_MUTED),
                );
                ui.label(RichText::new(value).size(11.5).color(TEXT_PRIMARY));
            });
        });
}
