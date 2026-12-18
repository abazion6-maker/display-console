use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{
    Align2, Color32, CornerRadius, FontId, Id, Key, Pos2, Rect, RichText, Sense, Slider, Stroke,
    TextEdit, Ui, Vec2,
};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum VwTab {
    #[default]
    Main,
    Arrangement,
    Devices,
    Unassigned,
}

fn current_tab(ui: &mut Ui) -> VwTab {
    ui.data_mut(|d| *d.get_temp_mut_or_default::<VwTab>(Id::new("vw_tab")))
}

fn set_tab(ui: &mut Ui, tab: VwTab) {
    ui.data_mut(|d| d.insert_temp(Id::new("vw_tab"), tab));
}

pub fn ui(ui: &mut Ui, state: &mut State) {
    page_title(
        ui,
        "Video Wall Studio",
        "Arrange multiple displays into a unified HKM wall canvas",
    );

    card(ui, |ui| {
        let server_ready = state.server_on && !state.is_switching();
        let busy = state.switch_progress.is_some();
        let mut on = state.videowall_enabled;
        let trailing = if on { "ON" } else { "OFF" };
        ui.add_enabled_ui(server_ready && !busy, |ui| {
            if toggle_row(ui, "Video Wall Mode", &mut on, trailing) {
                state.request_wall_toggle();
            }
        });
        if let Some(prog) = state.switch_progress {
            if prog.kind == SwitchKind::VideoWall {
                ui.add_space(8.0);
                shimmer_progress(
                    ui,
                    prog.fraction(),
                    &format!(
                        "Applying Video Wall Mode... {:.1}s remaining, then refreshing listener.",
                        prog.remaining_secs()
                    ),
                );
            }
        } else if !server_ready {
            ui.add_space(4.0);
            hint_text(
                ui,
                "Switch sharing ON in Dashboard & Control to toggle Video Wall Mode.",
            );
        }
        ui.add_space(4.0);
        hint_text(
            ui,
            "Combine assigned viewers into one tiled virtual desktop canvas. Turn OFF to pause wall tiling while keeping connections active.",
        );
    });

    ui.add_space(10.0);
    // Wall selector bar (replaces tree navigation)
    let wall_ids: Vec<u32> = state.walls.keys().copied().collect();
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new("ACTIVE WALL:")
                .size(11.0)
                .strong()
                .color(TEXT_MUTED),
        );
        for idx in wall_ids {
            let selected = state.selected_wall == Some(idx);
            let assigned_n = state.wall_clients_sorted(idx).len();
            let label = if assigned_n > 0 {
                format!("Wall {idx} ({assigned_n})")
            } else {
                format!("Wall {idx}")
            };
            if tab_button(ui, &label, selected).clicked() {
                state.selected_wall = Some(idx);
                state.ensure_wall_edit();
            }
        }
        if action_button(ui, "+ Add Wall").clicked() {
            let next_idx = state
                .walls
                .keys()
                .next_back()
                .map(|k| k + 1)
                .unwrap_or(0)
                .min(WALL_INDEX_MAX);
            state
                .walls
                .entry(next_idx)
                .or_insert_with(|| Wall::new(next_idx));
            state.selected_wall = Some(next_idx);
            state.ensure_wall_edit();
        }
    });

    ui.add_space(8.0);
    let mut tab = current_tab(ui);
    ui.horizontal_wrapped(|ui| {
        if tab_button(ui, "Wall Overview", tab == VwTab::Main).clicked() {
            tab = VwTab::Main;
        }
        if tab_button(ui, "Blueprint Preview", tab == VwTab::Arrangement).clicked() {
            tab = VwTab::Arrangement;
        }
        if tab_button(ui, "Display Calibration", tab == VwTab::Devices).clicked() {
            tab = VwTab::Devices;
        }
        if tab_button(ui, "Unassigned Devices", tab == VwTab::Unassigned).clicked() {
            tab = VwTab::Unassigned;
        }
    });
    set_tab(ui, tab);
    ui.add_space(10.0);

    if tab != VwTab::Unassigned && state.selected_wall.is_none() {
        section_header(ui, "NO VIDEO WALL SELECTED");
        card(ui, |ui| {
            ui.label(
                RichText::new("Select a wall above or add a new wall.")
                    .size(13.0)
                    .color(TEXT_SECONDARY),
            );
            ui.add_space(6.0);
            if accent_button(ui, "Show Unassigned Devices").clicked() {
                set_tab(ui, VwTab::Unassigned);
            }
        });
        return;
    }

    match tab {
        VwTab::Main => main_tab(ui, state),
        VwTab::Arrangement => arrangement_tab(ui, state),
        VwTab::Devices => devices_tab(ui, state),
        VwTab::Unassigned => unassigned_tab(ui, state),
    }
}

fn main_tab(ui: &mut Ui, state: &mut State) {
    let Some(idx) = state.selected_wall else {
        return;
    };
    let Some(wall) = state.walls.get(&idx).cloned() else {
        return;
    };
    state.ensure_wall_edit();

    section_header(ui, &format!("VIDEO WALL {}", idx));
    card(ui, |ui| {
        let connected = state.wall_status_connected(idx);
        ui.horizontal(|ui| {
            pulse_dot(
                ui,
                if connected && state.videowall_enabled {
                    ACCENT_BRIGHT
                } else {
                    TEXT_MUTED
                },
                connected && state.videowall_enabled,
            );
            ui.label(
                RichText::new(format!("Video Wall {}", idx))
                    .size(17.0)
                    .strong()
                    .color(TEXT_TITLE),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if connected && state.videowall_enabled {
                    status_pill(ui, "Connected", ACCENT_BRIGHT);
                } else if connected {
                    status_pill(ui, "Wall Mode Standby", TEXT_MUTED);
                } else {
                    status_pill(ui, "Disconnected", TEXT_MUTED);
                }
            });
        });
        ui.add_space(6.0);

        let assigned = state.wall_clients_sorted(idx);
        let target_id = assigned
            .first()
            .map(|&i| state.clients[i].target_id.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "—".to_string());
        let luid = assigned
            .first()
            .map(|&i| state.clients[i].adapter_luid.clone())
            .unwrap_or_else(|| "—".to_string());
        kv_row(
            ui,
            "Wall status",
            if connected { "Connected" } else { "Disconnected" },
        );
        kv_row(ui, "Target ID", &target_id);
        kv_row(ui, "Adapter LUID", &luid);
        kv_row(ui, "Assigned displays", &assigned.len().to_string());
    });

    ui.add_space(10.0);
    section_header(ui, "CANVAS DIMENSIONS & REFRESH");
    card(ui, |ui| {
        let mut apply_w = false;
        let mut apply_h = false;
        let mut new_fps: Option<u32> = None;
        if let Some(edit) = state.wall_edit.as_mut() {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [120.0, 20.0],
                    egui::Label::new(RichText::new("Wall width").size(12.5).color(TEXT_PRIMARY)),
                );
                let rw = ui.add(
                    TextEdit::singleline(&mut edit.width)
                        .desired_width(86.0)
                        .font(egui::TextStyle::Monospace),
                );
                if rw.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    apply_w = true;
                }
                ui.label(RichText::new("px").size(12.0).color(TEXT_SECONDARY));
            });
            if let Some(h) = &edit.width_hint {
                error_text(ui, h);
            }
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.add_sized(
                    [120.0, 20.0],
                    egui::Label::new(RichText::new("Wall height").size(12.5).color(TEXT_PRIMARY)),
                );
                let rh = ui.add(
                    TextEdit::singleline(&mut edit.height)
                        .desired_width(86.0)
                        .font(egui::TextStyle::Monospace),
                );
                if rh.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    apply_h = true;
                }
                ui.label(RichText::new("px").size(12.0).color(TEXT_SECONDARY));
            });
            if let Some(h) = &edit.height_hint {
                error_text(ui, h);
            }
        }
        if apply_w {
            state.apply_wall_width();
            if let Some(w) = state.walls.get(&idx) {
                let w_text = w.width.to_string();
                let h_text = w.height.to_string();
                if let Some(e) = state.wall_edit.as_mut() {
                    e.width = w_text;
                    e.height = h_text;
                }
            }
        }
        if apply_h {
            state.apply_wall_height();
            if let Some(w) = state.walls.get(&idx) {
                let w_text = w.width.to_string();
                let h_text = w.height.to_string();
                if let Some(e) = state.wall_edit.as_mut() {
                    e.width = w_text;
                    e.height = h_text;
                }
            }
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_sized(
                [120.0, 20.0],
                egui::Label::new(RichText::new("Framerate").size(12.5).color(TEXT_PRIMARY)),
            );
            for &opt in &WALL_FPS_OPTIONS {
                let selected = if opt == 60 {
                    wall.fps == 60
                } else {
                    wall.fps != 60
                };
                if tab_button(ui, &format!("{} fps", opt), selected).clicked() {
                    new_fps = Some(if opt == 60 { 60 } else { 30 });
                }
            }
        });
        if let Some(fps) = new_fps {
            state.set_wall_fps(idx, fps);
        }

        ui.add_space(6.0);
        hint_text(
            ui,
            &format!(
                "Default canvas is {} x {} px. Press Enter in a size box to apply and re-tile assigned displays.",
                DEFAULT_WALL_WIDTH, DEFAULT_WALL_HEIGHT
            ),
        );
        ui.add_space(6.0);
        if action_button(ui, "Open Blueprint Preview").clicked() {
            set_tab(ui, VwTab::Arrangement);
        }
    });

    ui.add_space(10.0);
    section_header(ui, "ASSIGNED DISPLAYS");
    let assigned = state.wall_clients_sorted(idx);
    card(ui, |ui| {
        if assigned.is_empty() {
            hint_text(ui, "No devices are assigned to this video wall yet.");
            ui.add_space(4.0);
            if action_button(ui, "Assign a device").clicked() {
                set_tab(ui, VwTab::Unassigned);
            }
        } else {
            for &ci in &assigned {
                let c = &state.clients[ci];
                let connected = state.effective_connected(c);
                ui.horizontal(|ui| {
                    dot(
                        ui,
                        if connected { ACCENT_BRIGHT } else { TEXT_MUTED },
                    );
                    ui.label(
                        RichText::new(format!("{}  ({})", c.description, c.id.to_uppercase()))
                            .size(12.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new(format!(
                            "x={} y={} · {} x {} · rot {}°",
                            format_num(c.x),
                            format_num(c.y),
                            c.disp_w,
                            c.disp_h,
                            format_num(c.rotation)
                        ))
                        .size(11.5)
                        .color(TEXT_SECONDARY),
                    );
                });
            }
        }
    });
}

fn arrangement_tab(ui: &mut Ui, state: &mut State) {
    let Some(idx) = state.selected_wall else {
        return;
    };
    let Some(wall) = state.walls.get(&idx).cloned() else {
        return;
    };

    section_header(ui, &format!("BLUEPRINT PREVIEW  ·  WALL {}", idx));
    card(ui, |ui| {
        let avail_w = ui.available_width().clamp(420.0, 620.0);
        let (canvas, _) = ui.allocate_exact_size(Vec2::new(avail_w, 276.0), Sense::hover());
        let painter = ui.painter().with_clip_rect(canvas);
        painter.rect_filled(canvas, CornerRadius::same(10), BG_INPUT);

        // Subtle blueprint grid lines inside canvas
        let step = 24.0;
        let grid_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(37, 99, 235, 24));
        let mut gx = canvas.left() + step;
        while gx < canvas.right() {
            painter.line_segment(
                [Pos2::new(gx, canvas.top()), Pos2::new(gx, canvas.bottom())],
                grid_stroke,
            );
            gx += step;
        }
        let mut gy = canvas.top() + step;
        while gy < canvas.bottom() {
            painter.line_segment(
                [Pos2::new(canvas.left(), gy), Pos2::new(canvas.right(), gy)],
                grid_stroke,
            );
            gy += step;
        }
        painter.rect_stroke(
            canvas,
            CornerRadius::same(10),
            Stroke::new(1.0_f32, BORDER_SOFT),
            egui::StrokeKind::Inside,
        );

        let wall_w = wall.width.max(1) as f32;
        let wall_h = wall.height.max(1) as f32;
        let (rect_w, rect_h) =
            if wall.width == DEFAULT_WALL_WIDTH && wall.height == DEFAULT_WALL_HEIGHT {
                (344.0, 188.0)
            } else {
                let rw = if wall.width == DEFAULT_WALL_WIDTH {
                    344.0
                } else {
                    (wall.width as f32 * 344.0 / 3840.0).min(270.0)
                };
                let rh = if wall.height == DEFAULT_WALL_HEIGHT {
                    188.0
                } else {
                    (wall.height as f32 * 188.0 / 2160.0).min(180.0)
                };
                (rw, rh)
            };
        let origin = Pos2::new(
            canvas.left() + (canvas.width() - rect_w) * 0.5,
            canvas.top() + (canvas.height() - rect_h) * 0.5,
        );
        let wall_rect = Rect::from_min_size(origin, Vec2::new(rect_w, rect_h));
        painter.rect_filled(wall_rect, CornerRadius::same(4), WALL_FILL);
        painter.rect_stroke(
            wall_rect,
            CornerRadius::same(4),
            Stroke::new(2.0_f32, WALL_STROKE),
            egui::StrokeKind::Inside,
        );
        painter.text(
            wall_rect.min + Vec2::new(8.0, 8.0),
            Align2::LEFT_TOP,
            format!("HKM WALL {}", idx),
            FontId::new(11.0, egui::FontFamily::Monospace),
            TEXT_TITLE,
        );
        painter.text(
            wall_rect.min + Vec2::new(8.0, 23.0),
            Align2::LEFT_TOP,
            format!("{} x {} @ {} fps", wall.width, wall.height, wall.fps),
            FontId::new(10.0, egui::FontFamily::Monospace),
            TEXT_SECONDARY,
        );

        let scale_x = rect_w / wall_w;
        let scale_y = rect_h / wall_h;
        let pulse = 0.5 + 0.5 * (ui.input(|i| i.time) as f32 * 2.4).sin();
        for ci in state.wall_clients_sorted(idx) {
            let c = &state.clients[ci];
            let connected = state.effective_connected(c) && state.videowall_enabled;
            let cw = (c.disp_w as f32 * scale_x).max(4.0);
            let ch = (c.disp_h as f32 * scale_y).max(4.0);
            let cx = origin.x + (c.x as f32 + c.disp_w as f32 * 0.5) * scale_x;
            let cy = origin.y + (c.y as f32 + c.disp_h as f32 * 0.5) * scale_y;
            let angle = -(c.rotation as f32).to_radians();
            let (sin, cos) = angle.sin_cos();
            let hw = cw * 0.5;
            let hh = ch * 0.5;
            let corners: Vec<Pos2> = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
                .iter()
                .map(|(dx, dy)| Pos2::new(cx + dx * cos - dy * sin, cy + dx * sin + dy * cos))
                .collect();
            let fill = if connected {
                Color32::from_rgba_unmultiplied(
                    CLIENT_CONNECTED_FILL.r(),
                    CLIENT_CONNECTED_FILL.g(),
                    CLIENT_CONNECTED_FILL.b(),
                    (170.0 + pulse * 45.0) as u8,
                )
            } else {
                CLIENT_DISCONNECTED_FILL
            };
            painter.add(egui::Shape::convex_polygon(
                corners,
                fill,
                Stroke::new(
                    1.5_f32,
                    if connected {
                        ACCENT_BRIGHT
                    } else {
                        TEXT_MUTED
                    },
                ),
            ));
            if cw > 42.0 && ch > 20.0 {
                let label: String = c
                    .description
                    .chars()
                    .take(((cw / 7.0) as usize).max(3))
                    .collect();
                painter.text(
                    Pos2::new(cx, cy),
                    Align2::CENTER_CENTER,
                    label.to_uppercase(),
                    FontId::new(9.5, egui::FontFamily::Proportional),
                    Color32::WHITE,
                );
            }
        }
    });

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
        ui.painter()
            .rect_filled(r, CornerRadius::same(3), CLIENT_CONNECTED_FILL);
        ui.label(
            RichText::new("Active wall display")
                .size(11.5)
                .color(TEXT_SECONDARY),
        );
        ui.add_space(8.0);
        let (r2, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
        ui.painter()
            .rect_filled(r2, CornerRadius::same(3), CLIENT_DISCONNECTED_FILL);
        ui.label(
            RichText::new("Offline / standby display")
                .size(11.5)
                .color(TEXT_SECONDARY),
        );
    });
    ui.add_space(8.0);
    if action_button(ui, "Calibrate Display Settings").clicked() {
        set_tab(ui, VwTab::Devices);
    }
}

fn devices_tab(ui: &mut Ui, state: &mut State) {
    let Some(wall_idx) = state.selected_wall else {
        return;
    };
    let assigned = state.wall_clients_sorted(wall_idx);
    if assigned.is_empty() {
        section_header(ui, "DISPLAY CALIBRATION");
        card(ui, |ui| {
            ui.label(
                RichText::new("No displays are assigned to this video wall.")
                    .size(13.0)
                    .color(TEXT_SECONDARY),
            );
            ui.add_space(6.0);
            if accent_button(ui, "Assign a Device").clicked() {
                set_tab(ui, VwTab::Unassigned);
            }
        });
        return;
    }

    let ids: Vec<String> = assigned
        .iter()
        .map(|&i| state.clients[i].id.clone())
        .collect();
    let mut current = ui
        .data_mut(|d| d.get_temp::<String>(Id::new("vw_client")))
        .unwrap_or_default();
    if !ids.contains(&current) {
        current = ids[0].clone();
        ui.data_mut(|d| d.insert_temp(Id::new("vw_client"), current.clone()));
    }

    section_header(ui, &format!("DISPLAYS ON WALL {}", wall_idx));
    ui.horizontal_wrapped(|ui| {
        for &ci in &assigned {
            let c = &state.clients[ci];
            let label = format!("{} ({})", c.description, c.id.to_uppercase());
            if tab_button(ui, &label, current == c.id).clicked() {
                current = c.id.clone();
                ui.data_mut(|d| d.insert_temp(Id::new("vw_client"), current.clone()));
            }
        }
    });
    ui.add_space(8.0);

    if state.selected_client.as_deref() != Some(current.as_str()) {
        state.selected_client = Some(current.clone());
        state.sync_client_edit();
    }
    let Some(ci) = state.client_index(&current) else {
        return;
    };
    let client = state.clients[ci].clone();

    section_header(ui, "SELECTED DISPLAY");
    soft_card(ui, |ui| {
        kv_row(ui, "Client ID", &client.id.to_uppercase());
        kv_row(ui, "Description", &client.description.to_uppercase());
        kv_row(ui, "Platform", client.os.label());
        kv_row(ui, "Transport", client.conn.label());
        kv_row(
            ui,
            "Wall index",
            &client
                .wall
                .map(|w| format!("Video Wall {}", w))
                .unwrap_or_else(|| "Unassigned".to_string()),
        );
        kv_row(
            ui,
            "Status",
            if state.effective_connected(&client) {
                "Connected"
            } else {
                "Disconnected"
            },
        );
    });
    ui.add_space(8.0);

    section_header(ui, "POSITION & GEOMETRY");
    card(ui, |ui| {
        let mismatch = match &state.client_edit {
            Some(e) => e.client_id != current,
            None => true,
        };
        if mismatch {
            state.client_edit = Some(ClientEdit::from_client(&client));
        }

        let mut pending: Option<ClientField> = None;
        let edit_enabled = state.effective_videowall_enabled() && client.wall.is_some();

        {
            let edit = state.client_edit.as_mut().unwrap();
            ui.horizontal(|ui| {
                ui.add_sized(
                    [128.0, 20.0],
                    egui::Label::new(
                        RichText::new("Wall index (0-100)")
                            .size(12.5)
                            .color(TEXT_PRIMARY),
                    ),
                );
                let resp = ui.add(
                    TextEdit::singleline(&mut edit.wall_index)
                        .desired_width(84.0)
                        .font(egui::TextStyle::Monospace),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    pending = Some(ClientField::WallIndex);
                }
            });
            if let Some(h) = &edit.wall_hint {
                error_text(ui, h);
            }
        }

        ui.add_enabled_ui(edit_enabled, |ui| {
            let edit = state.client_edit.as_mut().unwrap();
            let mut field_row =
                |ui: &mut Ui, label: &str, text: &mut String, unit: &str, field: ClientField| {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [128.0, 20.0],
                            egui::Label::new(RichText::new(label).size(12.5).color(TEXT_PRIMARY)),
                        );
                        let resp = ui.add(
                            TextEdit::singleline(text)
                                .desired_width(84.0)
                                .font(egui::TextStyle::Monospace),
                        );
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            pending = Some(field);
                        }
                        ui.label(RichText::new(unit).size(11.5).color(TEXT_SECONDARY));
                    });
                };
            field_row(ui, "Origin X", &mut edit.x, "px", ClientField::X);
            field_row(ui, "Origin Y", &mut edit.y, "px", ClientField::Y);
            field_row(ui, "Rotation angle", &mut edit.rot, "deg", ClientField::Rot);
            field_row(ui, "Display width", &mut edit.w, "px", ClientField::W);
            field_row(ui, "Display height", &mut edit.h, "px", ClientField::H);
        });

        if !edit_enabled {
            hint_text(
                ui,
                "Enable Video Wall Mode above (while sharing is ON) to edit display placement.",
            );
        }

        if let Some(field) = pending {
            state.apply_client_field(field);
            let snapshot = state.client_by_id(&current).cloned();
            if let Some(snap) = &snapshot {
                if let Some(e) = state.client_edit.as_mut() {
                    match field {
                        ClientField::WallIndex => {
                            e.wall_index = snap.wall.map(|w| w.to_string()).unwrap_or_default();
                        }
                        ClientField::X => e.x = format_num(snap.x),
                        ClientField::Y => e.y = format_num(snap.y),
                        ClientField::Rot => e.rot = format_num(snap.rotation),
                        ClientField::W => e.w = snap.disp_w.to_string(),
                        ClientField::H => e.h = snap.disp_h.to_string(),
                    }
                }
            }
            if field == ClientField::WallIndex {
                if let Some(c) = snapshot {
                    let new_wall = c.wall;
                    let desc = c.description.clone();
                    if new_wall != Some(wall_idx) {
                        state.notice = Some(Notice::ok(if let Some(w) = new_wall {
                            format!("{} assigned to Video Wall {}.", desc, w)
                        } else {
                            format!("{} unassigned from its video wall.", desc)
                        }));
                    }
                }
            }
        }
        ui.add_space(6.0);
        hint_text(
            ui,
            "Press Enter inside any coordinate box to commit changes. Clear Wall index to unassign.",
        );
    });
    ui.add_space(8.0);

    let client = state.clients[ci].clone();
    let vw_enabled = state.effective_videowall_enabled();
    section_header(ui, "PICTURE & ENCODING CALIBRATION");
    card(ui, |ui| {
        ui.add_enabled_ui(vw_enabled, |ui| {
            let mut contrast = client.contrast;
            ui.horizontal(|ui| {
                ui.add_sized(
                    [128.0, 20.0],
                    egui::Label::new(RichText::new("Contrast").size(12.5).color(TEXT_PRIMARY)),
                );
                if ui
                    .add(Slider::new(&mut contrast, -100..=100).show_value(false))
                    .changed()
                {
                    state.clients[ci].contrast = contrast.clamp(-100, 100);
                }
                ui.label(
                    RichText::new(format!("{}", contrast))
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                );
            });
            let mut brightness = client.brightness;
            ui.horizontal(|ui| {
                ui.add_sized(
                    [128.0, 20.0],
                    egui::Label::new(RichText::new("Brightness").size(12.5).color(TEXT_PRIMARY)),
                );
                if ui
                    .add(Slider::new(&mut brightness, -100..=100).show_value(false))
                    .changed()
                {
                    state.clients[ci].brightness = brightness.clamp(-100, 100);
                }
                ui.label(
                    RichText::new(format!("{}", brightness))
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                );
            });
            let mut quality = client.quality;
            let quality_name = quality_name(quality);
            ui.horizontal(|ui| {
                ui.add_sized(
                    [128.0, 20.0],
                    egui::Label::new(
                        RichText::new(format!("Image quality ({})", quality_name))
                            .size(12.5)
                            .color(TEXT_PRIMARY),
                    ),
                );
                if ui
                    .add(Slider::new(&mut quality, 1..=100).show_value(false))
                    .changed()
                {
                    state.clients[ci].quality = quality.clamp(1, 100);
                }
                ui.label(
                    RichText::new(format!("{}", quality))
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                );
            });
            ui.add_space(4.0);
            let mut flipped = client.flipped;
            if ui
                .checkbox(
                    &mut flipped,
                    RichText::new("Mirror / flip display horizontally")
                        .size(12.5)
                        .color(TEXT_PRIMARY),
                )
                .changed()
            {
                state.clients[ci].flipped = flipped;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_sized(
                    [128.0, 20.0],
                    egui::Label::new(
                        RichText::new("Distribution / Index")
                            .size(12.5)
                            .color(TEXT_PRIMARY),
                    ),
                );
                for option in [0u32, 1u32] {
                    if tab_button(ui, &option.to_string(), client.distribution == option).clicked()
                    {
                        state.clients[ci].distribution = option;
                    }
                }
            });
            ui.add_space(6.0);
            hint_text(
                ui,
                "Contrast and brightness range from -100 to 100 (default 0); image quality ranges from 1 to 100.",
            );
        });
    });

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if action_button(ui, "Open Blueprint Preview").clicked() {
            set_tab(ui, VwTab::Arrangement);
        }
        if action_button(ui, "Back to Wall Overview").clicked() {
            set_tab(ui, VwTab::Main);
        }
    });
}

fn quality_name(q: i32) -> &'static str {
    if q >= 80 {
        "High"
    } else if q >= 50 {
        "Medium"
    } else {
        "Low"
    }
}

fn unassigned_tab(ui: &mut Ui, state: &mut State) {
    section_header(ui, "UNASSIGNED DEVICES");
    let unassigned: Vec<usize> = state
        .clients
        .iter()
        .enumerate()
        .filter(|(_, c)| c.wall.is_none())
        .map(|(i, _)| i)
        .collect();

    if unassigned.is_empty() {
        card(ui, |ui| {
            ui.label(
                RichText::new("No unassigned devices found. Connect a viewer first or unassign a display from a wall.")
                    .size(13.0)
                    .color(TEXT_SECONDARY),
            );
        });
        return;
    }

    let mut assign_now: Option<(String, u32)> = None;
    let mut open_dialog: Option<String> = None;
    for ci in &unassigned {
        let c = state.clients[*ci].clone();
        let connected = state.effective_connected(&c);
        card(ui, |ui| {
            ui.horizontal(|ui| {
                dot(ui, if connected { ACCENT_BRIGHT } else { TEXT_MUTED });
                ui.add(
                    egui::Label::new(
                        RichText::new(&c.description)
                            .size(14.0)
                            .strong()
                            .color(TEXT_TITLE),
                    )
                    .truncate(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action_button(ui, "Assign to Wall...").clicked() {
                        open_dialog = Some(c.id.clone());
                    }
                    if let Some(wall) = state.selected_wall {
                        if accent_button(ui, &format!("Wall {}", wall)).clicked() {
                            assign_now = Some((c.id.clone(), wall));
                        }
                    }
                });
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.add_space(17.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "{}  ·  {}  ·  {}  ·  {}  ·  {}",
                            c.id.to_uppercase(),
                            c.os.label(),
                            c.conn.label(),
                            c.license.label_for(c.os),
                            c.resolution_text()
                        ))
                        .size(11.5)
                        .color(TEXT_SECONDARY),
                    )
                    .wrap(),
                );
            });
        });
        ui.add_space(6.0);
    }

    if let Some((id, wall)) = assign_now {
        let desc = state
            .client_by_id(&id)
            .map(|c| c.description.clone())
            .unwrap_or_default();
        match state.assign_client_to_wall(&id, wall) {
            Ok(_) => {
                state.notice = Some(Notice::ok(format!(
                    "Assigned {} to Video Wall {}.",
                    desc, wall
                )));
                state.ensure_wall_edit();
            }
            Err(e) => {
                state.notice = Some(Notice::error(e));
            }
        }
    }
    if let Some(id) = open_dialog {
        let default_wall = state.selected_wall.unwrap_or(0).to_string();
        state.assign_dialog = Some(AssignDialog {
            client_id: id,
            wall_text: default_wall,
            error: None,
        });
    }

    ui.add_space(6.0);
    hint_text(
        ui,
        "Accepted wall index: 0 - 100. Assigning a device automatically tiles displays left-to-right on that wall.",
    );
}
