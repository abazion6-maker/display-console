pub mod connect;
pub mod connections;
pub mod control;
pub mod diagnostics;
pub mod interfaces;
pub mod nav;
pub mod tour;
pub mod troubleshoot;
pub mod videowall;

use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{Align, Context, Id, Layout, Modal, RichText, TextEdit};

pub fn modals(ctx: &Context, state: &mut State) {
    confirm_modal(ctx, state);
    assign_modal(ctx, state);
}

fn confirm_modal(ctx: &Context, state: &mut State) {
    let Some(dialog) = state.confirm.take() else {
        return;
    };
    let (title, message, action_label) = match &dialog.kind {
        ConfirmKind::ClearSettings => (
            "Clear HKM console settings",
            "This action will delete all saved HKM DISPLAY CONSOLE settings, device records and video walls.\nDo you wish to continue?".to_string(),
            "Clear settings",
        ),
        ConfirmKind::ClearDisplaySettings => (
            "Clear video wall layout",
            "This action will reset all video wall assignments and restore the default wall layout.\nDo you wish to continue?".to_string(),
            "Clear layout",
        ),
        ConfirmKind::DeleteClient { name, .. } => (
            "Remove device",
            format!("Remove {} from the device list?", name),
            "Remove device",
        ),
        ConfirmKind::DeleteAll { label, .. } => (
            "Delete all devices",
            format!("Remove all {} devices from the list?", label),
            "Delete all",
        ),
    };

    let mut decision: Option<bool> = None;
    Modal::new(Id::new("confirm_modal")).show(ctx, |ui| {
        ui.set_max_width(430.0);
        ui.label(RichText::new(title).size(17.0).strong().color(TEXT_TITLE));
        ui.add_space(6.0);
        ui.label(RichText::new(message).size(13.0).color(TEXT_PRIMARY));
        ui.add_space(14.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if action_button(ui, "Cancel").clicked() {
                decision = Some(false);
            }
            if danger_button(ui, action_label).clicked() {
                decision = Some(true);
            }
        });
    });

    match decision {
        Some(true) => match dialog.kind {
            ConfirmKind::ClearSettings => {
                state.clear_console_settings();
            }
            ConfirmKind::ClearDisplaySettings => {
                state.clear_display_settings();
            }
            ConfirmKind::DeleteClient { id, name } => {
                state.delete_clients(&[id]);
                state.notice = Some(Notice::ok(format!(
                    "Removed {} from the device list.",
                    name
                )));
            }
            ConfirmKind::DeleteAll { ids, label } => {
                let n = ids.len();
                state.delete_clients(&ids);
                state.notice = Some(Notice::ok(format!("Deleted {} {} device(s).", n, label)));
            }
        },
        Some(false) => {}
        None => {
            state.confirm = Some(dialog);
        }
    }
}

fn assign_modal(ctx: &Context, state: &mut State) {
    let Some(dialog) = state.assign_dialog.take() else {
        return;
    };
    let client_desc = state
        .client_by_id(&dialog.client_id)
        .map(|c| format!("{} ({})", c.description, c.id))
        .unwrap_or_else(|| dialog.client_id.clone());

    let mut decision: Option<bool> = None;
    let mut wall_text = dialog.wall_text.clone();
    let error = dialog.error.clone();
    Modal::new(Id::new("assign_modal")).show(ctx, |ui| {
        ui.set_max_width(390.0);
        ui.label(
            RichText::new("Assign to Video Wall")
                .size(17.0)
                .strong()
                .color(TEXT_TITLE),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!("Device: {}", client_desc))
                .size(12.5)
                .color(TEXT_SECONDARY),
        );
        ui.add_space(10.0);
        ui.label(
            RichText::new("Wall index (0 - 100)")
                .size(12.0)
                .color(TEXT_SECONDARY),
        );
        let resp = ui.add(
            TextEdit::singleline(&mut wall_text)
                .desired_width(90.0)
                .font(egui::TextStyle::Monospace),
        );
        if let Some(err) = &error {
            ui.add_space(4.0);
            error_text(ui, err);
        }
        ui.add_space(12.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if action_button(ui, "Cancel").clicked() {
                decision = Some(false);
            }
            if accent_button(ui, "Assign").clicked()
                || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
            {
                decision = Some(true);
            }
        });
    });

    match decision {
        Some(true) => {
            let trimmed = wall_text.trim();
            if trimmed.is_empty() {
                state.assign_dialog = Some(AssignDialog {
                    client_id: dialog.client_id,
                    wall_text,
                    error: Some("*Accepted value: 0 - 100".to_string()),
                });
                return;
            }
            match trimmed.parse::<u32>() {
                Ok(idx) if idx <= WALL_INDEX_MAX => {
                    match state.assign_client_to_wall(&dialog.client_id, idx) {
                        Ok(_) => {
                            let desc = state
                                .client_by_id(&dialog.client_id)
                                .map(|c| c.description.clone())
                                .unwrap_or_default();
                            state.notice = Some(Notice::ok(format!(
                                "Assigned {} to Video Wall {}.",
                                desc, idx
                            )));
                            if state.selected_wall == Some(idx) {
                                state.sync_wall_edit();
                            }
                            state.ensure_client_edit();
                        }
                        Err(e) => {
                            state.assign_dialog = Some(AssignDialog {
                                client_id: dialog.client_id,
                                wall_text,
                                error: Some(e),
                            });
                        }
                    }
                }
                _ => {
                    state.assign_dialog = Some(AssignDialog {
                        client_id: dialog.client_id,
                        wall_text,
                        error: Some("*Accepted value: 0 - 100".to_string()),
                    });
                }
            }
        }
        Some(false) => {}
        None => {
            state.assign_dialog = Some(AssignDialog {
                client_id: dialog.client_id,
                wall_text,
                error,
            });
        }
    }
}
