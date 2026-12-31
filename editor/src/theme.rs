// Colors, fonts, icons and the small pieces that several panels share.
use crate::warp;
use egui_macroquad::egui::{self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Response, Sense, Stroke, TextStyle, Ui, vec2};
pub use egui_phosphor::fill as icon;

// the colors of the logo, and pink for the glitches
pub const GLOW: Color32 = Color32::from_rgb(77, 225, 255);
pub const ACCENT: Color32 = Color32::from_rgb(122, 77, 255);
pub const PINK: Color32 = Color32::from_rgb(255, 60, 170);

pub const SELECTED: Color32 = Color32::from_rgb(80, 54, 164);
pub const DARK: Color32 = Color32::from_rgb(18, 20, 28);
pub const PANEL: Color32 = Color32::from_rgb(29, 32, 42);
pub const HEADER: Color32 = Color32::from_rgb(40, 44, 58);
pub const BUTTON: Color32 = Color32::from_rgb(49, 54, 71);
pub const HOVER: Color32 = Color32::from_rgb(63, 69, 92);
pub const TEXT: Color32 = Color32::from_rgb(210, 214, 226);
pub const DIM: Color32 = Color32::from_rgb(141, 147, 166);
pub const FOLDER: Color32 = Color32::from_rgb(104, 82, 200);
pub const ERROR: Color32 = Color32::from_rgb(240, 100, 95);
pub const X_AXIS: Color32 = Color32::from_rgb(235, 85, 85);
pub const Y_AXIS: Color32 = Color32::from_rgb(120, 200, 90);

pub fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Fill);
    // the Windows system font if it's there, otherwise the one that comes with egui
    if let Ok(bytes) = std::fs::read("C:/Windows/Fonts/segoeui.ttf") {
        fonts.font_data.insert("system".into(), FontData::from_owned(bytes).into());
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "system".into());
    }
    ctx.set_fonts(fonts);

    ctx.options_mut(|options| options.zoom_with_keyboard = false);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = DARK;
    visuals.faint_bg_color = Color32::from_rgb(34, 37, 49);
    visuals.selection.bg_fill = SELECTED;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.hyperlink_color = GLOW;
    visuals.indent_has_left_vline = false;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, DARK);
    visuals.widgets.noninteractive.fg_stroke.color = TEXT;
    visuals.widgets.inactive.fg_stroke.color = TEXT;
    visuals.widgets.inactive.weak_bg_fill = BUTTON;
    visuals.widgets.inactive.bg_fill = BUTTON;
    visuals.widgets.hovered.weak_bg_fill = HOVER;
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
        style.spacing.item_spacing = vec2(6.0, 5.0);
        style.spacing.button_padding = vec2(6.0, 2.0);
        style.spacing.interact_size.y = 20.0;
    });
}

// one line of a list, as wide as the panel
pub fn list_row(ui: &mut Ui, selected: bool, text: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 21.0), Sense::click());
    if selected || response.hovered() {
        warp::cut_box(ui.painter(), rect, 6.0, if selected { SELECTED } else { HEADER }, Stroke::NONE);
    }
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let color = if selected { Color32::WHITE } else { ui.visuals().text_color() };
    let place = rect.left_center() + vec2(8.0, 0.0);
    let strength = warp::strength(ui, &response);
    if selected || strength > 0.05 {
        warp::text(&painter, place, Align2::LEFT_CENTER, text, 13.0, color, strength * 0.6);
    } else {
        painter.text(place, Align2::LEFT_CENTER, text, FontId::proportional(13.0), color);
    }
    response
}
