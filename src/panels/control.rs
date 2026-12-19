use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{
    Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, TextEdit, Ui, Vec2,
};

pub fn ui(
    ui: &mut Ui,
    state: &mut State,
    preview: Option<(&egui::TextureHandle, u32, &str, u32, u32)>,
    preview_err: Option<&str>,
) {
    page_title(
        ui,
        "Dashboard & Control",
        "HKM DISPLAY CONSOLE command center, security and timing rules",
    );

    let active = state.effective_server_running() && state.server_link_error.is_none();
    hero_card(ui, active, |ui| {
        ui.horizontal(|ui| {
            draw_beacon_emblem(ui, active, state.is_switching());
            ui.add_space(6.0);
            ui.vertical(|ui| {
                let (label, color) = if state.is_switching() {
                    ("HKM Sharing: Transitioning...", WARN)
                } else if state.server_on {
                    (state.status_text(), ACCENT_BRIGHT)
                } else {
                    ("HKM Sharing: Offline", TEXT_SECONDARY)
                };
                ui.label(RichText::new(label).size(19.0).strong().color(color));
                ui.label(
                    RichText::new(format!(
                        "{} active viewer(s)  ·  TCP {}  ·  UDP {} discovery",
                        state.connected_count(),
                        active_tcp_port(),
                        crate::protocol::DISCOVERY_PORT,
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
                ui.add_space(6.0);
                ui.label(
                    RichText::new(if state.server_toggle_on() {
                        "Sharing ON"
                    } else {
                        "Sharing OFF"
                    })
                    .size(13.0)
                    .strong()
                    .color(TEXT_PRIMARY),
                );
            });
        });

        if state.is_switching() {
            ui.add_space(8.0);
            shimmer_progress(ui, 0.6, "Synchronizing HKM sharing state...");
        }
        if let Some(msg) = &state.control_message {
            ui.add_space(6.0);
            hint_text(ui, msg);
        }
    });

    ui.add_space(10.0);
    // Live KPI Telemetry Strip
    let bps = state.total_bitrate_bps();
    let fps = state.avg_fps();
    let bitrate_val = if bps > 0 {
        format_bits(bps)
    } else {
        "Idle".to_string()
    };
    let bitrate_sub = if fps > 0.0 {
        format!("{:.1} fps avg", fps)
    } else {
        "No live frames".to_string()
    };
    let viewers_val = state.connected_count().to_string();
    let viewers_sub = format!("{} total saved", state.clients.len());
    let sec_val = if state.encryption_enabled {
        "Protected"
    } else {
        "Open LAN"
    };
    let sec_sub = if state.encryption_enabled {
        state.password.as_str()
    } else {
        "No password required"
    };
    let sec_col = if state.encryption_enabled {
        WARN
    } else {
        ACCENT_BRIGHT
    };
    let wall_val = if state.effective_videowall_enabled() {
        "Active"
    } else {
        "Standby"
    };
    let wall_sub = format!("{} wall(s) configured", state.walls.len());
    ui.columns(4, |cols| {
        metric_tile(
            &mut cols[0],
            "ACTIVE VIEWERS",
            &viewers_val,
            &viewers_sub,
            ACCENT_BRIGHT,
        );
        metric_tile(
            &mut cols[1],
            "STREAM BITRATE",
            &bitrate_val,
            &bitrate_sub,
            ACCENT,
        );
        metric_tile(&mut cols[2], "SECURITY", sec_val, sec_sub, sec_col);
        metric_tile(&mut cols[3], "VIDEO WALL", wall_val, &wall_sub, NAV_ROOT);
    });

    ui.add_space(12.0);
    section_header(ui, "LIVE SCREEN & VIEWER PREVIEW");
    card(ui, |ui| {
        let monitors = state.monitors.clone();
        let active_mid = state.effective_preview_monitor_id();
        let mut pick_default: Option<u32> = None;
        let mut pick_viewer: Option<(String, u32)> = None;
        let mut clear_viewer_preview = false;
        let mut do_refresh = false;

        ui.columns(2, |cols| {
            // Left: live screen preview image + overlay caption
            cols[0].vertical(|ui| {
                let target_w = ui.available_width().max(200.0);
                let frame_h = (target_w * 0.56).clamp(140.0, 230.0);
                egui::Frame::NONE
                    .fill(BG_INPUT)
                    .stroke(Stroke::new(1.0_f32, BORDER_SOFT))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_min_size(Vec2::new(target_w - 14.0, frame_h));
                        if let Some((tex, mid, mname, pw, ph)) = preview {
                            let avail_w = (ui.available_width() - 2.0).max(80.0);
                            let aspect = pw as f32 / ph.max(1) as f32;
                            let mut dw = avail_w;
                            let mut dh = dw / aspect;
                            if dh > frame_h - 28.0 {
                                dh = (frame_h - 28.0).max(80.0);
                                dw = dh * aspect;
                            }
                            ui.vertical_centered(|ui| {
                                ui.add(
                                    egui::Image::from_texture(egui::load::SizedTexture::new(
                                        tex.id(),
                                        Vec2::new(dw, dh),
                                    ))
                                    .corner_radius(6),
                                );
                            });
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                pulse_dot(ui, ACCENT_BRIGHT, true);
                                ui.label(
                                    RichText::new(format!(
                                        "{}  ·  {}x{}",
                                        state.monitor_short_label(mid),
                                        monitors
                                            .iter()
                                            .find(|m| m.id == mid)
                                            .map(|m| m.width)
                                            .unwrap_or(pw),
                                        monitors
                                            .iter()
                                            .find(|m| m.id == mid)
                                            .map(|m| m.height)
                                            .unwrap_or(ph),
                                    ))
                                    .size(11.0)
                                    .color(TEXT_TITLE),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(RichText::new(mname).size(10.0).color(TEXT_MUTED));
                                    },
                                );
                            });
                        } else if let Some(err) = preview_err {
                            ui.centered_and_justified(|ui| {
                                ui.label(
                                    RichText::new(format!("Preview unavailable: {err}"))
                                        .size(11.5)
                                        .color(WARN),
                                );
                            });
                        } else {
                            ui.centered_and_justified(|ui| {
                                ui.label(
                                    RichText::new("Capturing screen preview...")
                                        .size(12.0)
                                        .color(TEXT_MUTED),
                                );
                            });
                        }
                    });
            });

            // Right: monitor selector + connected viewers mapped to screens
            cols[1].vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("HOST MONITORS")
                            .size(10.5)
                            .strong()
                            .color(TEXT_MUTED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if action_button(ui, "Refresh").clicked() {
                            do_refresh = true;
                        }
                    });
                });
                ui.add_space(2.0);
                if monitors.is_empty() {
                    hint_text(ui, "No monitors reported. Click Refresh.");
                } else {
                    ui.horizontal_wrapped(|ui| {
                        for (idx, m) in monitors.iter().enumerate() {
                            let is_def = if state.default_monitor_id == 0 {
                                m.is_primary
                            } else {
                                state.default_monitor_id == m.id
                            };
                            let tag = if m.is_primary { "Primary" } else { "Ext" };
                            let label = format!("{} · {} ({}x{})", idx + 1, tag, m.width, m.height);
                            if tab_button(ui, &label, is_def).clicked() {
                                pick_default = Some(m.id);
                            }
                        }
                    });
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("CONNECTED VIEWERS")
                            .size(10.5)
                            .strong()
                            .color(TEXT_MUTED),
                    );
                    if state.preview_viewer_id.is_some() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if action_button(ui, "Show default").clicked() {
                                clear_viewer_preview = true;
                            }
                        });
                    }
                });
                let connected: Vec<&Client> = state
                    .clients
                    .iter()
                    .filter(|c| state.effective_connected(c))
                    .collect();
                if connected.is_empty() {
                    soft_card(ui, |ui| {
                        ui.label(
                            RichText::new(format!(
                                "No viewers connected · previewing {}",
                                state.monitor_short_label(active_mid)
                            ))
                            .size(11.5)
                            .color(TEXT_SECONDARY),
                        );
                    });
                } else {
                    for c in connected {
                        let shown_mid = if c.active_monitor_id > 0 {
                            c.active_monitor_id
                        } else if c.monitor_id > 0 {
                            c.monitor_id
                        } else {
                            state.default_monitor_id
                        };
                        let selected = state.preview_viewer_id.as_deref() == Some(c.id.as_str());
                        let border = if selected { ACCENT_BRIGHT } else { BORDER_SOFT };
                        let fill = if selected {
                            BG_CARD_HOVER
                        } else {
                            BG_CARD_SOFT
                        };
                        let resp = egui::Frame::NONE
                            .fill(fill)
                            .stroke(Stroke::new(1.0_f32, border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.set_min_width((ui.available_width() - 2.0).max(0.0));
                                ui.horizontal(|ui| {
                                    pulse_dot(ui, ACCENT_BRIGHT, true);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(format!("{}  ({})", c.description, c.ip))
                                                .size(12.0)
                                                .strong()
                                                .color(TEXT_PRIMARY),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "Streaming {}  ·  {:.1} fps",
                                                state.monitor_short_label(shown_mid),
                                                c.frames_per_sec
                                            ))
                                            .size(10.5)
                                            .color(ACCENT_BRIGHT),
                                        );
                                    });
                                });
                            })
                            .response
                            .interact(Sense::click());
                        if resp.clicked() {
                            pick_viewer = Some((c.id.clone(), shown_mid));
                        }
                        ui.add_space(3.0);
                    }
                }
            });
        });

        if do_refresh {
            state.refresh_monitors();
        }
        if let Some(mid) = pick_default {
            state.set_default_monitor(mid);
        }
        if let Some((cid, mid)) = pick_viewer {
            state.preview_viewer_id = Some(cid);
            state.preview_monitor_id = mid;
        }
        if clear_viewer_preview {
            state.preview_viewer_id = None;
            state.preview_monitor_id = state.default_monitor_id;
        }
    });

    ui.add_space(12.0);
    section_header(ui, "VIEWER PAIRING");
    card(ui, |ui| {
        let host = crate::backend::hostname();
        let ip = crate::backend::primary_ipv4();
        let port = active_tcp_port();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{host}  ·  {ip}:{port}"))
                    .size(14.5)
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
            format!("Access code: {}", state.password)
        } else {
            "Access code: not required while protection is OFF".to_string()
        };
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "Launch HKM Display Viewer on desktop, Android, or Smart TV, scan for {host} or type {ip}, then connect. {pw}."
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
                    "Viewer listener unavailable: port {port} is already bound by another application."
                ),
            );
            ui.add_space(4.0);
        }
        ui.horizontal_wrapped(|ui| {
            if accent_button(ui, "Open pairing guide").clicked() {
                state.page = Page::ConnectViewer;
            }
            if action_button(ui, "Launch HKM Display Viewer").clicked() {
                super::connect::open_viewer_app(state);
            }
            if action_button(ui, "Copy pairing info").clicked() {
                ui.ctx()
                    .copy_text(super::connect::connection_details_text(state));
                state.notice = Some(Notice::ok("Connection details copied to the clipboard."));
            }
        });
    });

    ui.add_space(12.0);
    section_header(ui, "VIDEO LATENCY & LIVE AUDIO");
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Latency profile:")
                    .size(12.5)
                    .color(TEXT_SECONDARY),
            );
            for p in crate::protocol::LatencyProfile::all() {
                let sel = state.latency_profile == p;
                if tab_button(ui, p.label(), sel).clicked() {
                    state.latency_profile = p;
                    state.control_message = Some(format!(
                        "Stream profile switched to {} (binary zero-Base64 mode).",
                        p.short_label()
                    ));
                }
            }
        });
        ui.add_space(6.0);
        let mut audio_on = state.audio_enabled;
        let audio_trailing = if !audio_on {
            "OFF"
        } else if state.audio_capturing {
            "Streaming 48 kHz UDP"
        } else {
            "ON (waiting for viewer)"
        };
        if toggle_row(
            ui,
            "Stream live PC system audio (WASAPI loopback -> UDP 48 kHz)",
            &mut audio_on,
            audio_trailing,
        ) {
            state.audio_enabled = audio_on;
            state.control_message = Some(format!(
                "Live system audio streaming {}.",
                if audio_on { "enabled" } else { "disabled" }
            ));
        }
        hint_text(
            ui,
            "Modern desktop & Android/TV viewers auto-negotiate binary JPEG frames (no Base64/JSON overhead) and 5 ms UDP PCM audio packets.",
        );
    });

    ui.add_space(12.0);
    section_header(ui, "STARTUP, SECURITY & TIMERS");
    card(ui, |ui| {
        let server_ready = state.server_on && !state.is_switching();
        ui.add_enabled_ui(server_ready, |ui| {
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
                "Access code protection (channel-bound SHA-256)",
                &mut enc,
                enc_trailing,
            ) {
                state.set_encryption(enc);
            }

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Access code")
                        .size(12.5)
                        .color(TEXT_SECONDARY),
                );
                ui.add_space(6.0);
                ui.add(
                    TextEdit::singleline(&mut state.password)
                        .desired_width(110.0)
                        .font(egui::TextStyle::Monospace)
                        .char_limit(16)
                        .interactive(false),
                );
                if action_button(ui, "Generate new").clicked() {
                    state.generate_password();
                }
            });
        });
        if !server_ready {
            hint_text(
                ui,
                "Switch sharing ON to edit startup, access-code and timeout settings.",
            );
        }
        hint_text(
            ui,
            "16 uppercase hex characters (0-9, A-F). Switching password protection restarts the listener briefly.",
        );
        ok_text(
            ui,
            "Transport encryption is ON: video, audio, and control traffic use ephemeral ECDH P-256 + HKDF-SHA256 + AES-256-GCM. Compare the 6-char SAS code on the viewer to verify no MITM.",
        );

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);

        ui.label(
            RichText::new("DISCONNECT & TIMEOUT RULES")
                .size(12.0)
                .strong()
                .color(ACCENT_BRIGHT),
        );
        hint_text(
            ui,
            "Press Enter to apply. Use -1 for infinite delay; invalid inputs restore the saved value.",
        );
        ui.add_space(4.0);

        ui.add_enabled_ui(server_ready, |ui| {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [175.0, 20.0],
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
                    RichText::new(format!("Saved: {}", delay_label(state.loss_delay_ms)))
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
                    [175.0, 20.0],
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
                    RichText::new(format!("Saved: {}", seconds_label(state.close_delay_s)))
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
    });

    ui.add_space(12.0);
    section_header(ui, "VIRTUAL DISPLAY DRIVER (EXTENDED SCREEN)");
    card(ui, |ui| {
        let installed = state.vdd_status.installed;
        let package_present = state.vdd_status.package_present;
        let cur_mc = state.vdd_status.monitor_count;
        ui.horizontal_wrapped(|ui| {
            if installed {
                status_pill(
                    ui,
                    &format!("Installed · {} virtual screen(s)", cur_mc),
                    ACCENT_BRIGHT,
                );
            } else if package_present {
                status_pill(ui, "Package ready · not installed", WARN);
            } else {
                status_pill(ui, "Driver package not found", TEXT_MUTED);
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new("Virtual monitors:")
                    .size(12.0)
                    .color(TEXT_SECONDARY),
            );
            for count in 1..=4u32 {
                if tab_button(ui, &count.to_string(), state.vdd_monitor_count == count).clicked() {
                    state.vdd_monitor_count = count;
                }
            }
            ui.add_space(8.0);
            let presets = ["1280x720", "1600x900", "1920x1080", "2560x1440"];
            egui::ComboBox::from_id_salt("vdd_res_preset")
                .selected_text(presets[state.vdd_preset_idx.min(presets.len() - 1)])
                .show_ui(ui, |ui| {
                    for (idx, label) in presets.iter().enumerate() {
                        if ui
                            .selectable_label(state.vdd_preset_idx == idx, *label)
                            .clicked()
                        {
                            state.vdd_preset_idx = idx;
                        }
                    }
                });
        });
        ui.add_space(8.0);
        let (pw, ph, hz) = State::vdd_preset_dims(state.vdd_preset_idx);
        let mc = state.vdd_monitor_count;
        ui.horizontal_wrapped(|ui| {
            let primary_label = if installed {
                "Apply & restart virtual screen"
            } else {
                "Install virtual display driver"
            };
            if ui
                .add_enabled(
                    package_present,
                    egui::Button::new(
                        RichText::new(primary_label)
                            .size(12.5)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(ACCENT)
                    .stroke(Stroke::new(1.0_f32, ACCENT_BRIGHT))
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(0.0, 30.0)),
                )
                .clicked()
            {
                let mut args = vec![
                    "-MonitorCount".to_string(),
                    mc.to_string(),
                    "-Width".to_string(),
                    pw.to_string(),
                    "-Height".to_string(),
                    ph.to_string(),
                    "-Refresh".to_string(),
                    hz.to_string(),
                ];
                if installed {
                    args.push("-ConfigureOnly".to_string());
                }
                match crate::backend::launch_virtual_display_script("install_driver.ps1", &args) {
                    Ok(()) => {
                        state.notice = Some(Notice::ok(
                            "Launched elevated virtual display installer. Approve UAC, then click Refresh above.",
                        ));
                    }
                    Err(e) => {
                        state.notice = Some(Notice::error(e));
                    }
                }
            }
            if installed && danger_button(ui, "Uninstall driver").clicked() {
                match crate::backend::launch_virtual_display_script("uninstall_driver.ps1", &[]) {
                    Ok(()) => {
                        state.notice = Some(Notice::ok(
                            "Launched elevated virtual display uninstaller.",
                        ));
                    }
                    Err(e) => {
                        state.notice = Some(Notice::error(e));
                    }
                }
            }
            if action_button(ui, "Refresh status").clicked() {
                state.refresh_vdd_status();
                state.refresh_monitors();
            }
        });
        ui.add_space(6.0);
        hint_text(
            ui,
            "Creates native Windows extended monitors (UMDF 2 / IddCx 1.4). Development builds are test-signed and require Windows Test Signing mode (bcdedit /set testsigning on + reboot).",
        );
    });

    ui.add_space(12.0);
    section_header(ui, "CONFIGURATION & MAINTENANCE");
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if action_button(ui, "Clear console settings").clicked() {
                state.confirm = Some(ConfirmDialog {
                    kind: ConfirmKind::ClearSettings,
                });
            }
            if action_button(ui, "Clear display wall layout").clicked() {
                state.confirm = Some(ConfirmDialog {
                    kind: ConfirmKind::ClearDisplaySettings,
                });
            }
            if action_button(ui, "Export JSON snapshot").clicked() {
                state.export_settings();
            }
        });
        ui.add_space(6.0);
        hint_text(
            ui,
            "Settings, wall layouts, and viewer history are persisted locally in SQLite without altering system registry keys.",
        );
    });
}

fn draw_beacon_emblem(ui: &mut Ui, active: bool, switching: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(48.0, 48.0), Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let t = ui.input(|i| i.time) as f32;

    if active || switching {
        let base_c = if switching { WARN } else { ACCENT_BRIGHT };
        for ring in 0..2 {
            let phase = (t * 0.9 + ring as f32 * 0.5).fract();
            let rad = 18.0 + phase * 10.0;
            let alpha = ((1.0 - phase) * 110.0) as u8;
            p.circle_stroke(
                c,
                rad,
                Stroke::new(
                    1.4_f32,
                    Color32::from_rgba_unmultiplied(base_c.r(), base_c.g(), base_c.b(), alpha),
                ),
            );
        }
    }

    p.rect_filled(
        Rect::from_center_size(c, Vec2::new(40.0, 40.0)),
        CornerRadius::same(11),
        if active {
            Color32::from_rgb(20, 56, 128)
        } else {
            BG_CARD_SOFT
        },
    );
    p.rect_stroke(
        Rect::from_center_size(c, Vec2::new(40.0, 40.0)),
        CornerRadius::same(11),
        Stroke::new(
            1.2_f32,
            if switching {
                WARN
            } else if active {
                ACCENT_BRIGHT
            } else {
                BORDER_SOFT
            },
        ),
        egui::StrokeKind::Inside,
    );
    p.text(
        c,
        Align2::CENTER_CENTER,
        "HKM",
        FontId::new(12.0, egui::FontFamily::Monospace),
        Color32::WHITE,
    );
}
