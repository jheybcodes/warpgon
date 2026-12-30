use egui_macroquad::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle};

pub const ACCENT: Color32 = Color32::from_rgb(64, 132, 246);
pub const PANEL: Color32 = Color32::from_rgb(37, 38, 42);
pub const DARK: Color32 = Color32::from_rgb(27, 28, 31);
pub const DIM: Color32 = Color32::from_rgb(140, 143, 150);
pub const ERROR: Color32 = Color32::from_rgb(240, 100, 95);
pub const X_AXIS: Color32 = Color32::from_rgb(235, 85, 85);
pub const Y_AXIS: Color32 = Color32::from_rgb(120, 200, 90);

pub fn apply(ctx: &egui::Context) {
    // the Windows system font if it's there, otherwise the one that comes with egui
    if let Ok(bytes) = std::fs::read("C:/Windows/Fonts/segoeui.ttf") {
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert("system".into(), FontData::from_owned(bytes).into());
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "system".into());
        ctx.set_fonts(fonts);
    }

    ctx.options_mut(|options| options.zoom_with_keyboard = false);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = DARK;
    visuals.faint_bg_color = Color32::from_rgb(43, 44, 49);
    visuals.selection.bg_fill = Color32::from_rgb(42, 88, 165);
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.hyperlink_color = ACCENT;
    let border = Stroke::new(1.0_f32, Color32::from_rgb(20, 21, 23));
    visuals.widgets.noninteractive.bg_stroke = border;
    visuals.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(205, 207, 212);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(54, 56, 62);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(54, 56, 62);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(68, 71, 79);
    visuals.widgets.active.weak_bg_fill = ACCENT;
    for widget in [&mut visuals.widgets.inactive, &mut visuals.widgets.hovered, &mut visuals.widgets.active, &mut visuals.widgets.open] {
        widget.corner_radius = CornerRadius::same(3);
    }
    ctx.set_visuals(visuals);

    ctx.style_mut(|style| {
        style.text_styles.insert(TextStyle::Body, FontId::proportional(13.0));
        style.text_styles.insert(TextStyle::Button, FontId::proportional(13.0));
        style.text_styles.insert(TextStyle::Small, FontId::proportional(11.0));
        style.text_styles.insert(TextStyle::Heading, FontId::proportional(15.0));
        style.spacing.item_spacing = egui::vec2(6.0, 5.0);
        style.spacing.interact_size.y = 20.0;
    });
}
