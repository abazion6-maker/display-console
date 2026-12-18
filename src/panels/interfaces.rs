use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{RichText, Ui};

pub fn ui(ui: &mut Ui, state: &mut State, tab: InterfaceTab) {
    page_title(
        ui,
        "Communication Interfaces",
        "Network adapters and USB cable channels",
    );
    ui.add_space(6.0);

    ui.horizontal(|ui| {
        if tab_button(ui, "LAN Network Adapters", tab == InterfaceTab::Lan).clicked() {
            state.page = Page::Interfaces(InterfaceTab::Lan);
        }
        if tab_button(ui, "USB Cable Driver Android", tab == InterfaceTab::Android).clicked() {
            state.page = Page::Interfaces(InterfaceTab::Android);
        }
        if tab_button(ui, "USB Cable Driver iOS", tab == InterfaceTab::Ios).clicked() {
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
    section_header(ui, "LOCAL AREA NETWORK");
    card(ui, |ui| {
        let mut on = state.lan_enabled;
        let trailing = if on { "ON" } else { "OFF" };
        if toggle_row(
            ui,
            "Enable Local Area Network connection",
            &mut on,
            trailing,
        ) {
            state.lan_enabled = on;
            state.notice = Some(Notice::ok(if on {
                "Local Area Network connection enabled."
            } else {
                "Local Area Network connection disabled."
            }));
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("LAN status:")
                    .size(12.0)
                    .color(TEXT_SECONDARY),
            );
            if state.lan_enabled {
                status_pill(ui, "Connected", ACCENT_BRIGHT);
            } else {
                status_pill(ui, "Disabled", TEXT_MUTED);
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("Discovery / TCP port: {}", TCP_PORT))
                    .size(12.0)
                    .color(TEXT_SECONDARY),
            );
        });
        if !state.lan_enabled {
            ui.add_space(4.0);
            error_text(
                ui,
                "LAN connection is switched OFF. Network devices cannot discover or connect to this console.",
            );
        }
    });

    ui.add_space(12.0);
    section_header(ui, "NETWORK ADAPTERS");
    for adapter in &state.adapters {
        soft_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&adapter.name)
                        .size(14.5)
                        .strong()
                        .color(TEXT_TITLE),
                );
                ui.add_space(6.0);
                status_pill(
                    ui,
                    if state.lan_enabled { "Enabled" } else { "Disabled" },
                    if state.lan_enabled { ACCENT_BRIGHT } else { TEXT_MUTED },
                );
            });
            ui.label(
                RichText::new(&adapter.description)
                    .size(12.0)
                    .color(TEXT_SECONDARY),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                info_chip(ui, "IPv4", &adapter.ipv4);
                info_chip(ui, "Interface type", &adapter.interface_type);
                info_chip(ui, "Speed", &format!("{} Mbps", adapter.speed_mbps));
                info_chip(ui, "Profile", &adapter.profile);
            });
        });
        ui.add_space(6.0);
    }

    ui.add_space(8.0);
    section_header(ui, "ACTIVE TCP CONNECTIONS");
    let local_ip = state
        .adapters
        .first()
        .map(|a| a.ipv4.clone())
        .unwrap_or_else(|| "192.168.1.10".to_string());
    let active_net: Vec<&Client> = if state.lan_enabled && state.server_on {
        state
            .clients
            .iter()
            .filter(|c| c.conn == ConnType::Network && c.connected)
            .collect()
    } else {
        Vec::new()
    };
    card(ui, |ui| {
        ui.label(
            RichText::new(format!("Active Connections: {}", active_net.len()))
                .size(13.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(4.0);
        if active_net.is_empty() {
            hint_text(ui, "No active TCP connections.");
        } else {
            for (i, c) in active_net.iter().enumerate() {
                let port = 49152 + ((i * 137 + 11) % 16000);
                ui.horizontal(|ui| {
                    dot(ui, ACCENT_BRIGHT);
                    ui.label(
                        RichText::new(format!(
                            "{}:{}  <==>  {}:{}",
                            c.ip, port, local_ip, TCP_PORT
                        ))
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
        }
    });
}

fn android_tab(ui: &mut Ui, state: &mut State) {
    section_header(ui, "USB CABLE DRIVER ANDROID");
    card(ui, |ui| {
        let mut on = state.usb_android_enabled;
        let trailing = if on { "ON" } else { "OFF" };
        if toggle_row(ui, "Enable USB Cable Driver Android", &mut on, trailing) {
            state.usb_android_enabled = on;
            state.notice = Some(Notice::ok(if on {
                "Android USB cable channel enabled."
            } else {
                "Android USB cable channel disabled."
            }));
        }
        ui.add_space(6.0);
        let device_count = if state.usb_android_enabled && state.server_on {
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
            if state.usb_android_enabled {
                status_pill(
                    ui,
                    &format!("Connected ({})", device_count),
                    ACCENT_BRIGHT,
                );
            } else {
                status_pill(ui, "Disabled", TEXT_MUTED);
            }
        });
        if !state.usb_android_enabled {
            ui.add_space(6.0);
            error_text(
                ui,
                "Android USB cable driver is switched OFF. Attached Android devices will not be served.",
            );
        }
        ui.add_space(8.0);
        soft_card(ui, |ui| {
            ui.label(
                RichText::new("How to connect an Android device")
                    .size(12.5)
                    .strong()
                    .color(ACCENT),
            );
            hint_text(
                ui,
                "1. Connect the device with a USB data cable (charging-only cables will not work).",
            );
            hint_text(
                ui,
                "2. Enable Developer options and USB debugging on the device.",
            );
            hint_text(
                ui,
                "3. Approve the computer fingerprint prompt and keep the device unlocked while connecting.",
            );
        });
    });

    let devices: Vec<Client> = if state.usb_android_enabled && state.server_on {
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
    section_header(ui, "CONNECTED ANDROID DEVICES");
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
    section_header(ui, "USB CABLE DRIVER IOS");
    card(ui, |ui| {
        let mut on = state.usb_ios_enabled;
        let trailing = if on { "ON" } else { "OFF" };
        if toggle_row(ui, "Enable USB Cable Driver iOS", &mut on, trailing) {
            state.usb_ios_enabled = on;
            state.notice = Some(Notice::ok(if on {
                "iOS USB cable channel enabled."
            } else {
                "iOS USB cable channel disabled."
            }));
        }
        ui.add_space(6.0);
        let device_count = if state.usb_ios_enabled && state.server_on {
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
            if state.usb_ios_enabled {
                status_pill(
                    ui,
                    &format!("Connected ({})", device_count),
                    ACCENT_BRIGHT,
                );
            } else {
                status_pill(ui, "Disabled", TEXT_MUTED);
            }
        });
        if !state.usb_ios_enabled {
            ui.add_space(6.0);
            error_text(
                ui,
                "iOS USB cable driver is switched OFF. Attached iOS devices will not be served.",
            );
        }
        ui.add_space(8.0);
        soft_card(ui, |ui| {
            ui.label(
                RichText::new("How to connect an iOS device")
                    .size(12.5)
                    .strong()
                    .color(ACCENT),
            );
            hint_text(
                ui,
                "1. Install the Apple mobile device support component on this PC.",
            );
            hint_text(ui, "2. Connect the device with a USB data cable.");
            hint_text(
                ui,
                "3. Tap Trust on the device when the computer prompt appears.",
            );
            ui.add_space(4.0);
            if action_button(ui, "Download iOS device support").clicked() {
                state.notice = Some(Notice::ok(
                    "Download page opened in your browser (simulated in this build).",
                ));
            }
        });
    });

    let devices: Vec<Client> = if state.usb_ios_enabled && state.server_on {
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
    section_header(ui, "CONNECTED IOS DEVICES");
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
        dot(ui, ACCENT_BRIGHT);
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
            if action_button(ui, "Open details").clicked() {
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
    egui::Frame::none()
        .fill(BG_CARD)
        .stroke(egui::Stroke::new(1.0, BORDER_SOFT))
        .corner_radius(egui::CornerRadius::same(5))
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
