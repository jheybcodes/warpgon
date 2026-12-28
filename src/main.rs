use macroquad::prelude::*;
use warpgon::entity::Entity;
use warpgon::graphics;

#[macroquad::main("Warpgon")]
async fn main() {
    let mut thing = Entity::new(10.0, 100.0, 40.0, 40.0);
    thing.vx = 100.0;

    loop {
        thing.update(get_frame_time());

        clear_background(BLACK);
        graphics::draw(&thing);
        next_frame().await;
    }
}