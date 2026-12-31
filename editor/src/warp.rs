// The warp look: glitchy pictures, cut corners and the logo. Only for show, nothing else depends on it.
use crate::theme;
use egui_macroquad::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Response, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::f32::consts::TAU;

const SLICES: usize = 7;

// how much something glitches: it flickers while the mouse is on it, and is 0 otherwise
pub fn strength(ui: &Ui, response: &Response) -> f32 {
    if !response.hovered() {
        return 0.0;
    }
    // changes 7 times a second. It starts over at 100, because f32 can't count in small steps from a huge number
    let tick = ((ui.input(|input| input.time) * 7.0).floor() % 100.0) as f32;
    0.5 + 0.4 * (tick * 2.7).sin().abs()
}

// Draws something three times: a cyan copy to the left, a pink copy to the right, and the real one on top.
// While it glitches, the real one is also cut into slices that jump sideways.
// `draw` gets how far to move, and the color of the copy (None for the real one)
pub fn glitch(painter: &Painter, area: Rect, strength: f32, draw: impl Fn(&Painter, Vec2, Option<Color32>)) {
    let still = (area.height() * 0.03).clamp(0.7, 2.0); // less on small text, so it stays easy to read
    let split = vec2(still + strength * 5.0, 0.0);
    draw(painter, -split, Some(theme::GLOW.gamma_multiply(0.75)));
    draw(painter, split, Some(theme::PINK.gamma_multiply(0.75)));
    if strength < 0.05 {
        draw(painter, Vec2::ZERO, None);
        return;
    }
    let height = area.height() / SLICES as f32;
    for i in 0..SLICES {
        let top = area.top() + i as f32 * height;
        let slice = Rect::from_min_max(pos2(area.left() - 12.0, top), pos2(area.right() + 12.0, top + height));
        // every slice jumps to a new place when the strength changes
        let jump = (i as f32 * 12.9 + strength * 40.0).sin() * strength * 7.0;
        draw(&painter.with_clip_rect(slice.intersect(painter.clip_rect())), vec2(jump, 0.0), None);
    }
}

// text or an icon with the glitch look
pub fn text(painter: &Painter, place: Pos2, align: Align2, text: &str, size: f32, color: Color32, strength: f32) {
    let font = FontId::proportional(size);
    let area = align.anchor_size(place, painter.layout_no_wrap(text.into(), font.clone(), color).size());
    glitch(painter, area, strength, |painter, offset, copy| {
        painter.text(place + offset, align, text, font.clone(), copy.unwrap_or(color));
    });
}

// a box with two of its corners cut off
pub fn cut_box(painter: &Painter, area: Rect, cut: f32, fill: Color32, border: Stroke) {
    let points = vec![
        area.left_top(),
        area.right_top() - vec2(cut, 0.0),
        area.right_top() + vec2(0.0, cut),
        area.right_bottom(),
        area.left_bottom() + vec2(cut, 0.0),
        area.left_bottom() - vec2(0.0, cut),
    ];
    painter.add(Shape::convex_polygon(points, fill, border));
}

// a panel's title
pub fn title(ui: &mut Ui, picture: &str, name: &str) {
    let (rect, response) = ui.allocate_exact_size(vec2(110.0, 20.0), egui::Sense::hover());
    let strength = strength(ui, &response);
    text(ui.painter(), rect.left_center() + vec2(2.0, 0.0), Align2::LEFT_CENTER, &format!("{picture}  {name}"), 13.0, Color32::WHITE, strength);
}

// three hexagons, each smaller and turned further
pub fn logo(painter: &Painter, center: Pos2, size: f32) {
    let hexagon = |size: f32, turn: f32| (0..6).map(|i| center + Vec2::angled(turn + (i as f32 + 0.5) / 6.0 * TAU) * size).collect();
    painter.add(Shape::closed_line(hexagon(size, 0.0), Stroke::new(size * 0.17, theme::GLOW)));
    painter.add(Shape::closed_line(hexagon(size * 0.61, 0.35), Stroke::new(size * 0.14, theme::ACCENT)));
    painter.add(Shape::convex_polygon(hexagon(size * 0.3, 0.7), Color32::WHITE, Stroke::NONE));
}
