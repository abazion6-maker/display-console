use crate::theme::*;
use egui::{
    Align, Button, Color32, CornerRadius, Frame, Label, Layout, Margin, Pos2, Rect, Response,
    RichText, Sense, Stroke, Ui, Vec2,
};

pub fn section_header(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let (bar, _) = ui.allocate_exact_size(Vec2::new(4.0, 14.0), Sense::hover());
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), ACCENT_BRIGHT);
        ui.label(RichText::new(text).size(12.5).strong().color(TEXT_TITLE));
    });
    ui.add_space(4.0);
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_SOFT))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(15))
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 1.0).max(0.0));
            add(ui)
        })
        .inner
}

pub fn soft_card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::NONE
        .fill(BG_CARD_SOFT)
        .stroke(Stroke::new(1.0_f32, BORDER_SOFT))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::same(11))
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 1.0).max(0.0));
            add(ui)
        })
        .inner
}

pub fn hero_card<R>(ui: &mut Ui, active: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let stroke_color = if active { ACCENT } else { BORDER_SOFT };
    Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.2_f32, stroke_color))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 1.0).max(0.0));
            add(ui)
        })
        .inner
}

/// Custom animated HKM pill switch with smooth color & glow interpolation.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let desired = Vec2::new(48.0, 24.0);
    let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let how = ui.ctx().animate_bool_with_time(response.id, *on, 0.16);
        let bg = Color32::from_rgb(
            egui::lerp(27.0..=37.0, how) as u8,
            egui::lerp(42.0..=99.0, how) as u8,
            egui::lerp(68.0..=235.0, how) as u8,
        );
        if *on && how > 0.2 {
            let halo = rect.expand(2.5 * how);
            ui.painter().rect_filled(
                halo,
                CornerRadius::same(14),
                Color32::from_rgba_unmultiplied(56, 189, 248, (28.0 * how) as u8),
            );
        }
        let stroke = if response.hovered() {
            Stroke::new(1.2_f32, ACCENT_BRIGHT)
        } else if *on {
            Stroke::new(1.0_f32, ACCENT_BRIGHT)
        } else {
            Stroke::new(1.0_f32, BORDER_SOFT)
        };
        ui.painter().rect_filled(rect, CornerRadius::same(12), bg);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(12),
            stroke,
            egui::StrokeKind::Inside,
        );
        let knob_x = egui::lerp((rect.left() + 12.5)..=(rect.right() - 12.5), how);
        let knob_r = if response.hovered() { 8.5 } else { 7.8 };
        ui.painter()
            .circle_filled(Pos2::new(knob_x, rect.center().y), knob_r, Color32::WHITE);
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
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 32);
    Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, color))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(color));
        });
}

/// Animated HKM pulse dot: emits an expanding translucent wave ring when active.
pub fn pulse_dot(ui: &mut Ui, color: Color32, active: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
    let c = rect.center();
    if active {
        let t = ui.input(|i| i.time) as f32;
        let phase = (t * 1.4).fract();
        let radius = 3.5 + phase * 5.0;
        let alpha = ((1.0 - phase) * 145.0) as u8;
        ui.painter().circle_stroke(
            c,
            radius,
            Stroke::new(
                1.4_f32,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha),
            ),
        );
    }
    ui.painter().circle_filled(c, 3.6, color);
}

pub fn dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.6, color);
}

/// Animated HKM shimmer progress bar used for channel/mode transitions and diagnostics.
pub fn shimmer_progress(ui: &mut Ui, fraction: f32, label: &str) {
    let frac = fraction.clamp(0.0, 1.0);
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().min(560.0), 12.0),
        Sense::hover(),
    );
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, CornerRadius::same(6), BG_INPUT);
    if frac > 0.0 {
        let mut filled = rect;
        filled.set_width(rect.width() * frac);
        painter.rect_filled(filled, CornerRadius::same(6), ACCENT);

        // Moving luminous sky-blue wave highlight across the filled bar.
        let t = ui.input(|i| i.time) as f32;
        let sweep_w = 56.0;
        let sweep_x =
            filled.left() - sweep_w + ((t * 1.3).fract()) * (filled.width() + sweep_w * 2.0);
        let shimmer = Rect::from_min_size(
            Pos2::new(sweep_x, filled.top()),
            Vec2::new(sweep_w, filled.height()),
        )
        .intersect(filled);
        if shimmer.width() > 0.0 {
            painter.rect_filled(
                shimmer,
                CornerRadius::same(6),
                Color32::from_rgba_unmultiplied(125, 211, 252, 110),
            );
        }
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, BORDER_SOFT),
        egui::StrokeKind::Inside,
    );
    ui.add_space(4.0);
    ui.label(RichText::new(label).size(12.0).color(ACCENT_BRIGHT));
}

/// Animated 3-bar activity equalizer badge for live streams or active server state.
pub fn signal_bars(ui: &mut Ui, active: bool, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(16.0, 14.0), Sense::hover());
    let t = ui.input(|i| i.time) as f32;
    for idx in 0..3 {
        let h_frac = if active {
            0.35 + 0.65 * (0.5 + 0.5 * (t * 4.2 + idx as f32 * 1.4).sin())
        } else {
            0.3
        };
        let bh = rect.height() * h_frac;
        let x = rect.left() + idx as f32 * 5.0 + 1.0;
        let bar = Rect::from_min_size(Pos2::new(x, rect.bottom() - bh), Vec2::new(3.2, bh));
        ui.painter().rect_filled(
            bar,
            CornerRadius::same(1),
            if active { color } else { TEXT_MUTED },
        );
    }
}

/// Animated HKM KPI tile with top cobalt accent band.
pub fn metric_tile(ui: &mut Ui, title: &str, value: &str, sub: &str, accent: Color32) {
    Frame::NONE
        .fill(BG_CARD_SOFT)
        .stroke(Stroke::new(1.0_f32, BORDER_SOFT))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            let w = (ui.available_width() - 1.0).max(0.0);
            ui.set_min_width(w);
            let (line, _) = ui.allocate_exact_size(Vec2::new(w, 2.5), Sense::hover());
            ui.painter()
                .rect_filled(line, CornerRadius::same(2), accent);
            ui.add_space(4.0);
            ui.label(RichText::new(title).size(10.5).strong().color(TEXT_MUTED));
            ui.label(RichText::new(value).size(16.5).strong().color(TEXT_TITLE));
            if !sub.is_empty() {
                ui.label(RichText::new(sub).size(10.5).color(TEXT_SECONDARY));
            }
        });
}

pub fn action_button(ui: &mut Ui, text: &str) -> Response {
    let btn = Button::new(RichText::new(text).size(13.0).color(TEXT_PRIMARY))
        .fill(Color32::from_rgb(17, 37, 71))
        .stroke(Stroke::new(1.0_f32, BORDER_SOFT))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(0.0, 30.0));
    ui.add(btn)
}

pub fn accent_button(ui: &mut Ui, text: &str) -> Response {
    let btn = Button::new(
        RichText::new(text)
            .size(13.0)
            .strong()
            .color(Color32::WHITE),
    )
    .fill(ACCENT)
    .stroke(Stroke::new(1.0_f32, ACCENT_BRIGHT))
    .corner_radius(CornerRadius::same(8))
    .min_size(Vec2::new(0.0, 30.0));
    ui.add(btn)
}

pub fn danger_button(ui: &mut Ui, text: &str) -> Response {
    let btn = Button::new(
        RichText::new(text)
            .size(13.0)
            .color(Color32::from_rgb(254, 226, 226)),
    )
    .fill(Color32::from_rgb(107, 28, 36))
    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(220, 68, 84)))
    .corner_radius(CornerRadius::same(8))
    .min_size(Vec2::new(0.0, 30.0));
    ui.add(btn)
}

pub fn tab_button(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let (fg, fill, stroke) = if selected {
        (Color32::WHITE, ACCENT, ACCENT_BRIGHT)
    } else {
        (TEXT_SECONDARY, BG_CARD_SOFT, BORDER_SOFT)
    };
    let btn = Button::new(RichText::new(text).size(12.5).color(fg))
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, stroke))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(0.0, 29.0));
    ui.add(btn)
}

pub fn kv_row(ui: &mut Ui, label: &str, value: &str) {
    let label_w = (ui.available_width() * 0.34).clamp(96.0, 155.0);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(label_w, 18.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(12.0).color(TEXT_SECONDARY));
            },
        );
        ui.add(Label::new(RichText::new(value).size(13.0).color(TEXT_PRIMARY)).wrap());
    });
}

pub fn kv_row_colored(ui: &mut Ui, label: &str, value: &str, color: Color32) {
    let label_w = (ui.available_width() * 0.34).clamp(96.0, 155.0);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(label_w, 18.0),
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
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(title).size(22.0).strong().color(TEXT_TITLE));
        ui.add_space(6.0);
        ui.label(RichText::new(subtitle).size(12.5).color(TEXT_SECONDARY));
    });
    ui.add_space(6.0);
}
