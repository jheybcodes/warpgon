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

// the names scripts use for the keys
pub const KEYS: [(&str, KeyCode); 47] = [
    ("left", KeyCode::Left), ("right", KeyCode::Right), ("up", KeyCode::Up), ("down", KeyCode::Down), ("space", KeyCode::Space),
    ("enter", KeyCode::Enter), ("tab", KeyCode::Tab), ("backspace", KeyCode::Backspace), ("shift", KeyCode::LeftShift),
    ("ctrl", KeyCode::LeftControl), ("alt", KeyCode::LeftAlt), ("a", KeyCode::A), ("b", KeyCode::B), ("c", KeyCode::C),
    ("d", KeyCode::D), ("e", KeyCode::E), ("f", KeyCode::F), ("g", KeyCode::G), ("h", KeyCode::H), ("i", KeyCode::I),
    ("j", KeyCode::J), ("k", KeyCode::K), ("l", KeyCode::L), ("m", KeyCode::M), ("n", KeyCode::N), ("o", KeyCode::O),
    ("p", KeyCode::P), ("q", KeyCode::Q), ("r", KeyCode::R), ("s", KeyCode::S), ("t", KeyCode::T), ("u", KeyCode::U),
    ("v", KeyCode::V), ("w", KeyCode::W), ("x", KeyCode::X), ("y", KeyCode::Y), ("z", KeyCode::Z), ("0", KeyCode::Key0),
    ("1", KeyCode::Key1), ("2", KeyCode::Key2), ("3", KeyCode::Key3), ("4", KeyCode::Key4), ("5", KeyCode::Key5),
    ("6", KeyCode::Key6), ("7", KeyCode::Key7), ("8", KeyCode::Key8), ("9", KeyCode::Key9),
];

// the names of the keys that are held down, and of those that were pressed just now
pub fn keys() -> (Vec<&'static str>, Vec<&'static str>) {
    let names = |active: fn(KeyCode) -> bool| KEYS.iter().filter(|(_, key)| active(*key)).map(|(name, _)| *name).collect();
    (names(is_key_down), names(is_key_pressed))
}
