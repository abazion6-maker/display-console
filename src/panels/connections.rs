use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{Align2, Color32, CornerRadius, FontId, Id, RichText, Sense, Stroke, Ui};

enum ConnAction {
    Select(String),
    OpenAssign(String),
    Unassign(String, String),
    Delete(String, String),
    SetFilter(ConnFilter),
    DeleteAll(Vec<String>, String),
    SortToggle,
    SetMonitor(String, u32),
    RefreshMonitors,
}

pub fn ui(
    ui: &mut Ui,
    state: &mut State,
    preview: Option<(&egui::TextureHandle, u32, &str, u32, u32)>,
    preview_err: Option<&str>,
) {
    // Synchronize the live preview target on Devices & Sessions with the selected viewer.
    if let Some(sel_id) = state.selected_client.clone() {
        let sel_info = state
            .client_by_id(&sel_id)
            .map(|sel| (state.effective_connected(sel), sel.monitor_id));
        if let Some((is_conn, mon_id)) = sel_info {
            if is_conn {
                state.preview_viewer_id = Some(sel_id);
            } else if mon_id > 0 {
                state.preview_viewer_id = None;
                state.preview_monitor_id = mon_id;
            }
        }
    }

    // Delete key removes the selected client.
    if !ui.ctx().wants_keyboard_input()
        && ui.input(|i| i.key_pressed(egui::Key::Delete))
        && state.selected_client.is_some()
        && state.confirm.is_none()
    {
        if let Some(id) = state.selected_client.clone() {
            if let Some(c) = state.client_by_id(&id).cloned() {
                state.delete_clients(&[id]);
                state.notice = Some(Notice::ok(format!(
                    "Removed {} from the device list.",
                    c.description
                )));
            }
        }
    }

    page_title(
        ui,
        "Devices & Sessions",
        "Inspect live viewer telemetry, wall assignments and persistent session history",
    );

    let mut show_history =
        ui.data_mut(|d| *d.get_temp_mut_or_default::<bool>(Id::new("conn_show_history")));
    let mut action: Option<ConnAction> = None;

    ui.horizontal_wrapped(|ui| {
        if tab_button(
            ui,
            "All Devices",
            !show_history
                && state.conn_tab == ConnTab::Root
                && state.conn_filter == ConnFilter::Root,
        )
        .clicked()
        {
            show_history = false;
            state.conn_tab = ConnTab::Root;
            state.conn_filter = ConnFilter::Root;
        }
        if tab_button(
            ui,
            "Live Streams",
            !show_history && state.conn_tab == ConnTab::Active,
        )
        .clicked()
        {
            show_history = false;
            state.conn_tab = ConnTab::Active;
        }
        if tab_button(
            ui,
            "Offline",
            !show_history && state.conn_tab == ConnTab::Inactive,
        )
        .clicked()
        {
            show_history = false;
            state.conn_tab = ConnTab::Inactive;
        }
        if tab_button(
            ui,
            "LAN",
            !show_history
                && state.conn_tab == ConnTab::Root
                && state.conn_filter == ConnFilter::Lan,
        )
        .clicked()
        {
            show_history = false;
            state.conn_tab = ConnTab::Root;
            state.conn_filter = ConnFilter::Lan;
        }
        if tab_button(
            ui,
            "USB",
            !show_history
                && state.conn_tab == ConnTab::Root
                && state.conn_filter == ConnFilter::Usb,
        )
        .clicked()
        {
            show_history = false;
            state.conn_tab = ConnTab::Root;
            state.conn_filter = ConnFilter::Usb;
        }
        if tab_button(
            ui,
            &format!("Session History ({})", state.session_history.len()),
            show_history,
        )
        .clicked()
        {
            show_history = true;
        }
    });
    ui.data_mut(|d| d.insert_temp(Id::new("conn_show_history"), show_history));
    ui.add_space(8.0);

    if show_history {
        render_history(ui, state);
        return;
    }

    let visible_count = visible_list_indices(state).len();
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{} device(s) shown", visible_count))
                .size(12.0)
                .color(TEXT_SECONDARY),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if action_button(
                ui,
                if state.sort_asc {
                    "Sort A-Z"
                } else {
                    "Sort Z-A"
                },
            )
            .clicked()
            {
                action = Some(ConnAction::SortToggle);
            }
            if visible_count > 0 && action_button(ui, "Delete all").clicked() {
                let ids = visible_list_indices(state)
                    .into_iter()
                    .map(|i| state.clients[i].id.clone())
                    .collect::<Vec<_>>();
                let label = filter_label(state);
                action = Some(ConnAction::DeleteAll(ids, label));
            }
        });
    });
    ui.add_space(4.0);

    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(276.0);
            render_list(ui, state, &mut action);
        });
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.set_min_width(250.0);
            render_detail(ui, state, &mut action, preview, preview_err);
        });
    });

    if let Some(act) = action {
        apply_action(state, act);
    }
}

fn render_history(ui: &mut Ui, state: &State) {
    section_header(ui, "PERSISTED SESSION LOG");
    card(ui, |ui| {
        if state.session_history.is_empty() {
            hint_text(
                ui,
                "No completed viewer sessions recorded yet. Connect a desktop, Android, or Smart TV HKM Display Viewer and disconnect to record a session entry.",
            );
            return;
        }
        for row in &state.session_history {
            soft_card(ui, |ui| {
                ui.horizontal(|ui| {
                    dot(ui, ACCENT_BRIGHT);
                    ui.label(
                        RichText::new(&row.description)
                            .size(13.0)
                            .strong()
                            .color(TEXT_TITLE),
                    );
                    ui.label(
                        RichText::new(row.client_id.to_uppercase())
                            .size(11.0)
                            .monospace()
                            .color(TEXT_MUTED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let color = if row.reason == "Disconnected properly" {
                            ACCENT_BRIGHT
                        } else {
                            WARN
                        };
                        status_pill(ui, &row.reason, color);
                    });
                });
                ui.add_space(2.0);
                hint_text(
                    ui,
                    &format!(
                        "Started: {}  ·  Ended: {}",
                        row.connected_at,
                        row.disconnected_at.as_deref().unwrap_or("--")
                    ),
                );
            });
            ui.add_space(5.0);
        }
    });
}

fn apply_action(state: &mut State, act: ConnAction) {
    match act {
        ConnAction::Select(id) => {
            state.selected_client = Some(id);
            state.ensure_client_edit();
        }
        ConnAction::OpenAssign(id) => {
            let wall_text = state
                .client_by_id(&id)
                .and_then(|c| c.wall)
                .map(|w| w.to_string())
                .unwrap_or_else(|| state.selected_wall.unwrap_or(0).to_string());
            state.assign_dialog = Some(AssignDialog {
                client_id: id,
                wall_text,
                error: None,
            });
        }
        ConnAction::Unassign(id, name) => {
            state.unassign_client(&id);
            state.notice = Some(Notice::ok(format!(
                "Unassigned {} from its video wall.",
                name
            )));
            if state.selected_wall.is_some() {
                state.sync_wall_edit();
            }
        }
        ConnAction::Delete(id, name) => {
            state.confirm = Some(ConfirmDialog {
                kind: ConfirmKind::DeleteClient { id, name },
            });
        }
        ConnAction::SetFilter(f) => {
            state.conn_filter = f;
            state.conn_tab = ConnTab::Root;
        }
        ConnAction::DeleteAll(ids, label) => {
            state.confirm = Some(ConfirmDialog {
                kind: ConfirmKind::DeleteAll { ids, label },
            });
        }
        ConnAction::SortToggle => {
            state.sort_asc = !state.sort_asc;
        }
        ConnAction::SetMonitor(id, mid) => {
            state.set_client_monitor(&id, mid);
            state.preview_viewer_id = Some(id);
            state.preview_monitor_id = mid;
        }
        ConnAction::RefreshMonitors => {
            state.refresh_monitors();
        }
    }
}

fn filter_label(state: &State) -> String {
    match state.conn_tab {
        ConnTab::Active => "active".to_string(),
        ConnTab::Inactive => "offline".to_string(),
        ConnTab::Root => match state.conn_filter {
            ConnFilter::Root => "listed".to_string(),
            ConnFilter::Usb => "USB".to_string(),
            ConnFilter::Lan => "LAN".to_string(),
            ConnFilter::Disconnected => "disconnected".to_string(),
        },
    }
}

fn sort_indices(state: &State, mut idxs: Vec<usize>) -> Vec<usize> {
    idxs.sort_by(|&a, &b| {
        let da = state.clients[a].description.to_lowercase();
        let db = state.clients[b].description.to_lowercase();
        if state.sort_asc {
            da.cmp(&db)
        } else {
            db.cmp(&da)
        }
    });
    idxs
}

fn visible_list_indices(state: &State) -> Vec<usize> {
    let idxs: Vec<usize> = match state.conn_tab {
        ConnTab::Root => state.visible_client_indices(),
        ConnTab::Active => state
            .clients
            .iter()
            .enumerate()
            .filter(|(_, c)| state.effective_connected(c))
            .map(|(i, _)| i)
            .collect(),
        ConnTab::Inactive => state
            .clients
            .iter()
            .enumerate()
            .filter(|(_, c)| !state.effective_connected(c))
            .map(|(i, _)| i)
            .collect(),
    };
    sort_indices(state, idxs)
}

struct Group {
    title: String,
    filter: Option<ConnFilter>,
    indices: Vec<usize>,
}

fn build_groups(state: &State) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    match state.conn_tab {
        ConnTab::Root => match state.conn_filter {
            ConnFilter::Root => {
                let usb = sort_indices(
                    state,
                    state
                        .clients
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| c.connected && c.conn == ConnType::Usb)
                        .map(|(i, _)| i)
                        .collect(),
                );
                let lan = sort_indices(
                    state,
                    state
                        .clients
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| c.connected && c.conn == ConnType::Network)
                        .map(|(i, _)| i)
                        .collect(),
                );
                let disc = sort_indices(
                    state,
                    state
                        .clients
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| !c.connected)
                        .map(|(i, _)| i)
                        .collect(),
                );
                groups.push(Group {
                    title: "USB Viewers".to_string(),
                    filter: Some(ConnFilter::Usb),
                    indices: usb,
                });
                groups.push(Group {
                    title: "LAN Viewers".to_string(),
                    filter: Some(ConnFilter::Lan),
                    indices: lan,
                });
                groups.push(Group {
                    title: "Previously Connected".to_string(),
                    filter: Some(ConnFilter::Disconnected),
                    indices: disc,
                });
            }
            ConnFilter::Usb => {
                groups.push(Group {
                    title: "USB Viewers".to_string(),
                    filter: None,
                    indices: sort_indices(
                        state,
                        state
                            .clients
                            .iter()
                            .enumerate()
                            .filter(|(_, c)| c.conn == ConnType::Usb)
                            .map(|(i, _)| i)
                            .collect(),
                    ),
                });
            }
            ConnFilter::Lan => {
                groups.push(Group {
                    title: "LAN Viewers".to_string(),
                    filter: None,
                    indices: sort_indices(
                        state,
                        state
                            .clients
                            .iter()
                            .enumerate()
                            .filter(|(_, c)| c.conn == ConnType::Network)
                            .map(|(i, _)| i)
                            .collect(),
                    ),
                });
            }
            ConnFilter::Disconnected => {
                groups.push(Group {
                    title: "Previously Connected".to_string(),
                    filter: None,
                    indices: sort_indices(
                        state,
                        state
                            .clients
                            .iter()
                            .enumerate()
                            .filter(|(_, c)| !c.connected)
                            .map(|(i, _)| i)
                            .collect(),
                    ),
                });
            }
        },
        ConnTab::Active => {
            groups.push(Group {
                title: "Live Streams".to_string(),
                filter: None,
                indices: sort_indices(
                    state,
                    state
                        .clients
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| state.effective_connected(c))
                        .map(|(i, _)| i)
                        .collect(),
                ),
            });
        }
        ConnTab::Inactive => {
            groups.push(Group {
                title: "Offline Devices".to_string(),
                filter: None,
                indices: sort_indices(
                    state,
                    state
                        .clients
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| !state.effective_connected(c))
                        .map(|(i, _)| i)
                        .collect(),
                ),
            });
        }
    }
    groups
}

fn render_list(ui: &mut Ui, state: &State, action: &mut Option<ConnAction>) {
    let groups = build_groups(state);
    let mut any = false;
    for group in &groups {
        any = true;
        let header_resp = ui
            .add(
                egui::Button::new(
                    RichText::new(format!("{} ({})", group.title, group.indices.len()))
                        .size(11.5)
                        .strong()
                        .color(ACCENT_BRIGHT),
                )
                .frame(false),
            )
            .interact(Sense::click());
        if header_resp.clicked() {
            if let Some(f) = group.filter {
                *action = Some(ConnAction::SetFilter(f));
            }
        }
        if group.indices.is_empty() {
            ui.label(RichText::new("    none").size(11.0).color(TEXT_MUTED));
        }
        for &i in &group.indices {
            let c = &state.clients[i];
            client_row(ui, state, c, action);
        }
        ui.add_space(6.0);
    }
    if !any {
        ui.label(
            RichText::new("No devices.")
                .size(12.0)
                .color(TEXT_SECONDARY),
        );
    }
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn client_row(ui: &mut Ui, state: &State, c: &Client, action: &mut Option<ConnAction>) {
    let selected = state.selected_client.as_deref() == Some(c.id.as_str());
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 48.0), Sense::click());
    let connected = state.effective_connected(c);
    let bg = if selected {
        Color32::from_rgb(20, 48, 96)
    } else if resp.hovered() {
        BG_CARD_HOVER
    } else {
        BG_CARD_SOFT
    };
    let stroke = if selected {
        Stroke::new(1.2_f32, ACCENT_BRIGHT)
    } else {
        Stroke::new(1.0_f32, BORDER_SOFT)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(8), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        stroke,
        egui::StrokeKind::Inside,
    );
    painter.circle_filled(
        egui::pos2(rect.left() + 14.0, rect.top() + 17.0),
        4.0,
        if connected { ACCENT_BRIGHT } else { TEXT_MUTED },
    );
    painter.text(
        egui::pos2(rect.left() + 26.0, rect.top() + 15.0),
        Align2::LEFT_CENTER,
        truncate(&c.description.to_uppercase(), 17),
        FontId::new(13.0, egui::FontFamily::Proportional),
        TEXT_PRIMARY,
    );
    painter.text(
        egui::pos2(rect.left() + 26.0, rect.top() + 33.0),
        Align2::LEFT_CENTER,
        format!(
            "{}  ·  {}  ·  {}",
            truncate(&c.id, 8),
            c.os.label(),
            c.conn.label()
        ),
        FontId::new(10.5, egui::FontFamily::Proportional),
        TEXT_SECONDARY,
    );
    match c.wall {
        Some(w) => {
            painter.text(
                egui::pos2(rect.right() - 12.0, rect.top() + 16.0),
                Align2::RIGHT_CENTER,
                format!("WALL {}", w),
                FontId::new(10.5, egui::FontFamily::Proportional),
                ACCENT_BRIGHT,
            );
            painter.text(
                egui::pos2(rect.right() - 12.0, rect.top() + 32.0),
                Align2::RIGHT_CENTER,
                if connected { "live" } else { "offline" },
                FontId::new(10.0, egui::FontFamily::Proportional),
                if connected { ACCENT_BRIGHT } else { TEXT_MUTED },
            );
        }
        None => {
            painter.text(
                egui::pos2(rect.right() - 12.0, rect.top() + 16.0),
                Align2::RIGHT_CENTER,
                "UNASSIGNED",
                FontId::new(10.0, egui::FontFamily::Proportional),
                TEXT_MUTED,
            );
            painter.text(
                egui::pos2(rect.right() - 12.0, rect.top() + 32.0),
                Align2::RIGHT_CENTER,
                if connected { "live" } else { "offline" },
                FontId::new(10.0, egui::FontFamily::Proportional),
                if connected { ACCENT_BRIGHT } else { TEXT_MUTED },
            );
        }
    }

    if resp.clicked() {
        *action = Some(ConnAction::Select(c.id.clone()));
    }
    resp.context_menu(|ui| {
        ui.set_min_width(170.0);
        if ui.button("Assign to Video Wall").clicked() {
            *action = Some(ConnAction::OpenAssign(c.id.clone()));
            ui.close_menu();
        }
        let has_wall = c.wall.is_some();
        if ui
            .add_enabled(has_wall, egui::Button::new("Unassign"))
            .clicked()
        {
            *action = Some(ConnAction::Unassign(c.id.clone(), c.description.clone()));
            ui.close_menu();
        }
        if ui.button("Delete").clicked() {
            *action = Some(ConnAction::Delete(c.id.clone(), c.description.clone()));
            ui.close_menu();
        }
    });
}

fn render_detail(
    ui: &mut Ui,
    state: &State,
    action: &mut Option<ConnAction>,
    preview: Option<(&egui::TextureHandle, u32, &str, u32, u32)>,
    preview_err: Option<&str>,
) {
    let Some(c) = state
        .selected_client
        .as_ref()
        .and_then(|id| state.client_by_id(id))
        .cloned()
    else {
        soft_card(ui, |ui| {
            ui.label(
                RichText::new("No device selected")
                    .size(14.0)
                    .color(TEXT_SECONDARY),
            );
            hint_text(
                ui,
                "Connect a desktop, Android, or Smart TV HKM Display Viewer, then click a device on the left to inspect live stream metrics.",
            );
        });
        return;
    };

    let connected = state.effective_connected(&c);
    ui.horizontal(|ui| {
        signal_bars(ui, connected, ACCENT_BRIGHT);
        ui.label(
            RichText::new(c.description.to_uppercase())
                .size(17.0)
                .strong()
                .color(TEXT_TITLE),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if connected {
                status_pill(ui, "Streaming", ACCENT_BRIGHT);
            } else if !c.connected {
                status_pill(ui, "Disconnected", ERROR);
            } else {
                status_pill(ui, "Sharing OFF", TEXT_MUTED);
            }
        });
    });
    ui.add_space(6.0);

    ui.horizontal_wrapped(|ui| {
        if accent_button(ui, "Assign to Video Wall").clicked() {
            *action = Some(ConnAction::OpenAssign(c.id.clone()));
        }
        ui.add_enabled_ui(c.wall.is_some(), |ui| {
            if action_button(ui, "Unassign").clicked() {
                *action = Some(ConnAction::Unassign(c.id.clone(), c.description.clone()));
            }
        });
        if danger_button(ui, "Delete").clicked() {
            *action = Some(ConnAction::Delete(c.id.clone(), c.description.clone()));
        }
    });
    ui.add_space(8.0);

    section_header(ui, "CAPTURE SCREEN & PREVIEW");
    soft_card(ui, |ui| {
        let shown_mid = if c.active_monitor_id > 0 {
            c.active_monitor_id
        } else if c.monitor_id > 0 {
            c.monitor_id
        } else {
            state.default_monitor_id
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Assigned screen:")
                    .size(12.0)
                    .color(TEXT_SECONDARY),
            );
            egui::ComboBox::from_id_salt(("viewer_monitor_combo", &c.id))
                .selected_text(state.monitor_short_label(c.monitor_id))
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(c.monitor_id == 0, "Follow Console Default (Primary)")
                        .clicked()
                    {
                        *action = Some(ConnAction::SetMonitor(c.id.clone(), 0));
                    }
                    for (idx, m) in state.monitors.iter().enumerate() {
                        let tag = if m.is_primary { "Primary" } else { "Extended" };
                        let text = format!(
                            "Screen {} · {} — {} ({}x{})",
                            idx + 1,
                            tag,
                            m.name,
                            m.width,
                            m.height
                        );
                        if ui.selectable_label(c.monitor_id == m.id, text).clicked() {
                            *action = Some(ConnAction::SetMonitor(c.id.clone(), m.id));
                        }
                    }
                });
            if action_button(ui, "Refresh screens").clicked() {
                *action = Some(ConnAction::RefreshMonitors);
            }
        });
        ui.add_space(6.0);
        if connected {
            kv_row_colored(
                ui,
                "Active stream screen",
                &if !c.active_monitor_name.is_empty() {
                    format!(
                        "{} ({})",
                        state.monitor_short_label(shown_mid),
                        c.active_monitor_name
                    )
                } else {
                    state.monitor_short_label(shown_mid)
                },
                ACCENT_BRIGHT,
            );
        }
        if let Some((tex, _mid, _mname, pw, ph)) = preview {
            let max_w = (ui.available_width() - 8.0).clamp(160.0, 380.0);
            let aspect = pw as f32 / ph.max(1) as f32;
            let mut dw = max_w;
            let mut dh = dw / aspect;
            if dh > 180.0 {
                dh = 180.0;
                dw = dh * aspect;
            }
            ui.add_space(4.0);
            ui.add(
                egui::Image::from_texture(egui::load::SizedTexture::new(
                    tex.id(),
                    egui::Vec2::new(dw, dh),
                ))
                .corner_radius(6),
            );
        } else if let Some(err) = preview_err {
            hint_text(ui, &format!("Preview unavailable: {err}"));
        }
    });
    ui.add_space(8.0);

    section_header(ui, "DEVICE IDENTITY");
    soft_card(ui, |ui| {
        kv_row(ui, "Client ID", &c.id.to_uppercase());
        kv_row(ui, "Description", &c.description.to_uppercase());
        kv_row(ui, "Platform", c.os.label());
        kv_row(ui, "Transport", c.conn.label());
        kv_row(ui, "License class", c.license.label_for(c.os));
        let mode = c
            .display_mode
            .with_wall_suffix(c.wall.is_some() && state.effective_videowall_enabled());
        kv_row(ui, "Display mode", &mode);
        kv_row(ui, "Resolution", &c.resolution_text());
        let ip_host = if c.conn == ConnType::Network {
            format!("{}  ({})", c.ip, c.hostname)
        } else {
            format!("USB  ({})", c.hostname)
        };
        kv_row(ui, "Endpoint", &ip_host);
        let wall_text = match c.wall {
            Some(w) => format!("Video Wall {}", w),
            None => "Unassigned".to_string(),
        };
        kv_row(ui, "Video wall", &wall_text);
    });

    ui.add_space(8.0);
    section_header(ui, "LIVE STREAM & TIMING");
    soft_card(ui, |ui| {
        kv_row(
            ui,
            "Target ID",
            if c.target_id.is_empty() {
                "—"
            } else {
                &c.target_id
            },
        );
        kv_row(ui, "Adapter LUID", &c.adapter_luid);
        kv_row(ui, "Encoding", c.encoding.label());
        kv_row(ui, "First seen", &c.connect_date);
        kv_row(ui, "Session status", &c.connection_time_text());
        kv_row(ui, "Connected at", &c.connect_start);
        kv_row(ui, "Disconnected at", &c.connect_stop);
        kv_row(
            ui,
            "Live throughput",
            &format!(
                "{}  ·  {:.1} fps  ·  {:.1} ms RTT",
                format_bits(c.bits_per_sec),
                c.frames_per_sec,
                c.latency_ms
            ),
        );
        if c.connected {
            kv_row(ui, "Disconnect reason", "—");
        } else {
            kv_row_colored(ui, "Disconnect reason", &c.disconnect_reason, ERROR);
        }
    });

    ui.add_space(6.0);
    hint_text(
        ui,
        "Right-click a device row for quick actions, or press Delete to remove it.",
    );
}
