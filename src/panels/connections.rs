use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{Align2, Color32, CornerRadius, FontId, RichText, Sense, Stroke, Ui};
use std::cmp::Ordering;

enum ConnAction {
    Select(String),
    OpenAssign(String),
    Unassign(String, String),
    Delete(String, String),
    SetFilter(ConnFilter),
    DeleteAll(Vec<String>, String),
    SortToggle,
}

pub fn ui(ui: &mut Ui, state: &mut State) {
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

    page_title(ui, "Connections", "Attached devices, live sessions and history");
    ui.add_space(6.0);

    let mut action: Option<ConnAction> = None;
    ui.horizontal(|ui| {
        if tab_button(ui, "Root Connections", state.conn_tab == ConnTab::Root).clicked() {
            state.conn_tab = ConnTab::Root;
        }
        if tab_button(ui, "Connections active", state.conn_tab == ConnTab::Active).clicked() {
            state.conn_tab = ConnTab::Active;
        }
        if tab_button(ui, "Connections inactive", state.conn_tab == ConnTab::Inactive).clicked() {
            state.conn_tab = ConnTab::Inactive;
        }
    });
    ui.add_space(6.0);

    let visible_count = visible_list_indices(state).len();
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{} device(s) shown", visible_count))
                .size(12.0)
                .color(TEXT_SECONDARY),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if action_button(ui, if state.sort_asc { "Sort A-Z" } else { "Sort Z-A" }).clicked() {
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
            ui.set_width(272.0);
            render_list(ui, state, &mut action);
        });
        ui.add_space(2.0);
        ui.separator();
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.set_min_width(250.0);
            render_detail(ui, state, &mut action);
        });
    });

    if let Some(act) = action {
        apply_action(state, act);
    }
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
            if let Some(w) = state.selected_wall {
                state.sync_wall_edit();
                let _ = w;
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
    }
}

fn filter_label(state: &State) -> String {
    match state.conn_tab {
        ConnTab::Active => "active".to_string(),
        ConnTab::Inactive => "inactive".to_string(),
        ConnTab::Root => match state.conn_filter {
            ConnFilter::Root => "listed".to_string(),
            ConnFilter::Usb => "USB".to_string(),
            ConnFilter::Lan => "Local Area Network".to_string(),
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
                    title: "USB".to_string(),
                    filter: Some(ConnFilter::Usb),
                    indices: usb,
                });
                groups.push(Group {
                    title: "Local Area Network".to_string(),
                    filter: Some(ConnFilter::Lan),
                    indices: lan,
                });
                groups.push(Group {
                    title: "Disconnected (previous)".to_string(),
                    filter: Some(ConnFilter::Disconnected),
                    indices: disc,
                });
            }
            ConnFilter::Usb => {
                groups.push(Group {
                    title: "USB".to_string(),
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
                    title: "Local Area Network".to_string(),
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
                    title: "Disconnected (previous)".to_string(),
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
                title: "Connections active".to_string(),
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
                title: "Connections inactive".to_string(),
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
                    RichText::new(format!("{}  ({})", group.title, group.indices.len()))
                        .size(11.5)
                        .strong()
                        .color(ACCENT),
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
            ui.label(
                RichText::new("    none")
                    .size(11.0)
                    .color(TEXT_MUTED),
            );
        }
        for &i in &group.indices {
            let c = &state.clients[i];
            client_row(ui, state, c, action);
        }
        ui.add_space(4.0);
    }
    if !any {
        ui.label(RichText::new("No devices.").size(12.0).color(TEXT_SECONDARY));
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
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 46.0), Sense::click());
    let connected = state.effective_connected(c);
    let bg = if selected {
        Color32::from_rgb(22, 88, 36)
    } else if resp.hovered() {
        BG_CARD_HOVER
    } else {
        BG_CARD_SOFT
    };
    let stroke = if selected {
        Stroke::new(1.0, ACCENT)
    } else {
        Stroke::new(1.0, BORDER_SOFT)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(7), bg);
    painter.rect_stroke(rect, CornerRadius::same(7), stroke, egui::StrokeKind::Inside);
    painter.circle_filled(
        egui::pos2(rect.left() + 14.0, rect.top() + 17.0),
        4.0,
        if connected { ACCENT_BRIGHT } else { TEXT_MUTED },
    );
    painter.text(
        egui::pos2(rect.left() + 26.0, rect.top() + 14.0),
        Align2::LEFT_CENTER,
        truncate(&c.description.to_uppercase(), 17),
        FontId::new(13.0, egui::FontFamily::Proportional),
        TEXT_PRIMARY,
    );
    painter.text(
        egui::pos2(rect.left() + 26.0, rect.top() + 31.0),
        Align2::LEFT_CENTER,
        format!(
            "{}  ·  {}  ·  {}",
            c.id,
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
                egui::pos2(rect.right() - 12.0, rect.top() + 31.0),
                Align2::RIGHT_CENTER,
                if connected { "online" } else { "offline" },
                FontId::new(10.0, egui::FontFamily::Proportional),
                if connected { ACCENT } else { TEXT_MUTED },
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
                egui::pos2(rect.right() - 12.0, rect.top() + 31.0),
                Align2::RIGHT_CENTER,
                if connected { "online" } else { "offline" },
                FontId::new(10.0, egui::FontFamily::Proportional),
                if connected { ACCENT } else { TEXT_MUTED },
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

fn render_detail(ui: &mut Ui, state: &State, action: &mut Option<ConnAction>) {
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
            hint_text(ui, "Pick a device from the list to inspect it.");
        });
        return;
    };

    let connected = state.effective_connected(&c);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(c.description.to_uppercase())
                .size(17.0)
                .strong()
                .color(TEXT_TITLE),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if connected {
                status_pill(ui, "Connected", ACCENT_BRIGHT);
            } else if !c.connected {
                status_pill(ui, "Disconnected", ERROR);
            } else {
                status_pill(ui, "Server OFF", TEXT_MUTED);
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

    section_header(ui, "DEVICE");
    soft_card(ui, |ui| {
        kv_row(ui, "Client ID", &c.id.to_uppercase());
        kv_row(ui, "Description", &c.description.to_uppercase());
        kv_row(ui, "Client type", c.os.label());
        kv_row(ui, "Connection type", c.conn.label());
        kv_row(ui, "License type", c.license.label_for(c.os));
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
        kv_row(ui, "IP / hostname", &ip_host);
        let wall_text = match c.wall {
            Some(w) => format!("Video Wall {}", w),
            None => "Unassigned".to_string(),
        };
        kv_row(ui, "Video wall", &wall_text);
    });

    ui.add_space(8.0);
    section_header(ui, "SESSION & STREAM");
    soft_card(ui, |ui| {
        kv_row(ui, "Target ID", &c.target_id);
        kv_row(ui, "Adapter LUID", &c.adapter_luid);
        kv_row(ui, "Encoding type", c.encoding.label());
        kv_row(ui, "Connection date", &c.connect_date);
        kv_row(ui, "Connection time", &c.connection_time_text());
        kv_row(ui, "Connection start", &c.connect_start);
        kv_row(ui, "Connection stop", &c.connect_stop);
        kv_row(
            ui,
            "Statistics",
            &format!(
                "{}  ·  {:.1} fps  ·  {:.1} ms latency",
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
        "Right-click a device for Assign, Unassign and Delete. The Delete key removes the selected device.",
    );
}
