use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{
    Align2, Color32, Context, CornerRadius, Frame, Id, Key, Label, Layout, Margin, Order, RichText,
    Sense, Stroke, Ui, Vec2,
};

struct TourStep {
    eyebrow: &'static str,
    title: &'static str,
    body: &'static str,
    bullets: &'static [&'static str],
    note: Option<&'static str>,
}

const CONTROL_BULLETS: &[&str] = &[
    "Server ON listens for viewers on TCP port 28252",
    "Password protection adds an 8-character code for viewers",
    "Connection delays and maintenance tools sit just below",
];

const INTERFACE_BULLETS: &[&str] = &[
    "LAN Network Adapters — Wi-Fi and Ethernet, with addresses and live connections",
    "USB Cable Driver Android — share over a USB cable to Android devices",
    "USB Cable Driver iOS — share over a USB cable to iPhone and iPad",
];

const WALL_BULLETS: &[&str] = &[
    "Assign any device to a wall numbered 0-100",
    "Set wall size and frame rate, and position each screen in the preview",
    "Fine-tune contrast, brightness, quality and rotation per device",
];

const DIAG_BULLETS: &[&str] = &[
    "System Information and installed security products in one place",
    "Troubleshoot checks the server, drivers, VPN and more",
    "Diagnostic collection runs for 5 seconds and saves a report folder",
];

fn step_info(step: usize) -> TourStep {
    match step {
        0 => TourStep {
            eyebrow: "WELCOME",
            title: "Your computer, on any screen",
            body: "Display Console shares this PC's desktop with a viewer app on another device — a tablet, laptop, phone or second PC on the same network. This one-minute tour shows where everything lives.",
            bullets: &[
                "Turn sharing ON or OFF and set the password",
                "Connect the included Display Viewer app in a few clicks",
                "Manage devices, video walls and built-in checks",
            ],
            note: None,
        },
        1 => TourStep {
            eyebrow: "CONTROL",
            title: "Start and secure sharing",
            body: "The Control page is your home base. The Server switch turns sharing ON or OFF, and the status pill in the top-right corner always shows the current state.",
            bullets: CONTROL_BULLETS,
            note: None,
        },
        2 => TourStep {
            eyebrow: "CONNECT A VIEWER",
            title: "Link the viewer app in seconds",
            body: "Open Connect a Viewer any time you need these details again. The viewer app (Display Viewer) is built alongside the Console and uses the address shown here.",
            bullets: &[],
            note: None,
        },
        3 => TourStep {
            eyebrow: "COMMUNICATION INTERFACES",
            title: "Choose how devices reach this PC",
            body: "Under Communication Interfaces you control the channels viewers can use. Network sharing is ON by default.",
            bullets: INTERFACE_BULLETS,
            note: None,
        },
        4 => TourStep {
            eyebrow: "CONNECTIONS & VIDEO WALL",
            title: "Manage devices and build a video wall",
            body: "Connected viewers appear under Connections as soon as they join. Use Video Wall to spread one desktop across several devices.",
            bullets: WALL_BULLETS,
            note: None,
        },
        _ => TourStep {
            eyebrow: "DIAGNOSTICS & TROUBLESHOOT",
            title: "Check, fix and finish",
            body: "Diagnostics gathers system information, security software and optional runtime logs. Troubleshoot runs a quick health check.",
            bullets: DIAG_BULLETS,
            note: Some("You're ready to share. Press Finish, then open Connect a Viewer whenever you need the address and steps again."),
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TourAction {
    Next,
    Back,
    Skip,
    Goto(usize),
    Copy,
    OpenViewer,
}

pub fn ui(ctx: &Context, state: &mut State) {
    if !state.tour_active {
        return;
    }
    let step_idx = state.tour_step.min(TOUR_STEPS - 1);
    let step = step_info(step_idx);
    let is_last = step_idx + 1 >= TOUR_STEPS;

    let mut action: Option<TourAction> = None;

    // Keyboard: Esc skips, arrows move, Enter advances.
    ctx.input(|i| {
        if i.key_pressed(Key::Escape) {
            action = Some(TourAction::Skip);
        } else if i.key_pressed(Key::Enter) || i.key_pressed(Key::ArrowRight) {
            action = Some(TourAction::Next);
        } else if i.key_pressed(Key::ArrowLeft) {
            action = Some(TourAction::Back);
        }
    });

    let screen = ctx.screen_rect();
    egui::Area::new(Id::new("tour_backdrop"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 168));
        });

    let host = crate::backend::hostname();
    let ip = crate::backend::primary_ipv4();
    let password_line = if state.encryption_enabled {
        format!("{}  ·  required", state.password)
    } else {
        "Not required — protection is OFF".to_string()
    };
    let server_line = if state.server_link_error.is_some() {
        "Viewer link unavailable - port 28252 may be in use"
    } else if state.effective_server_running() {
        "Server ON"
    } else {
        "Server OFF - turn it ON first"
    };
    let card_width = (screen.width() * 0.66).clamp(400.0, 620.0);

    egui::Area::new(Id::new("tour_card"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            Frame::none()
                .fill(BG_CARD)
                .stroke(Stroke::new(1.5, ACCENT))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(card_width);
                    draw_card(ui, state, step_idx, &step, is_last, &host, &ip, &password_line, &server_line, &mut action);
                });
        });

    match action {
        Some(TourAction::Next) => state.tour_next(),
        Some(TourAction::Back) => state.tour_back(),
        Some(TourAction::Skip) => state.finish_tour(),
        Some(TourAction::Goto(i)) => state.tour_goto(i),
        Some(TourAction::Copy) => {
            ui_copy_details(ctx, state);
        }
        Some(TourAction::OpenViewer) => {
            super::connect::open_viewer_app(state);
        }
        None => {}
    }
}

fn ui_copy_details(ctx: &Context, state: &mut State) {
    ctx.copy_text(super::connect::connection_details_text(state));
    state.notice = Some(Notice::ok("Connection details copied to the clipboard."));
}

fn draw_card(
    ui: &mut Ui,
    state: &mut State,
    step_idx: usize,
    step: &TourStep,
    is_last: bool,
    host: &str,
    ip: &str,
    password_line: &str,
    server_line: &str,
    action: &mut Option<TourAction>,
) {
    // Header: tour label, step count and clickable progress dots.
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("FIRST-RUN TOUR")
                .size(11.0)
                .strong()
                .color(ACCENT_BRIGHT),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!("STEP {} OF {}", step_idx + 1, TOUR_STEPS))
                .size(10.5)
                .color(TEXT_MUTED),
        );
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            for i in (0..TOUR_STEPS).rev() {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::click());
                let c = rect.center();
                if i == step_idx {
                    let pill = egui::Rect::from_center_size(c, Vec2::new(15.0, 6.0));
                    ui.painter()
                        .rect_filled(pill, CornerRadius::same(3), ACCENT_BRIGHT);
                } else if i < step_idx {
                    ui.painter().circle_filled(c, 3.0, ACCENT);
                } else {
                    ui.painter().circle_stroke(c, 3.0, Stroke::new(1.2, TEXT_MUTED));
                }
                if resp.clicked() {
                    *action = Some(TourAction::Goto(i));
                }
            }
        });
    });

    ui.add_space(6.0);
    ui.label(
        RichText::new(step.eyebrow)
            .size(11.0)
            .strong()
            .color(ACCENT),
    );
    ui.add_space(1.0);
    ui.add(
        Label::new(
            RichText::new(step.title)
                .size(20.0)
                .strong()
                .color(TEXT_TITLE),
        )
        .wrap(),
    );
    ui.add_space(3.0);
    ui.add(Label::new(RichText::new(step.body).size(12.5).color(TEXT_SECONDARY)).wrap());

    if step_idx == 2 {
        ui.add_space(8.0);
        Frame::none()
            .fill(BG_CARD_SOFT)
            .stroke(Stroke::new(1.0, BORDER_SOFT))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("ADDRESS")
                                .size(9.5)
                                .strong()
                                .color(TEXT_MUTED),
                        );
                        ui.label(
                            RichText::new(format!("{ip}:{TCP_PORT}"))
                                .size(17.0)
                                .strong()
                                .monospace()
                                .color(TEXT_TITLE),
                        );
                    });
                    ui.add_space(14.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("PASSWORD")
                                .size(9.5)
                                .strong()
                                .color(TEXT_MUTED),
                        );
                        ui.label(
                            RichText::new(password_line)
                                .size(12.5)
                                .monospace()
                                .color(if state.encryption_enabled {
                                    ACCENT_BRIGHT
                                } else {
                                    TEXT_SECONDARY
                                }),
                        );
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "This PC: {host}  ·  same PC address: 127.0.0.1  ·  {server_line}"
                    ))
                    .size(10.5)
                    .color(TEXT_MUTED),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if accent_button(ui, "Copy details").clicked() {
                        *action = Some(TourAction::Copy);
                    }
                    if action_button(ui, "Open Display Viewer").clicked() {
                        *action = Some(TourAction::OpenViewer);
                    }
                });
            });
        ui.add_space(6.0);
        ui.add(
            Label::new(
                RichText::new(
                    "In the viewer: click \"Scan for consoles\" and pick this PC, or type the address above into \"Console address\". Enter the password only when protection is ON, then click Connect.",
                )
                .size(11.5)
                .color(TEXT_SECONDARY),
            )
            .wrap(),
        );
    } else {
        ui.add_space(8.0);
        let bullets = step.bullets;
        for b in bullets {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 18.0), Sense::hover());
                let c = rect.center();
                ui.painter().circle_filled(c, 6.0, Color32::from_rgb(16, 62, 24));
                ui.painter().circle_filled(c, 2.5, ACCENT_BRIGHT);
                ui.add_space(2.0);
                ui.add(
                    Label::new(RichText::new(*b).size(12.0).color(TEXT_PRIMARY)).wrap(),
                );
            });
            ui.add_space(2.0);
        }
    }

    if let Some(note) = step.note {
        ui.add_space(6.0);
        ui.add(Label::new(RichText::new(note).size(11.5).color(OK)).wrap());
    }

    ui.add_space(10.0);
    let (line, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(line, 0.0, BORDER_SOFT);
    ui.add_space(6.0);

    ui.horizontal(|ui| {
        if action_button(ui, "Skip tour").clicked() {
            *action = Some(TourAction::Skip);
        }
        ui.label(
            RichText::new("Esc skips · Left/Right move · Enter next")
                .size(10.0)
                .color(TEXT_MUTED),
        );
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            let next_label = if is_last { "Finish" } else { "Next" };
            if accent_button(ui, next_label).clicked() {
                *action = Some(TourAction::Next);
            }
            if step_idx > 0 && action_button(ui, "Back").clicked() {
                *action = Some(TourAction::Back);
            }
        });
    });
}
