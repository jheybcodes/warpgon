use crate::camera::Camera;
use macroquad::prelude::*;

// longest step allowed, so a lag spike can't throw things through walls
const MAX_STEP: f32 = 0.05;

pub trait Game {
    fn update(&mut self, dt: f32);
    fn draw(&self);

    // things that stay still on the screen, like the score (optional)
    fn draw_ui(&self) {}

    // where the camera looks (optional: None means no scrolling)
    fn camera(&self) -> Option<&Camera> {
        None
    }

    // background color (optional)
    fn background(&self) -> Color {
        BLACK
    }
}

pub async fn run(mut game: impl Game) {
    loop {
        game.update(get_frame_time().min(MAX_STEP));

        clear_background(game.background());
        if let Some(camera) = game.camera() {
            camera.begin();
        }
        game.draw();
        set_default_camera();
        game.draw_ui();
        next_frame().await;
    }
}
