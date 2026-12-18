use crate::theme::*;
use egui::{
    Align, Button, Color32, CornerRadius, Frame, Label, Layout, Margin, Response, RichText, Sense,
    Stroke, Ui,
};

pub fn section_header(ui: &mut Ui, text: &str) {
    ui.add_space(2.0);
    ui.label(RichText::new(text).size(15.0).strong().color(ACCENT));
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, BORDER);
    ui.add_space(5.0);
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::none()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_SOFT))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 1.0).max(0.0));
            add(ui)
        })
        .inner
}

pub fn soft_card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::none()
        .fill(BG_CARD_SOFT)
        .stroke(Stroke::new(1.0, BORDER_SOFT))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 1.0).max(0.0));
            add(ui)
        })
        .inner
}

/// Custom pill-shaped on/off switch.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let desired = egui::vec2(44.0, 23.0);
    let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let how = ui
            .ctx()
            .animate_bool_with_time(response.id, *on, 0.12);
        let bg = if *on {
            Color32::from_rgb(42, 148, 66)
        } else {
            Color32::from_rgb(34, 58, 41)
        };
        let stroke = if response.hovered() {
            Stroke::new(1.0, ACCENT_BRIGHT)
        } else {
            Stroke::new(1.0, BORDER_SOFT)
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(12), bg);
        ui.painter()
            .rect_stroke(rect, CornerRadius::same(12), stroke, egui::StrokeKind::Inside);
        let knob_x = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), how);
        ui.painter()
            .circle_filled(egui::pos2(knob_x, rect.center().y), 8.0, Color32::WHITE);
    }
    response
}

pub fn toggle_row(ui: &mut Ui, label: &str, on: &mut bool, trailing: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(13.5).color(TEXT_PRIMARY));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !trailing.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(trailing).size(11.5).color(TEXT_SECONDARY));
            }
            changed = toggle(ui, on).changed();
        });
    });
    changed
}

pub fn status_pill(ui: &mut Ui, text: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 36);
    Frame::none()
        .fill(bg)
        .stroke(Stroke::new(1.0, color))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(color));
        });
}

pub fn dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, color);
}

pub fn action_button(ui: &mut Ui, text: &str) -> Response {
    let btn = Button::new(RichText::new(text).size(13.0).color(TEXT_PRIMARY))
        .fill(Color32::from_rgb(14, 62, 24))
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(6))
        .min_size(egui::vec2(0.0, 28.0));
    ui.add(btn)
}

pub fn accent_button(ui: &mut Ui, text: &str) -> Response {
    let btn = Button::new(RichText::new(text).size(13.0).strong().color(Color32::WHITE))
        .fill(Color32::from_rgb(30, 122, 52))
        .stroke(Stroke::new(1.0, ACCENT))
        .corner_radius(CornerRadius::same(6))
        .min_size(egui::vec2(0.0, 28.0));
    ui.add(btn)
}

pub fn danger_button(ui: &mut Ui, text: &str) -> Response {
    let btn = Button::new(RichText::new(text).size(13.0).color(Color32::from_rgb(255, 225, 220)))
        .fill(Color32::from_rgb(92, 34, 30))
        .stroke(Stroke::new(1.0, Color32::from_rgb(180, 76, 66)))
        .corner_radius(CornerRadius::same(6))
        .min_size(egui::vec2(0.0, 28.0));
    ui.add(btn)
}

pub fn tab_button(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let (fg, fill, stroke) = if selected {
        (Color32::WHITE, Color32::from_rgb(22, 96, 38), ACCENT)
    } else {
        (TEXT_SECONDARY, BG_CARD_SOFT, BORDER_SOFT)
    };
    let btn = Button::new(RichText::new(text).size(12.5).color(fg))
        .fill(fill)
        .stroke(Stroke::new(1.0, stroke))
        .corner_radius(CornerRadius::same(6))
        .min_size(egui::vec2(0.0, 28.0));
    ui.add(btn)
}

pub fn kv_row(ui: &mut Ui, label: &str, value: &str) {
    let label_w = (ui.available_width() * 0.34).clamp(96.0, 150.0);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(label_w, 18.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(12.0).color(TEXT_SECONDARY));
            },
        );
        ui.add(
            Label::new(RichText::new(value).size(13.0).color(TEXT_PRIMARY))
                .wrap(),
        );
    });
}

pub fn kv_row_colored(ui: &mut Ui, label: &str, value: &str, color: Color32) {
    let label_w = (ui.available_width() * 0.34).clamp(96.0, 150.0);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(label_w, 18.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(12.0).color(TEXT_SECONDARY));
            },
        );
        ui.add(Label::new(RichText::new(value).size(13.0).color(color)).wrap());
    });
}

pub fn hint_text(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(11.0).color(TEXT_MUTED));
}

pub fn error_text(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(11.5).strong().color(ERROR));
}

pub fn ok_text(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(11.5).color(OK));
}

pub fn page_title(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(21.0).strong().color(TEXT_TITLE));
        ui.add_space(8.0);
        ui.label(RichText::new(subtitle).size(12.0).color(TEXT_SECONDARY));
    });
    ui.add_space(4.0);
}
