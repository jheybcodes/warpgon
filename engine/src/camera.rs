use crate::entity::Entity;
use macroquad::prelude::*;

// x and y are the point in the world at the center of the screen
pub struct Camera {
    pub x: f32,
    pub y: f32,
    pub zoom: f32, // 2.0 makes everything twice as big
}

impl Camera {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y, zoom: 1.0 }
    }

    // center on an entity, without showing anything outside the level
    pub fn follow(&mut self, target: &Entity, level_width: f32, level_height: f32) {
        self.x = keep_inside(target.x + target.width / 2.0, screen_width(), level_width);
        self.y = keep_inside(target.y + target.height / 2.0, screen_height(), level_height);
    }

    // everything drawn after this is seen through the camera
    pub fn begin(&self) {
        set_camera(&Camera2D {
            target: vec2(self.x, self.y),
            zoom: vec2(2.0 / screen_width(), 2.0 / screen_height()) * self.zoom,
            ..Default::default()
        });
    }

    // the same, but only inside part of the window. Nothing is drawn outside it
    pub fn begin_in(&self, area: Rect) {
        let dpi = screen_dpi_scale();
        let bottom = screen_height() - area.y - area.h; // OpenGL counts from the bottom
        set_camera(&Camera2D {
            target: vec2(self.x, self.y),
            zoom: vec2(2.0 / area.w, 2.0 / area.h) * self.zoom,
            viewport: Some((
                (area.x * dpi).round() as i32,
                (bottom * dpi).round() as i32,
                (area.w * dpi).round() as i32,
                (area.h * dpi).round() as i32,
            )),
            ..Default::default()
        });
    }
}

fn keep_inside(center: f32, screen: f32, level: f32) -> f32 {
    if level <= screen {
        return level / 2.0; // the whole level fits, so just center it
    }
    center.clamp(screen / 2.0, level - screen / 2.0)
}
