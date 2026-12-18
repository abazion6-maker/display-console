use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect, RichText,
    Sense, Stroke, Ui, Vec2,
};

pub fn ui(ui: &mut Ui, state: &mut State) {
    ui.add_space(4.0);

    nav_section_label(ui, "WORKSPACE");
    if nav_item(
        ui,
        "Dashboard & Control",
        NavIcon::Control,
        state.page == Page::Control,
        None,
    )
    .clicked()
    {
        state.page = Page::Control;
    }
    if nav_item(
        ui,
        "Connect Viewer",
        NavIcon::Link,
        state.page == Page::ConnectViewer,
        None,
    )
    .clicked()
    {
        state.page = Page::ConnectViewer;
    }

    ui.add_space(10.0);
    nav_section_label(ui, "CHANNELS & SCREENS");
    let active_ch_badge = if !state.server_on {
        Some(("OFF".to_string(), TEXT_MUTED))
    } else if state.lan_enabled {
        Some(("LAN".to_string(), ACCENT_BRIGHT))
    } else {
        Some(("PAUSE".to_string(), WARN))
    };
    let on_interfaces = matches!(state.page, Page::Interfaces(_));
    if nav_item(
        ui,
        "Network & USB",
        NavIcon::Network,
        on_interfaces,
        active_ch_badge,
    )
    .clicked()
    {
        if !on_interfaces {
            state.page = Page::Interfaces(InterfaceTab::Lan);
        }
    }
    if on_interfaces {
        sub_item(
            ui,
            "LAN & Wi-Fi",
            state.page == Page::Interfaces(InterfaceTab::Lan),
            state.lan_enabled && state.server_on,
        )
        .then(|| state.page = Page::Interfaces(InterfaceTab::Lan));
        sub_item(
            ui,
            "Android USB",
            state.page == Page::Interfaces(InterfaceTab::Android),
            state.effective_usb_android_enabled(),
        )
        .then(|| state.page = Page::Interfaces(InterfaceTab::Android));
        sub_item(
            ui,
            "iOS USB",
            state.page == Page::Interfaces(InterfaceTab::Ios),
            state.effective_usb_ios_enabled(),
        )
        .then(|| state.page = Page::Interfaces(InterfaceTab::Ios));
    }

    let conn_count = state.connected_count();
    let conn_badge = if conn_count > 0 {
        Some((conn_count.to_string(), ACCENT_BRIGHT))
    } else if !state.clients.is_empty() {
        Some((state.clients.len().to_string(), TEXT_MUTED))
    } else {
        None
    };
    if nav_item(
        ui,
        "Devices & Sessions",
        NavIcon::Devices,
        state.page == Page::Connections,
        conn_badge,
    )
    .clicked()
    {
        state.page = Page::Connections;
    }

    let wall_badge = if state.effective_videowall_enabled() {
        Some(("ON".to_string(), ACCENT_BRIGHT))
    } else {
        Some((format!("{}W", state.walls.len()), TEXT_MUTED))
    };
    if nav_item(
        ui,
        "Video Wall Studio",
        NavIcon::Wall,
        state.page == Page::Videowall,
        wall_badge,
    )
    .clicked()
    {
        state.page = Page::Videowall;
    }

    ui.add_space(10.0);
    nav_section_label(ui, "SYSTEM & HEALTH");
    let on_diag = matches!(
        state.page,
        Page::Diagnostics | Page::SystemInfo | Page::Incompatible | Page::Security
    );
    let diag_badge = if state.diagnostic_on {
        Some(("REC".to_string(), WARN))
    } else {
        None
    };
    if nav_item(ui, "Diagnostics & Logs", NavIcon::Diag, on_diag, diag_badge).clicked() {
        if !on_diag {
            state.page = Page::Diagnostics;
        }
    }
    if on_diag {
        sub_item(
            ui,
            "Runtime Capture",
            state.page == Page::Diagnostics,
            state.diagnostic_on,
        )
        .then(|| state.page = Page::Diagnostics);
        sub_item(
            ui,
            "System Info",
            state.page == Page::SystemInfo,
            true,
        )
        .then(|| state.page = Page::SystemInfo);
        sub_item(
            ui,
            "Incompatible Apps",
            state.page == Page::Incompatible,
            !state.incompatible_flags.iter().any(|&f| f),
        )
        .then(|| state.page = Page::Incompatible);
        sub_item(
            ui,
            "Security Software",
            state.page == Page::Security,
            true,
        )
        .then(|| state.page = Page::Security);
    }

    if nav_item(
        ui,
        "Health Check",
        NavIcon::Shield,
        state.page == Page::Troubleshoot,
        None,
    )
    .clicked()
    {
        state.page = Page::Troubleshoot;
    }

    ui.add_space(14.0);
    let ip = crate::backend::primary_ipv4();
    let port = active_tcp_port();
    Frame::NONE
        .fill(BG_CARD_SOFT)
        .stroke(Stroke::new(
            1.0_f32,
            if state.effective_server_running() && state.server_link_error.is_none() {
                BORDER
            } else {
                BORDER_SOFT
            },
        ))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 1.0).max(0.0));
            ui.horizontal(|ui| {
                pulse_dot(
                    ui,
                    if state.server_link_error.is_some() {
                        WARN
                    } else if state.effective_server_running() {
                        ACCENT_BRIGHT
                    } else {
                        TEXT_MUTED
                    },
                    state.effective_server_running() && state.server_link_error.is_none(),
                );
                ui.label(
                    RichText::new(if state.server_link_error.is_some() {
                        "Port Conflict"
                    } else if state.effective_server_running() {
                        "Endpoint Ready"
                    } else {
                        "Sharing Paused"
                    })
                    .size(11.5)
                    .strong()
                    .color(TEXT_TITLE),
                );
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("{ip}:{port}"))
                    .size(12.0)
                    .monospace()
                    .color(ACCENT_BRIGHT),
            );
            ui.label(
                RichText::new(if state.encryption_enabled {
                    format!("Code: {}", state.password)
                } else {
                    "Open LAN (no password)".to_string()
                })
                .size(10.5)
                .color(TEXT_SECONDARY),
            );
        });
}

#[derive(Clone, Copy)]
enum NavIcon {
    Control,
    Link,
    Network,
    Devices,
    Wall,
    Diag,
    Shield,
}

fn nav_section_label(ui: &mut Ui, label: &str) {
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(RichText::new(label).size(10.0).strong().color(TEXT_MUTED));
    });
    ui.add_space(3.0);
}

fn sub_item(ui: &mut Ui, label: &str, selected: bool, active: bool) -> bool {
    let available = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(available, 25.0), Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(
            rect.shrink2(Vec2::new(6.0, 1.0)),
            CornerRadius::same(6),
            Color32::from_rgb(19, 44, 84),
        );
    } else if resp.hovered() {
        p.rect_filled(
            rect.shrink2(Vec2::new(6.0, 1.0)),
            CornerRadius::same(6),
            BG_CARD_SOFT,
        );
    }
    p.circle_filled(
        Pos2::new(rect.left() + 26.0, rect.center().y),
        2.5,
        if selected {
            ACCENT_BRIGHT
        } else if active {
            NAV_ROOT
        } else {
            TEXT_MUTED
        },
    );
    p.text(
        Pos2::new(rect.left() + 36.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(11.5, egui::FontFamily::Proportional),
        if selected { Color32::WHITE } else { TEXT_SECONDARY },
    );
    resp.clicked()
}

fn nav_item(
    ui: &mut Ui,
    label: &str,
    icon: NavIcon,
    selected: bool,
    badge: Option<(String, Color32)>,
) -> egui::Response {
    let available = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(available, 32.0), Sense::click());
    let anim = ui
        .ctx()
        .animate_bool_with_time(resp.id, selected, 0.16);
    let painter = ui.painter();
    if selected || anim > 0.02 {
        let fill = Color32::from_rgba_unmultiplied(37, 99, 235, (52.0 * anim).max(16.0) as u8);
        painter.rect_filled(rect, CornerRadius::same(8), fill);
        painter.rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(56, 189, 248, (150.0 * anim) as u8),
            ),
            egui::StrokeKind::Inside,
        );
        let bar_h = (rect.height() - 12.0) * anim;
        let bar = Rect::from_center_size(
            Pos2::new(rect.left() + 3.0, rect.center().y),
            Vec2::new(3.2, bar_h.max(4.0)),
        );
        painter.rect_filled(bar, CornerRadius::same(2), ACCENT_BRIGHT);
    } else if resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(8), BG_CARD_SOFT);
    }

    let fg = if selected {
        Color32::WHITE
    } else if resp.hovered() {
        TEXT_TITLE
    } else {
        TEXT_PRIMARY
    };
    let icon_color = if selected { ACCENT_BRIGHT } else { NAV_ROOT };
    draw_icon(
        painter,
        icon,
        Pos2::new(rect.left() + 18.0, rect.center().y),
        icon_color,
    );
    painter.text(
        Pos2::new(rect.left() + 34.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(13.0, egui::FontFamily::Proportional),
        fg,
    );

    if let Some((text, color)) = badge {
        let pill_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 22.0, rect.center().y),
            Vec2::new(34.0, 17.0),
        );
        painter.rect_filled(
            pill_rect,
            CornerRadius::same(8),
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 32),
        );
        painter.text(
            pill_rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::new(9.5, egui::FontFamily::Monospace),
            color,
        );
    }
    let _ = (Align::Center, Layout::default());
    resp
}

fn draw_icon(p: &egui::Painter, icon: NavIcon, c: Pos2, color: Color32) {
    let s = Stroke::new(1.5_f32, color);
    match icon {
        NavIcon::Control => {
            p.rect_stroke(
                Rect::from_center_size(c, Vec2::new(13.0, 10.0)),
                CornerRadius::same(2),
                s,
                egui::StrokeKind::Inside,
            );
            p.circle_filled(c, 2.0, color);
        }
        NavIcon::Link => {
            p.circle_stroke(c + Vec2::new(-3.0, 0.0), 3.2, s);
            p.circle_stroke(c + Vec2::new(3.0, 0.0), 3.2, s);
        }
        NavIcon::Network => {
            p.circle_filled(c + Vec2::new(0.0, 3.5), 1.8, color);
            p.line_segment([c + Vec2::new(-5.0, 0.5), c + Vec2::new(0.0, -3.5)], s);
            p.line_segment([c + Vec2::new(0.0, -3.5), c + Vec2::new(5.0, 0.5)], s);
        }
        NavIcon::Devices => {
            p.rect_stroke(
                Rect::from_center_size(c + Vec2::new(-2.0, -1.0), Vec2::new(9.0, 7.0)),
                CornerRadius::same(1),
                s,
                egui::StrokeKind::Inside,
            );
            p.rect_filled(
                Rect::from_center_size(c + Vec2::new(4.0, 2.5), Vec2::new(5.0, 8.0)),
                CornerRadius::same(1),
                color,
            );
        }
        NavIcon::Wall => {
            for dx in [-3.4_f32, 3.4_f32] {
                for dy in [-3.0_f32, 3.0_f32] {
                    p.rect_filled(
                        Rect::from_center_size(c + Vec2::new(dx, dy), Vec2::new(5.0, 4.2)),
                        CornerRadius::same(1),
                        color,
                    );
                }
            }
        }
        NavIcon::Diag => {
            p.line_segment([c + Vec2::new(-6.0, 1.0), c + Vec2::new(-2.5, 1.0)], s);
            p.line_segment([c + Vec2::new(-2.5, 1.0), c + Vec2::new(-0.5, -4.5)], s);
            p.line_segment([c + Vec2::new(-0.5, -4.5), c + Vec2::new(2.0, 4.5)], s);
            p.line_segment([c + Vec2::new(2.0, 4.5), c + Vec2::new(4.0, 0.0)], s);
            p.line_segment([c + Vec2::new(4.0, 0.0), c + Vec2::new(6.0, 0.0)], s);
        }
        NavIcon::Shield => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    c + Vec2::new(0.0, -6.0),
                    c + Vec2::new(5.0, -3.5),
                    c + Vec2::new(4.0, 2.5),
                    c + Vec2::new(0.0, 6.0),
                    c + Vec2::new(-4.0, 2.5),
                    c + Vec2::new(-5.0, -3.5),
                ],
                Color32::TRANSPARENT,
                s,
            ));
        }
    }
}
