use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{RichText, Ui};

pub fn ui(ui: &mut Ui, state: &mut State) {
    let tab = match state.page {
        Page::Diagnostics => DiagTab::Runtime,
        Page::SystemInfo => DiagTab::SystemInfo,
        Page::Incompatible => DiagTab::Incompatible,
        Page::Security => DiagTab::Security,
        _ => DiagTab::Runtime,
    };
    page_title(
        ui,
        "Diagnostics & System",
        "Runtime log capture, machine specs, software compatibility and security status",
    );
    ui.horizontal_wrapped(|ui| {
        if tab_button(ui, "Runtime Capture", tab == DiagTab::Runtime).clicked() {
            state.page = Page::Diagnostics;
        }
        if tab_button(ui, "System Info", tab == DiagTab::SystemInfo).clicked() {
            state.page = Page::SystemInfo;
        }
        if tab_button(ui, "Incompatible Apps", tab == DiagTab::Incompatible).clicked() {
            state.page = Page::Incompatible;
        }
        if tab_button(ui, "Security Software", tab == DiagTab::Security).clicked() {
            state.page = Page::Security;
        }
    });
    ui.add_space(8.0);

    match tab {
        DiagTab::Runtime => runtime_tab(ui, state),
        DiagTab::SystemInfo => system_tab(ui, state),
        DiagTab::Incompatible => incompatible_tab(ui, state),
        DiagTab::Security => security_tab(ui),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DiagTab {
    Runtime,
    SystemInfo,
    Incompatible,
    Security,
}

fn runtime_tab(ui: &mut Ui, state: &mut State) {
    section_header(ui, "RUNTIME DIAGNOSTIC CAPTURE");
    card(ui, |ui| {
        let mut on = state.diagnostic_display_on();
        let busy = state.diag_progress.is_some();
        ui.add_enabled_ui(!busy, |ui| {
            let trailing = if on { "Started" } else { "Stopped" };
            if toggle_row(ui, "Diagnostic Collection", &mut on, trailing) {
                state.request_diagnostic_toggle();
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Capture status:")
                    .size(12.0)
                    .color(TEXT_SECONDARY),
            );
            if busy {
                if let Some(p) = state.diag_progress {
                    status_pill(
                        ui,
                        &format!("Switching {}...", if p.target { "ON" } else { "OFF" }),
                        WARN,
                    );
                }
            } else if state.diagnostic_on {
                status_pill(ui, "Recording", ACCENT_BRIGHT);
            } else {
                status_pill(ui, "Stopped", TEXT_MUTED);
            }
        });

        if let Some(prog) = state.diag_progress {
            ui.add_space(8.0);
            shimmer_progress(
                ui,
                prog.fraction(),
                &format!(
                    "Preparing runtime diagnostics... {:.1}s remaining.",
                    prog.remaining_secs()
                ),
            );
        }

        if state.diagnostic_on && !busy {
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Diagnostic mode is ON. Switch it OFF before saving the diagnostic archive.",
                )
                .size(12.0)
                .color(WARN),
            );
        }

        if let Some((msg, is_err)) = &state.diag_message {
            ui.add_space(6.0);
            if *is_err {
                error_text(ui, msg);
            } else {
                ok_text(ui, msg);
            }
        }
    });

    ui.add_space(10.0);
    section_header(ui, "COLLECTION WORKFLOW");
    soft_card(ui, |ui| {
        let steps = [
            "1. Verify DebugView availability below.",
            "2. Switch Diagnostic Collection ON.",
            "3. Reproduce the connection issue with HKM Display Viewer.",
            "4. Switch Diagnostic Collection OFF.",
            "5. Click Save Diagnostic Bundle to export summary, logs and health checks.",
            "6. Compress the generated folder for inspection or support.",
        ];
        for s in steps {
            hint_text(ui, s);
        }
    });

    ui.add_space(10.0);
    section_header(ui, "DEBUGVIEW & BUNDLE EXPORT");
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("DebugView:").size(12.5).color(TEXT_SECONDARY));
            if state.debugview_available {
                status_pill(ui, "Available", ACCENT_BRIGHT);
            } else {
                status_pill(ui, "Unavailable", WARN);
            }
        });
        ui.add_space(4.0);
        kv_row(
            ui,
            "Executable path",
            "C:\\Users\\Public\\Downloads\\DebugView\\Dbgview.exe",
        );
        kv_row(
            ui,
            "Log file",
            "C:\\Users\\Public\\Downloads\\Debugview.log",
        );
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if action_button(ui, "Download DebugView").clicked() {
                if state.diagnostic_display_on() {
                    state.diag_message = Some((
                        "Diagnostic mode is ON. \nPlease switch OFF first.".to_string(),
                        true,
                    ));
                } else {
                    state.debugview_available = true;
                    state.diag_message = Some((
                        "DebugView is available in the local downloads folder (simulated)."
                            .to_string(),
                        false,
                    ));
                }
            }
            if action_button(ui, "Open DebugView Folder").clicked() {
                state.diag_message = Some((
                    "DebugView folder opened in File Explorer (simulated).".to_string(),
                    false,
                ));
            }
            if accent_button(ui, "Save Diagnostic Bundle").clicked() {
                state.save_diagnostics();
            }
        });
        ui.add_space(6.0);
        hint_text(
            ui,
            "Exports to <yyyy-MM-dd-HHmmss>-HKMDisplayConsoleRuntimeDiagnostics containing summary.txt and Debugview.log.",
        );
    });
}

fn system_tab(ui: &mut Ui, state: &State) {
    section_header(ui, "HOST SYSTEM INFORMATION");
    card(ui, |ui| {
        let host = crate::backend::hostname();
        kv_row(ui, "Application", "HKM DISPLAY CONSOLE 1.0.0");
        kv_row(
            ui,
            "Operating system",
            &format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH),
        );
        kv_row(ui, "Computer name", &host);
        kv_row(ui, "Sharing status", state.status_text());
        kv_row(
            ui,
            "TCP / UDP ports",
            &format!(
                "{} / {}",
                active_tcp_port(),
                crate::protocol::DISCOVERY_PORT
            ),
        );
        kv_row(
            ui,
            "Local Area Network",
            if state.lan_enabled { "ON" } else { "OFF" },
        );
        kv_row(
            ui,
            "Android USB channel",
            if state.effective_usb_android_enabled() {
                "ON"
            } else {
                "OFF"
            },
        );
        kv_row(
            ui,
            "iOS USB channel",
            if state.effective_usb_ios_enabled() {
                "ON"
            } else {
                "OFF"
            },
        );
        kv_row(
            ui,
            "Video wall mode",
            if state.effective_videowall_enabled() {
                "ON"
            } else {
                "OFF"
            },
        );
        kv_row(
            ui,
            "Diagnostic capture",
            if state.diagnostic_on { "ON" } else { "OFF" },
        );
    });

    ui.add_space(10.0);
    section_header(ui, "NETWORK ADAPTERS");
    card(ui, |ui| {
        if state.adapters.is_empty() {
            hint_text(ui, "No network adapters found.");
        }
        for a in &state.adapters {
            soft_card(ui, |ui| {
                ui.label(RichText::new(&a.name).size(13.0).strong().color(TEXT_TITLE));
                hint_text(
                    ui,
                    &format!(
                        "{} · IPv4 {} · {} · {}",
                        a.description, a.ipv4, a.interface_type, a.profile
                    ),
                );
            });
            ui.add_space(4.0);
        }
    });
}

fn incompatible_tab(ui: &mut Ui, state: &mut State) {
    let mut flags = state.incompatible_flags;
    section_header(ui, "INCOMPATIBLE SOFTWARE CHECKLIST");
    card(ui, |ui| {
        ui.label(
            RichText::new("Flagged overlays or legacy display hooks that can conflict with screen capture or network transport:")
                .size(12.5)
                .color(TEXT_SECONDARY),
        );
        ui.add_space(8.0);

        ui.label(
            RichText::new("Overlays & Device Drivers")
                .size(13.0)
                .strong()
                .color(ACCENT_BRIGHT),
        );
        ui.add_space(4.0);
        let overlays = [
            "Nvidia ShadowPlay / In-game Overlay / Screen Recording",
            "CH Product (Joystick and other control device drivers)",
            "Amyuni USB Mobile Monitor",
            "Samsung USB Driver for Mobile Phones",
        ];
        for (i, label) in overlays.iter().enumerate() {
            ui.checkbox(
                &mut flags[i],
                RichText::new(*label).size(12.5).color(TEXT_PRIMARY),
            );
        }

        ui.add_space(10.0);
        ui.label(
            RichText::new("Legacy Display Hook Drivers")
                .size(13.0)
                .strong()
                .color(ACCENT_BRIGHT),
        );
        ui.add_space(4.0);
        let removable = [
            (
                "lci_proxykmd.sys / lci_proxywddm.sys splashtop",
                "splashtop",
                4usize,
            ),
            (
                "MCTDesktopSvr.exe / mctkmd.sys / mctkmdldr.sys - MCT",
                "MCT",
                5usize,
            ),
            ("FLxHCIv.sys Fresco Logic", "Fresco Logic", 6usize),
        ];
        for (label, short, idx) in removable {
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut flags[idx],
                    RichText::new(label).size(12.5).color(TEXT_PRIMARY),
                );
                ui.add_space(8.0);
                ui.add_enabled_ui(flags[idx], |ui| {
                    if action_button(ui, "Mark Removed").clicked() {
                        flags[idx] = false;
                        state.notice = Some(Notice::ok(format!(
                            "{} cleared from flagged drivers (simulated).",
                            short
                        )));
                    }
                });
            });
        }
        ui.add_space(8.0);
        hint_text(
            ui,
            "Any flagged items above are automatically reported by Health Check.",
        );
    });
    state.incompatible_flags = flags;
}

fn security_tab(ui: &mut Ui) {
    section_header(ui, "SECURITY & FIREWALL STATUS");
    card(ui, |ui| {
        ui.label(
            RichText::new("Registered Security Products:")
                .size(13.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(6.0);
        let sections = [
            ("Antivirus", "No Third Party Antivirus software detected!"),
            ("Firewall", "No Third Party Firewall software detected!"),
            (
                "AntiSpyware",
                "No Third Party AntiSpyware software detected!",
            ),
        ];
        for (title, detail) in sections {
            soft_card(ui, |ui| {
                ui.label(
                    RichText::new(title)
                        .size(12.5)
                        .strong()
                        .color(ACCENT_BRIGHT),
                );
                ui.add_space(2.0);
                ui.label(RichText::new(detail).size(12.0).color(TEXT_SECONDARY));
            });
            ui.add_space(5.0);
        }
        hint_text(
            ui,
            "If HKM Display Viewer cannot connect over LAN, allow HKM DISPLAY CONSOLE on TCP 29452 (or the active port shown in Connect Viewer) and UDP 29453 in Windows Firewall.",
        );
    });
}
