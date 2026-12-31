// The warpgon editor. Start it with: cargo run
mod app;
mod browser;
mod drops;
mod inspector;
mod panels;
mod project;
mod theme;
mod viewport;
mod warp;

use macroquad::miniquad::conf::Icon;
use macroquad::prelude::*;
use warpgon::engine;

// the raw colors of a PNG, which is what the window wants
fn pixels<const N: usize>(png: &[u8]) -> [u8; N] {
    let image = Image::from_file_with_format(png, None).unwrap();
    image.bytes.try_into().unwrap()
}

// the icon of the window and the taskbar. build.rs sets the icon of the .exe
fn icon() -> Icon {
    Icon {
        small: pixels(include_bytes!("../icons/icon_16.png")),
        medium: pixels(include_bytes!("../icons/icon_32.png")),
        big: pixels(include_bytes!("../icons/icon_64.png")),
    }
}

fn window() -> Conf {
    Conf {
        window_title: "Warpgon".to_string(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true, // use every pixel of the screen, so nothing is blurry
        sample_count: 4,
        icon: Some(icon()),
        ..Default::default()
    }
}

#[cfg(windows)]
fn maximize() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, SC_MAXIMIZE, WM_SYSCOMMAND};
    // the same message Windows sends when you press the maximize button
    unsafe {
        let window = GetActiveWindow();
        if !window.is_null() {
            PostMessageW(window, WM_SYSCOMMAND, SC_MAXIMIZE as usize, 0);
        }
    }
}

#[cfg(not(windows))]
fn maximize() {}

#[macroquad::main(window)]
async fn main() {
    rand::srand(miniquad::date::now() as u64); // or random numbers would be the same every time
    prevent_quit(); // so we can ask about unsaved changes first
    maximize();
    engine::run(app::App::new("project".into())).await;
}
