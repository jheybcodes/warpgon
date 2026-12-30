use macroquad::prelude::*;

pub trait Game {
    fn update(&mut self, dt: f32);
    fn draw(&self);
}

pub async fn run(mut game: impl Game) {
    loop {
        game.update(get_frame_time());

        clear_background(BLACK);
        game.draw();
        next_frame().await;
    }
}
