use egui::{Color32, FontFamily, FontId, Stroke, TextStyle, Visuals};

// Palette recovered from the original console (MainWindow.xaml / SCRightPanel*.xaml)
pub const BG_WINDOW: Color32 = Color32::from_rgb(3, 25, 3);
pub const BG_MAIN: Color32 = Color32::from_rgb(4, 22, 4);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(2, 18, 2);
pub const BG_CARD: Color32 = Color32::from_rgb(8, 36, 12);
pub const BG_CARD_SOFT: Color32 = Color32::from_rgb(6, 29, 9);
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(13, 52, 19);
pub const BG_INPUT: Color32 = Color32::from_rgb(3, 18, 5);
pub const BORDER: Color32 = Color32::from_rgb(1, 120, 40); // #017828
pub const BORDER_SOFT: Color32 = Color32::from_rgb(20, 78, 30);
pub const HEADER_BG: Color32 = Color32::from_rgb(1, 120, 40); // #017828
pub const HEADER_BG_DARK: Color32 = Color32::from_rgb(1, 92, 32);
pub const ACCENT: Color32 = Color32::from_rgb(54, 176, 54); // #36B036
pub const ACCENT_BRIGHT: Color32 = Color32::from_rgb(108, 191, 130); // #6CBF82
pub const NAV_ROOT: Color32 = Color32::from_rgb(0, 148, 49); // #009431 (SCTreeView.ItemInitialize)
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(224, 239, 228);
pub const TEXT_TITLE: Color32 = Color32::from_rgb(181, 220, 190); // #B5DCBE
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(176, 179, 177); // #B0B3B1
pub const TEXT_MUTED: Color32 = Color32::from_rgb(120, 146, 126);
pub const WARN: Color32 = Color32::from_rgb(236, 184, 82);
pub const ERROR: Color32 = Color32::from_rgb(238, 112, 99);
pub const OK: Color32 = Color32::from_rgb(108, 191, 130);

pub const WALL_FILL: Color32 = Color32::from_rgb(16, 44, 23); // #102C17
pub const WALL_STROKE: Color32 = Color32::from_rgb(251, 253, 251); // #FBFDFB
pub const CLIENT_CONNECTED_FILL: Color32 = Color32::from_rgb(0, 128, 0); // #008000
pub const CLIENT_DISCONNECTED_FILL: Color32 = Color32::from_rgb(105, 105, 105); // DimGray
/// `SCUtil.StatusBarSet` (0x06000153 @ 0x410a5c) sets footer dots to WPF Colors.LightGreen / DimGray.
pub const FOOTER_LIT: Color32 = Color32::from_rgb(144, 238, 144); // LightGreen
pub const FOOTER_DIM: Color32 = Color32::from_rgb(105, 105, 105); // DimGray

pub fn setup_style(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.window_fill = BG_CARD;
    visuals.panel_fill = BG_MAIN;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.extreme_bg_color = BG_INPUT;
    visuals.faint_bg_color = BG_CARD_SOFT;
    visuals.code_bg_color = BG_INPUT;
    visuals.selection.bg_fill = Color32::from_rgb(22, 96, 38);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT_BRIGHT);
    visuals.hyperlink_color = ACCENT_BRIGHT;
    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SOFT);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(12, 48, 18);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(10, 40, 15);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_SOFT);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.hovered.bg_fill = BG_CARD_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_CARD_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.active.bg_fill = Color32::from_rgb(21, 92, 34);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(21, 92, 34);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.open.bg_fill = Color32::from_rgb(16, 62, 24);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = egui::CornerRadius::same(10);
    visuals.popup_shadow = egui::epaint::Shadow::NONE;
    visuals.window_shadow = egui::epaint::Shadow::NONE;

    ctx.set_theme(egui::ThemePreference::Dark);
    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.interact_size.y = 24.0;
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
    let style = style.clone();
    ctx.all_styles_mut(move |s| *s = style.clone());
}
