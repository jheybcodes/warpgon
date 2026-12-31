// The middle of the window: looking around the scene, and selecting, moving and resizing objects.
use crate::app::App;
use crate::project::{File, FileKind};
use crate::theme;
use egui_macroquad::egui::{self, Align2, Color32, CursorIcon, FontId, PointerButton, Pos2, Sense, Stroke, StrokeKind};
use macroquad::prelude::*;
use warpgon::camera::Camera;
use warpgon::graphics;
use warpgon::scene::{Object, Script};

const ARROW: f32 = 64.0; // length of the move arrows on screen
const GRAB: f32 = 9.0; // how close to a handle the mouse has to be

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Hand,
    Move,
    Scale,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    // which directions it can go
    Move { x: bool, y: bool },
    // which sides are dragged: -1 is left or top, 1 is right or bottom, 0 is neither
    Scale { x: i32, y: i32 },
}

pub struct Drag {
    action: Action,
    from: Vec2,    // where the mouse was, in the scene
    start: Object, // the object before the drag
}

// the eight resize handles
const HANDLES: [(i32, i32); 8] = [(-1, -1), (1, -1), (-1, 1), (1, 1), (0, -1), (0, 1), (-1, 0), (1, 0)];

impl App {
    pub fn to_screen(&self, x: f32, y: f32) -> Pos2 {
        self.area.center() + egui::vec2(x - self.camera.x, y - self.camera.y) * self.camera.zoom
    }

    pub fn to_scene(&self, point: Pos2) -> Vec2 {
        let offset = (point - self.area.center()) / self.camera.zoom;
        vec2(self.camera.x + offset.x, self.camera.y + offset.y)
    }

    fn on_screen(&self, object: &Object) -> egui::Rect {
        let half = vec2(object.width, object.height) / 2.0;
        egui::Rect::from_two_pos(
            self.to_screen(object.x - half.x, object.y - half.y),
            self.to_screen(object.x + half.x, object.y + half.y),
        )
    }

    // fits a part of the scene into the viewport
    fn frame_area(&mut self, x: f32, y: f32, width: f32, height: f32) {
        self.camera.x = x;
        self.camera.y = y;
        let zoom = (self.area.width() / width.max(1.0)).min(self.area.height() / height.max(1.0));
        self.camera.zoom = (zoom * 0.85).clamp(0.05, 8.0);
    }

    pub fn frame_view(&mut self) {
        let (width, height) = (self.scene.view_width, self.scene.view_height);
        self.frame_area(width / 2.0, height / 2.0, width, height);
        self.framed = Some([self.camera.x, self.camera.y, self.camera.zoom]);
    }

    pub fn focus_selected(&mut self) {
        match self.selected.map(|i| self.scene.objects[i].clone()) {
            Some(o) => self.frame_area(o.x, o.y, o.width * 3.0, o.height * 3.0),
            None => self.frame_view(),
        }
    }

    fn snapped(&self, value: f32) -> f32 {
        if self.snap && self.grid > 0.0 { (value / self.grid).round() * self.grid } else { value.round() }
    }

    fn topmost(&self, point: Vec2) -> Option<usize> {
        self.scene.objects.iter().rposition(|o| {
            o.visible && (point.x - o.x).abs() <= o.width / 2.0 && (point.y - o.y).abs() <= o.height / 2.0
        })
    }

    // what you'd grab on the selected object at this point of the screen
    fn grab(&self, point: Pos2) -> Option<Action> {
        let rect = self.on_screen(&self.scene.objects[self.selected?]);
        match self.tool {
            Tool::Hand => None,
            Tool::Move => {
                let from_center = point - rect.center();
                if from_center.x.abs() < GRAB && from_center.y.abs() < GRAB {
                    Some(Action::Move { x: true, y: true })
                } else if (0.0..ARROW + GRAB).contains(&from_center.x) && from_center.y.abs() < GRAB {
                    Some(Action::Move { x: true, y: false })
                } else if (0.0..ARROW + GRAB).contains(&-from_center.y) && from_center.x.abs() < GRAB {
                    Some(Action::Move { x: false, y: true })
                } else {
                    None
                }
            }
            Tool::Scale => HANDLES
                .into_iter()
                .find(|&(x, y)| handle(rect, x, y).distance(point) < GRAB)
                .map(|(x, y)| Action::Scale { x, y }),
        }
    }

    pub fn viewport(&mut self, ui: &mut egui::Ui) {
        let resized = self.area.size() != ui.max_rect().size();
        self.area = ui.max_rect();
        if resized && self.framed == Some([self.camera.x, self.camera.y, self.camera.zoom]) {
            self.view_ready = false; // nobody has looked around yet, so keep the whole view visible
        }
        if !self.view_ready && ui.ctx().pixels_per_point() == screen_dpi_scale() {
            self.view_ready = true;
            self.frame_view();
        }
        let response = ui.interact(self.area, ui.id().with("viewport"), Sense::click_and_drag());
        let painter = ui.painter_at(self.area);
        if self.playing.is_some() {
            return;
        }

        self.look_around(ui, &response);
        self.edit(ui, &response);

        if let Some(file) = response.dnd_release_payload::<File>().filter(|file| file.kind != FileKind::Scene) {
            if let Some(point) = ui.input(|input| input.pointer.latest_pos()) {
                let point = self.to_scene(point);
                let (x, y) = (self.snapped(point.x), self.snapped(point.y));
                match self.topmost(point).filter(|_| file.kind == FileKind::Script) {
                    // a script goes on the object it's dropped on
                    Some(i) => {
                        self.scene.objects[i].script = Some(Script { file: file.name.clone(), ..Default::default() });
                        self.selected = Some(i);
                    }
                    None => self.add_asset(&file.name, x, y),
                }
            }
        }
        self.paint(&painter);

        if self.scene.objects.is_empty() {
            painter.text(
                self.area.center(),
                Align2::CENTER_CENTER,
                "Empty scene\nDrop images or sounds into the window to import them, then drag them here",
                FontId::proportional(15.0),
                Color32::from_white_alpha(130),
            );
        }
    }

    fn look_around(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let hand = self.tool == Tool::Hand && response.dragged_by(PointerButton::Primary);
        if hand || response.dragged_by(PointerButton::Middle) || response.dragged_by(PointerButton::Secondary) {
            let moved = response.drag_delta() / self.camera.zoom;
            self.camera.x -= moved.x;
            self.camera.y -= moved.y;
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        if let Some(mouse) = response.hover_pos() {
            let scroll = ui.input(|input| input.raw_scroll_delta.y);
            if scroll != 0.0 {
                // keep the point under the mouse where it is
                let before = self.to_scene(mouse);
                self.camera.zoom = (self.camera.zoom * 1.15_f32.powf(scroll.signum())).clamp(0.05, 32.0);
                let after = self.to_scene(mouse);
                self.camera.x += before.x - after.x;
                self.camera.y += before.y - after.y;
            }
        }
    }

    fn edit(&mut self, ui: &egui::Ui, response: &egui::Response) {
        if self.tool == Tool::Hand {
            return;
        }
        if response.clicked() {
            if let Some(mouse) = response.interact_pointer_pos() {
                if self.grab(mouse).is_none() {
                    self.selected = self.topmost(self.to_scene(mouse));
                }
            }
        }

        if response.drag_started_by(PointerButton::Primary) {
            if let Some(mouse) = ui.input(|input| input.pointer.press_origin()) {
                let point = self.to_scene(mouse);
                let mut action = self.grab(mouse);
                if action.is_none() {
                    self.selected = self.topmost(point);
                    action = self.selected.map(|_| Action::Move { x: true, y: true });
                }
                if let (Some(action), Some(i)) = (action, self.selected) {
                    self.drag = Some(Drag { action, from: point, start: self.scene.objects[i].clone() });
                }
            }
        }

        if !ui.input(|input| input.pointer.primary_down()) {
            self.drag = None;
        }
        if let (Some(drag), Some(mouse)) = (&self.drag, response.interact_pointer_pos()) {
            let moved = self.to_scene(mouse) - drag.from;
            let keep_shape = ui.input(|input| input.modifiers.shift);
            let object = self.dragged(&drag.start, drag.action, moved, keep_shape);
            if let Some(i) = self.selected {
                self.scene.objects[i] = object;
            }
        }

        if let Some(mouse) = response.hover_pos() {
            let icon = match self.drag.as_ref().map(|drag| drag.action).or(self.grab(mouse)) {
                Some(Action::Move { .. }) => CursorIcon::Move,
                Some(Action::Scale { x: 0, .. }) => CursorIcon::ResizeVertical,
                Some(Action::Scale { y: 0, .. }) => CursorIcon::ResizeHorizontal,
                Some(Action::Scale { x, y }) if x == y => CursorIcon::ResizeNwSe,
                Some(Action::Scale { .. }) => CursorIcon::ResizeNeSw,
                None => CursorIcon::Default,
            };
            ui.ctx().set_cursor_icon(icon);
        }
    }

    // the object after dragging it this far
    fn dragged(&self, start: &Object, action: Action, moved: Vec2, keep_shape: bool) -> Object {
        let mut object = start.clone();
        match action {
            Action::Move { x, y } => {
                // the top left corner lands on the grid
                if x {
                    object.x = self.snapped(start.x + moved.x - start.width / 2.0) + start.width / 2.0;
                }
                if y {
                    object.y = self.snapped(start.y + moved.y - start.height / 2.0) + start.height / 2.0;
                }
            }
            Action::Scale { x, y } => {
                let shape = start.width / start.height;
                (object.x, object.width) = self.stretched(start.x, start.width, x, moved.x);
                (object.y, object.height) = self.stretched(start.y, start.height, y, moved.y);
                if keep_shape && x != 0 && y != 0 {
                    object.height = (object.width / shape).max(1.0);
                    // the opposite corner stays where it was
                    object.y = start.y - y as f32 * (start.height - object.height) / 2.0;
                }
            }
        }
        object
    }

    // moves one side and leaves the opposite one alone. Gives the new center and size
    fn stretched(&self, center: f32, size: f32, side: i32, moved: f32) -> (f32, f32) {
        if side == 0 {
            return (center, size);
        }
        let side = side as f32;
        let fixed = center - side * size / 2.0;
        let edge = self.snapped(center + side * size / 2.0 + moved);
        let size = ((edge - fixed) * side).max(1.0);
        (fixed + side * size / 2.0, size)
    }

    // outlines and handles, on top of the scene
    fn paint(&self, painter: &egui::Painter) {
        let view = egui::Rect::from_two_pos(self.to_screen(0.0, 0.0), self.to_screen(self.scene.view_width, self.scene.view_height));
        painter.rect_stroke(view, 0.0, Stroke::new(1.0_f32, Color32::from_white_alpha(110)), StrokeKind::Outside);
        painter.text(
            view.left_top() - egui::vec2(0.0, 4.0),
            Align2::LEFT_BOTTOM,
            format!("Game view {} x {}", self.scene.view_width, self.scene.view_height),
            FontId::proportional(11.0),
            Color32::from_white_alpha(130),
        );

        // objects you can't see in the game still need to be found here
        for object in &self.scene.objects {
            if object.visible && object.sprite.is_none() && object.color.is_none() {
                let rect = self.on_screen(object);
                painter.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, Color32::from_rgb(110, 170, 220)), StrokeKind::Inside);
                painter.text(rect.center(), Align2::CENTER_CENTER, &object.name, FontId::proportional(11.0), Color32::from_rgb(150, 200, 240));
            }
        }

        let Some(i) = self.selected else { return };
        let rect = self.on_screen(&self.scene.objects[i]);
        painter.rect_stroke(rect, 0.0, Stroke::new(1.5_f32, theme::GLOW), StrokeKind::Outside);
        match self.tool {
            Tool::Hand => {}
            Tool::Move => {
                let center = rect.center();
                for (direction, color) in [(egui::vec2(1.0, 0.0), theme::X_AXIS), (egui::vec2(0.0, -1.0), theme::Y_AXIS)] {
                    let tip = center + direction * ARROW;
                    let side = direction.rot90() * 5.0;
                    painter.line_segment([center, tip], Stroke::new(2.0_f32, color));
                    painter.add(egui::Shape::convex_polygon(vec![tip + direction * 11.0, tip + side, tip - side], color, Stroke::NONE));
                }
                let square = egui::Rect::from_center_size(center, egui::Vec2::splat(9.0));
                painter.rect_filled(square, 1.0, Color32::WHITE);
            }
            Tool::Scale => {
                for (x, y) in HANDLES {
                    let square = egui::Rect::from_center_size(handle(rect, x, y), egui::Vec2::splat(8.0));
                    painter.rect_filled(square, 1.0, Color32::WHITE);
                    painter.rect_stroke(square, 1.0, Stroke::new(1.0_f32, theme::GLOW), StrokeKind::Outside);
                }
            }
        }
    }

    // the scene itself, under the panels
    pub fn draw_viewport(&self) {
        let area = Rect::new(self.area.min.x, self.area.min.y, self.area.width(), self.area.height());
        if !self.area.is_positive() {
            return;
        }
        let (view_width, view_height) = (self.scene.view_width, self.scene.view_height);
        let [r, g, b] = self.scene.background;
        let background = Color::from_rgba(r, g, b, 255);

        if let Some(playing) = &self.playing {
            // as big as fits, without changing the shape
            let zoom = (area.w / view_width).min(area.h / view_height);
            let (w, h) = (view_width * zoom, view_height * zoom);
            let screen = Rect::new(area.x + (area.w - w) / 2.0, area.y + (area.h - h) / 2.0, w, h);
            let (x, y) = playing.runtime.camera();
            Camera { x, y, zoom }.begin_in(screen);
            draw_rectangle(x - view_width / 2.0, y - view_height / 2.0, view_width, view_height, background);
            playing.runtime.draw(&self.assets);
            return;
        }

        self.camera.begin_in(area);
        draw_rectangle(0.0, 0.0, view_width, view_height, background);
        if self.show_grid {
            self.draw_grid();
        }
        for object in self.scene.objects.iter().filter(|object| object.visible) {
            graphics::object(object, get_time() as f32, false, &self.assets);
        }
    }

    fn draw_grid(&self) {
        // skip lines when zoomed out, so they never get too close together
        let mut step = self.grid.max(1.0);
        while step * self.camera.zoom < 14.0 {
            step *= 2.0;
        }
        let thin = 1.0 / (self.camera.zoom * screen_dpi_scale());
        let half = vec2(self.area.width(), self.area.height()) / 2.0 / self.camera.zoom;
        let (left, right) = (self.camera.x - half.x, self.camera.x + half.x);
        let (top, bottom) = (self.camera.y - half.y, self.camera.y + half.y);
        let color = |i: i32| match i {
            0 => Color::new(1.0, 1.0, 1.0, 0.28),
            i if i % 8 == 0 => Color::new(1.0, 1.0, 1.0, 0.11),
            _ => Color::new(1.0, 1.0, 1.0, 0.045),
        };
        for i in (left / step).floor() as i32..=(right / step).ceil() as i32 {
            draw_rectangle(i as f32 * step, top, thin, bottom - top, color(i));
        }
        for i in (top / step).floor() as i32..=(bottom / step).ceil() as i32 {
            draw_rectangle(left, i as f32 * step, right - left, thin, color(i));
        }
    }
}

fn handle(rect: egui::Rect, x: i32, y: i32) -> Pos2 {
    rect.center() + egui::vec2(x as f32 * rect.width() / 2.0, y as f32 * rect.height() / 2.0)
}
