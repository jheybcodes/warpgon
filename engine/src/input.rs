use macroquad::prelude::*;

pub enum Action {
    Left,
    Right,
    Up,
    Down,
    Jump,
}

pub fn is_active(action: Action) -> bool {
    match action {
        Action::Left => is_key_down(KeyCode::Left) || is_key_down(KeyCode::A),
        Action::Right => is_key_down(KeyCode::Right) || is_key_down(KeyCode::D),
        Action::Up => is_key_down(KeyCode::Up) || is_key_down(KeyCode::W),
        Action::Down => is_key_down(KeyCode::Down) || is_key_down(KeyCode::S),
        Action::Jump => is_key_pressed(KeyCode::Space),
    }
}
