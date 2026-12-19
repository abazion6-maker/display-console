use egui::{Color32, FontFamily, FontId, Stroke, TextStyle, Visuals};

// HKM DISPLAY CONSOLE — Cobalt & Midnight Slate Brand Palette
pub const BG_WINDOW: Color32 = Color32::from_rgb(7, 13, 24); // #070D18
pub const BG_MAIN: Color32 = Color32::from_rgb(9, 17, 31); // #09111F
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(6, 12, 22); // #060C16
pub const BG_CARD: Color32 = Color32::from_rgb(13, 25, 45); // #0D192D
pub const BG_CARD_SOFT: Color32 = Color32::from_rgb(11, 21, 38); // #0B1526
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(20, 39, 70); // #142746
pub const BG_INPUT: Color32 = Color32::from_rgb(6, 14, 27); // #060E1B

pub const BORDER: Color32 = Color32::from_rgb(37, 99, 235); // #2563EB
pub const BORDER_SOFT: Color32 = Color32::from_rgb(28, 49, 84); // #1C3154
pub const HEADER_BG: Color32 = Color32::from_rgb(15, 39, 82); // #0F2752
pub const HEADER_BG_DARK: Color32 = Color32::from_rgb(10, 26, 56); // #0A1A38

pub const ACCENT: Color32 = Color32::from_rgb(37, 99, 235); // #2563EB (Primary HKM Blue)
pub const ACCENT_BRIGHT: Color32 = Color32::from_rgb(56, 189, 248); // #38BDF8 (Electric Sky Blue)
pub const NAV_ROOT: Color32 = Color32::from_rgb(96, 165, 250); // #60A5FA (Royal Sky)

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(232, 240, 254); // #E8F0FE
pub const TEXT_TITLE: Color32 = Color32::from_rgb(191, 219, 254); // #BFDBFE
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(154, 173, 201); // #9AADC9
pub const TEXT_MUTED: Color32 = Color32::from_rgb(100, 118, 148); // #647694

pub const WARN: Color32 = Color32::from_rgb(245, 158, 11); // #F59E0B
pub const ERROR: Color32 = Color32::from_rgb(248, 113, 113); // #F87171
pub const OK: Color32 = Color32::from_rgb(56, 189, 248); // #38BDF8

pub const WALL_FILL: Color32 = Color32::from_rgb(11, 28, 56); // #0B1C38
pub const WALL_STROKE: Color32 = Color32::from_rgb(96, 165, 250); // #60A5FA
pub const CLIENT_CONNECTED_FILL: Color32 = Color32::from_rgb(29, 78, 216); // #1D4ED8
pub const CLIENT_DISCONNECTED_FILL: Color32 = Color32::from_rgb(51, 65, 85); // #334155

pub const FOOTER_LIT: Color32 = Color32::from_rgb(56, 189, 248); // #38BDF8
pub const FOOTER_DIM: Color32 = Color32::from_rgb(71, 85, 105); // #475569

/// Unified 64x64 HKM brand icon for desktop OS window/taskbar chrome.
pub fn hkm_window_icon() -> egui::IconData {
    egui::IconData {
        rgba: include_bytes!("../assets/hkm_icon_64.rgba").to_vec(),
        width: 64,
        height: 64,
    }
}

/// Unified 128x128 HKM brand logo texture for desktop app headers.
pub fn hkm_header_color_image() -> egui::ColorImage {
    let raw = include_bytes!("../assets/hkm_icon_128.rgba");
    egui::ColorImage::from_rgba_unmultiplied([128, 128], raw)
}

pub fn setup_style(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.window_fill = BG_CARD;
    visuals.panel_fill = BG_MAIN;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.extreme_bg_color = BG_INPUT;
    visuals.faint_bg_color = BG_CARD_SOFT;
    visuals.code_bg_color = BG_INPUT;
    visuals.selection.bg_fill = Color32::from_rgb(29, 78, 216);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_BRIGHT);
    visuals.hyperlink_color = ACCENT_BRIGHT;
    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SOFT);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(17, 34, 62);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(14, 28, 52);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SOFT);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.bg_fill = BG_CARD_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_CARD_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_BRIGHT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.bg_fill = Color32::from_rgb(29, 78, 216);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(29, 78, 216);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_BRIGHT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.open.bg_fill = Color32::from_rgb(20, 42, 78);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.window_corner_radius = egui::CornerRadius::same(12);
    visuals.popup_shadow = egui::epaint::Shadow::NONE;
    visuals.window_shadow = egui::epaint::Shadow::NONE;

    ctx.set_theme(egui::ThemePreference::Dark);
    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(11.0, 6.0);
    style.spacing.interact_size.y = 26.0;
    style.spacing.scroll = egui::style::ScrollStyle::thin();
    style.text_styles.insert(
        TextStyle::Body,
        FontId::new(13.5, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(13.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(11.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(20.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(12.5, FontFamily::Monospace),
    );
    ctx.all_styles_mut(move |s| *s = style.clone());
}
