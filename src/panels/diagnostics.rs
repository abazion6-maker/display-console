use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{Color32, CornerRadius, Id, RichText, Sense, Ui};

pub fn ui(ui: &mut Ui, state: &mut State) {
    let tab = match state.page {
        Page::Diagnostics => DiagTab::Runtime,
        Page::SystemInfo => DiagTab::SystemInfo,
        Page::Incompatible => DiagTab::Incompatible,
        Page::Security => DiagTab::Security,
        _ => DiagTab::Runtime,
    };
    page_title(ui, "Diagnostics", "Runtime logs, system details and compatibility");
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if tab_button(ui, "Diagnostic Collection", tab == DiagTab::Runtime).clicked() {
            state.page = Page::Diagnostics;
        }
        if tab_button(ui, "System Information", tab == DiagTab::SystemInfo).clicked() {
            state.page = Page::SystemInfo;
        }
        if tab_button(ui, "Incompatible Products", tab == DiagTab::Incompatible).clicked() {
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
    section_header(ui, "DIAGNOSTIC COLLECTION");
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
                RichText::new("Diagnostic status:")
                    .size(12.0)
                    .color(TEXT_SECONDARY),
            );
            if busy {
                if let Some(p) = state.diag_progress {
                    status_pill(ui, &format!("Switching {}...", if p.target { "ON" } else { "OFF" }), WARN);
                }
            } else if state.diagnostic_on {
                status_pill(ui, "Started", ACCENT_BRIGHT);
            } else {
                status_pill(ui, "Stopped", TEXT_MUTED);
            }
        });

        if let Some(prog) = state.diag_progress {
            ui.add_space(8.0);
            let frac = prog.fraction();
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width().min(520.0), 14.0),
                Sense::hover(),
            );
            let painter = ui.painter();
            painter.rect_filled(rect, CornerRadius::same(5), BG_INPUT);
            let mut filled = rect;
            filled.set_width(rect.width() * frac);
            if frac > 0.0 {
                painter.rect_filled(filled, CornerRadius::same(5), ACCENT);
            }
            painter.rect_stroke(
                rect,
                CornerRadius::same(5),
                egui::Stroke::new(1.0, BORDER_SOFT),
                egui::StrokeKind::Inside,
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "Collecting runtime diagnostics... {:.1}s remaining, then the server restarts.",
                    prog.remaining_secs()
                ))
                .size(12.0)
                .color(WARN),
            );
        }

        if state.diagnostic_on && !busy {
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Diagnostic mode is ON. Switch it OFF before saving the diagnostic information.",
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
    section_header(ui, "RUNTIME DIAGNOSTIC COLLECTION");
    soft_card(ui, |ui| {
        let steps = [
            "1. Download the DebugView.",
            "2. Check the Diagnostic Collection box.",
            "3. Reproduce the issue e.g. by connecting the Display Viewer app.",
            "4. Uncheck the Diagnostic Collection box.",
            "5. Click \"Save All Information\" button (this might take a while to finish).",
            "6. Compress/Zip the folder which contains the logs, then send it to support.",
        ];
        for s in steps {
            hint_text(ui, s);
        }
    });

    ui.add_space(10.0);
    section_header(ui, "DEBUGVIEW");
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("DebugView:")
                    .size(12.5)
                    .color(TEXT_SECONDARY),
            );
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
                    // Exact guard text from `BtnDownloadDebugView_Click`
                    // (0x06000079 @ 0x407054).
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
            if accent_button(ui, "Save All Information").clicked() {
                state.save_diagnostics();
            }
        });
        ui.add_space(6.0);
        hint_text(
            ui,
            "Saved folders use the pattern <yyyy-MM-dd-HHmmss>-spacedeskRuntimeDiagnostics and contain the summary, DebugView log and system information.",
        );
    });
}

fn system_tab(ui: &mut Ui, state: &State) {
    section_header(ui, "SYSTEM INFORMATION");
    card(ui, |ui| {
        let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "THIS-PC".to_string());
        kv_row(ui, "Application", "Display Console 1.0 (local build)");
        kv_row(
            ui,
            "Operating system",
            &format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH),
        );
        kv_row(ui, "Computer name", &host);
        kv_row(ui, "Console server", state.status_text());
        kv_row(ui, "Discovery / TCP port", &TCP_PORT.to_string());
        kv_row(
            ui,
            "Local Area Network",
            if state.lan_enabled { "ON" } else { "OFF" },
        );
        kv_row(
            ui,
            "Android USB driver",
            if state.usb_android_enabled { "ON" } else { "OFF" },
        );
        kv_row(
            ui,
            "iOS USB driver",
            if state.usb_ios_enabled { "ON" } else { "OFF" },
        );
        kv_row(
            ui,
            "Video wall mode",
            if state.videowall_enabled { "ON" } else { "OFF" },
        );
        kv_row(
            ui,
            "Diagnostic collection",
            if state.diagnostic_on { "ON" } else { "OFF" },
        );
        kv_row(ui, "Version", "1.0.0");
        kv_row(ui, "Expiry date", "2027-12-31");
    });

    ui.add_space(10.0);
    section_header(ui, "NETWORK ADAPTERS");
    card(ui, |ui| {
        if state.adapters.is_empty() {
            hint_text(ui, "No network adapters found.");
        }
        for a in &state.adapters {
            soft_card(ui, |ui| {
                ui.label(
                    RichText::new(&a.name)
                        .size(13.0)
                        .strong()
                        .color(TEXT_TITLE),
                );
                hint_text(
                    ui,
                    &format!("{} · IPv4 {} · {} Mbps · {}", a.description, a.ipv4, a.speed_mbps, a.profile),
                );
            });
            ui.add_space(4.0);
        }
    });
}

fn incompatible_flags(ui: &mut Ui) -> [bool; 7] {
    ui.data_mut(|d| *d.get_temp_mut_or_default::<[bool; 7]>(Id::new("incompat_flags")))
}

fn set_incompatible_flags(ui: &mut Ui, flags: [bool; 7]) {
    ui.data_mut(|d| d.insert_temp(Id::new("incompat_flags"), flags));
}

fn incompatible_tab(ui: &mut Ui, state: &mut State) {
    let mut flags = incompatible_flags(ui);
    section_header(ui, "INCOMPATIBLE SOFTWARE PRODUCTS");
    card(ui, |ui| {
        ui.label(
            RichText::new("If this product is enabled/installed on your machine, please disable/uninstall it.")
                .size(12.5)
                .color(TEXT_SECONDARY),
        );
        ui.add_space(8.0);

        ui.label(
            RichText::new("Incompatible Products")
                .size(13.0)
                .strong()
                .color(ACCENT),
        );
        ui.add_space(4.0);
        let overlays = [
            "Nvidia ShadowPlay / In-game Overlay / Screen Recording",
            "CH Product (Joystick and other control device drivers)",
            "Amyuni USB Mobile Monitor",
            "Samsung USB Driver for Mobile Phones",
        ];
        for (i, label) in overlays.iter().enumerate() {
            ui.checkbox(&mut flags[i], RichText::new(*label).size(12.5).color(TEXT_PRIMARY));
        }

        ui.add_space(10.0);
        ui.label(
            RichText::new("Incompatible Legacy Display Hook Drivers")
                .size(13.0)
                .strong()
                .color(ACCENT),
        );
        ui.label(
            RichText::new("If any of these products are present on your machine, please uninstall/remove then reboot.")
                .size(12.5)
                .color(TEXT_SECONDARY),
        );
        ui.add_space(4.0);
        let removable = [
            ("lci_proxykmd.sys / lci_proxywddm.sys splashtop", "splashtop", 4usize),
            ("MCTDesktopSvr.exe / mctkmd.sys / mctkmdldr.sys - MCT", "MCT", 5usize),
            ("FLxHCIv.sys Fresco Logic", "Fresco Logic", 6usize),
        ];
        for (label, short, idx) in removable {
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut flags[idx],
                    RichText::new(label)
                        .size(12.5)
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(8.0);
                ui.add_enabled_ui(flags[idx], |ui| {
                    if action_button(ui, "Uninstall").clicked() {
                        flags[idx] = false;
                        state.notice = Some(Notice::ok(format!(
                            "{} removed (simulated). Please reboot to apply the changes.",
                            short
                        )));
                    }
                });
            });
        }
        ui.add_space(8.0);
        hint_text(
            ui,
            "Status: Running — these products only conflict when active. The original console offers an uninstall helper.",
        );
    });
    set_incompatible_flags(ui, flags);
}

fn security_tab(ui: &mut Ui) {
    section_header(ui, "SECURITY SOFTWARE PRODUCTS INSTALLED");
    card(ui, |ui| {
        ui.label(
            RichText::new("Security Software Products:")
                .size(13.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(6.0);
        let sections = [
            ("Antivirus", "No Third Party Antivirus software detected!"),
            ("Firewall", "No Third Party Firewall software detected!"),
            ("AntiSpyware", "No Third Party AntiSpyware software detected!"),
        ];
        for (title, detail) in sections {
            soft_card(ui, |ui| {
                ui.label(
                    RichText::new(title)
                        .size(12.5)
                        .strong()
                        .color(ACCENT),
                );
                ui.add_space(2.0);
                ui.label(RichText::new(detail).size(12.0).color(TEXT_SECONDARY));
            });
            ui.add_space(5.0);
        }
        hint_text(
            ui,
            "If network discovery fails, make sure this console is allowed through your security software.",
        );
    });
}
