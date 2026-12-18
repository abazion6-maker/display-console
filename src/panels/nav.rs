use crate::model::*;
use crate::theme::*;
use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2,
};

pub fn ui(ui: &mut Ui, state: &mut State) {
    ui.add_space(2.0);

    // Control (root leaf)
    if nav_leaf(ui, "CONTROL", state.page == Page::Control, true).clicked() {
        state.page = Page::Control;
    }
    ui.add_space(2.0);

    // Connect a Viewer (setup guide)
    if nav_leaf(
        ui,
        "Connect a Viewer",
        state.page == Page::ConnectViewer,
        false,
    )
    .clicked()
    {
        state.page = Page::ConnectViewer;
    }
    ui.add_space(2.0);

    // COMMUNICATION INTERFACES
    if nav_group(ui, "COMMUNICATION INTERFACES", NavGroup::Comm, state) {
        if state.expanded.contains(&NavGroup::Comm) {
            if nav_leaf(
                ui,
                "LAN Network Adapters",
                state.page == Page::Interfaces(InterfaceTab::Lan),
                false,
            )
            .clicked()
            {
                state.page = Page::Interfaces(InterfaceTab::Lan);
            }
            if nav_leaf(
                ui,
                "USB Cable Driver Android",
                state.page == Page::Interfaces(InterfaceTab::Android),
                false,
            )
            .clicked()
            {
                state.page = Page::Interfaces(InterfaceTab::Android);
            }
            if nav_leaf(
                ui,
                "USB Cable Driver iOS",
                state.page == Page::Interfaces(InterfaceTab::Ios),
                false,
            )
            .clicked()
            {
                state.page = Page::Interfaces(InterfaceTab::Ios);
            }
        }
    }
    ui.add_space(2.0);

    // CONNECTIONS
    if nav_group(ui, "CONNECTIONS", NavGroup::Conn, state) {
        if state.expanded.contains(&NavGroup::Conn) {
            let filters = [
                ("USB", ConnFilter::Usb),
                ("Local Area Network", ConnFilter::Lan),
                ("Disconnected (previous)", ConnFilter::Disconnected),
            ];
            for (label, f) in filters {
                let selected = state.page == Page::Connections
                    && state.conn_tab == ConnTab::Root
                    && state.conn_filter == f;
                if nav_leaf(ui, label, selected, false).clicked() {
                    state.page = Page::Connections;
                    state.conn_tab = ConnTab::Root;
                    state.conn_filter = f;
                }
            }
        }
    }
    ui.add_space(2.0);

    // VIDEOWALL
    if nav_group(ui, "VIDEOWALL", NavGroup::Videowall, state) {
        if state.expanded.contains(&NavGroup::Videowall) {
            let wall_ids: Vec<u32> = state.walls.keys().copied().collect();
            for idx in wall_ids {
                let selected = state.page == Page::Videowall && state.selected_wall == Some(idx);
                if nav_leaf(ui, &format!("Video Wall {}", idx), selected, false).clicked() {
                    state.page = Page::Videowall;
                    state.selected_wall = Some(idx);
                    state.ensure_wall_edit();
                }
            }
            let selected = state.page == Page::Videowall && state.selected_wall.is_none();
            if nav_leaf(ui, "Unassigned", selected, false).clicked() {
                state.page = Page::Videowall;
                state.selected_wall = None;
                state.wall_edit = None;
            }
        }
    }
    ui.add_space(2.0);

    // DIAGNOSTICS
    if nav_group(ui, "DIAGNOSTICS", NavGroup::Diag, state) {
        if state.expanded.contains(&NavGroup::Diag) {
            let entries = [
                ("Incompatible Software Products", Page::Incompatible),
                ("System Information", Page::SystemInfo),
                ("Security Software Products Installed", Page::Security),
                ("Troubleshoot", Page::Troubleshoot),
            ];
            for (label, page) in entries {
                if nav_leaf(ui, label, state.page == page, false).clicked() {
                    state.page = page;
                }
            }
        }
    }

    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, BORDER_SOFT);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
        ui.painter().circle_filled(dot_rect.center(), 3.5, ACCENT);
        ui.label(
            RichText::new("Local simulation · live viewer link on port 28252")
                .size(9.5)
                .color(TEXT_MUTED),
        );
    });
}

fn nav_group(ui: &mut Ui, label: &str, group: NavGroup, state: &mut State) -> bool {
    let open = state.expanded.contains(&group);
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    if resp.clicked() {
        if open {
            state.expanded.remove(&group);
        } else {
            state.expanded.insert(group);
        }
    }
    let painter = ui.painter();
    if resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(5), BG_CARD_SOFT);
    }
    // Root icon
    paint_root_icon(painter, group, Pos2::new(rect.left() + 15.0, rect.center().y));
    // Expand arrow
    let cx = rect.left() + 31.0;
    let cy = rect.center().y;
    let color = NAV_ROOT;
    if open {
        painter.add(Shape::convex_polygon(
            vec![
                Pos2::new(cx - 4.0, cy - 2.0),
                Pos2::new(cx + 4.0, cy - 2.0),
                Pos2::new(cx, cy + 3.0),
            ],
            color,
            Stroke::NONE,
        ));
    } else {
        painter.add(Shape::convex_polygon(
            vec![
                Pos2::new(cx - 2.0, cy - 4.0),
                Pos2::new(cx - 2.0, cy + 4.0),
                Pos2::new(cx + 3.0, cy),
            ],
            color,
            Stroke::NONE,
        ));
    }
    painter.text(
        Pos2::new(rect.left() + 40.0, cy),
        Align2::LEFT_CENTER,
        label,
        FontId::new(13.5, egui::FontFamily::Proportional),
        Color32::from_rgb(168, 220, 180),
    );
    true
}

fn nav_leaf(ui: &mut Ui, label: &str, selected: bool, is_root: bool) -> egui::Response {
    let available = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(available, 26.0), Sense::click());
    let painter = ui.painter();
    let bg = if selected {
        Color32::from_rgb(20, 78, 33)
    } else if resp.hovered() {
        BG_CARD_SOFT
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, CornerRadius::same(5), bg);
    }
    if selected {
        let bar = Rect::from_min_size(rect.min + egui::vec2(0.0, 5.0), Vec2::new(3.0, rect.height() - 10.0));
        painter.rect_filled(bar, CornerRadius::same(2), ACCENT);
    }
    let (text, indent, size, color): (String, f32, f32, Color32) = if is_root {
        (
            label.to_string(),
            10.0,
            15.0,
            if selected { Color32::WHITE } else { NAV_ROOT },
        )
    } else {
        (
            label.to_string(),
            26.0,
            12.0,
            if selected { Color32::WHITE } else { TEXT_PRIMARY },
        )
    };
    painter.text(
        Pos2::new(rect.left() + indent, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::new(size, egui::FontFamily::Proportional),
        color,
    );
    resp
}

fn paint_root_icon(painter: &egui::Painter, group: NavGroup, c: Pos2) {
    let color = NAV_ROOT;
    match group {
        NavGroup::Comm => {
            // Network: two stacked nodes with a link
            painter.rect_stroke(
                Rect::from_center_size(c + Vec2::new(0.0, -4.0), Vec2::new(12.0, 6.0)),
                CornerRadius::same(1),
                Stroke::new(1.4, color),
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_center_size(c + Vec2::new(0.0, 4.0), Vec2::new(12.0, 6.0)),
                CornerRadius::same(1),
                Stroke::new(1.4, color),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [c + Vec2::new(-3.0, -1.0), c + Vec2::new(3.0, 1.0)],
                Stroke::new(1.2, color),
            );
        }
        NavGroup::Conn => {
            // Plug: circle and stem
            painter.circle_stroke(c + Vec2::new(0.0, -2.0), 4.0, Stroke::new(1.4, color));
            painter.line_segment([c + Vec2::new(0.0, 2.0), c + Vec2::new(0.0, 7.0)], Stroke::new(1.6, color));
            painter.line_segment([c + Vec2::new(-3.0, -5.0), c + Vec2::new(-3.0, -2.0)], Stroke::new(1.2, color));
            painter.line_segment([c + Vec2::new(3.0, -5.0), c + Vec2::new(3.0, -2.0)], Stroke::new(1.2, color));
        }
        NavGroup::Videowall => {
            // 2 x 2 grid
            let s = 5.5;
            for dx in [-1.0f32, 1.0] {
                for dy in [-1.0f32, 1.0] {
                    painter.rect_filled(
                        Rect::from_center_size(c + Vec2::new(dx * 4.0, dy * 4.0), Vec2::new(s, s)),
                        CornerRadius::same(1),
                        color,
                    );
                }
            }
        }
        NavGroup::Diag => {
            // Stethoscope-ish: ring + dot + tail
            painter.circle_stroke(c + Vec2::new(0.0, -2.0), 4.5, Stroke::new(1.4, color));
            painter.circle_filled(c + Vec2::new(0.0, -2.0), 1.5, color);
            painter.line_segment([c + Vec2::new(2.5, 2.0), c + Vec2::new(4.5, 6.0)], Stroke::new(1.5, color));
        }
    }
}
