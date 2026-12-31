// Files and folders dropped into the window from Explorer.
// On Windows we receive them ourselves, because the window library crashes when it gets a folder.
use std::path::PathBuf;

#[cfg(windows)]
mod system {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;
    use std::sync::Mutex;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, DragFinish, DragQueryFileW, HDROP, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_DROPFILES;

    pub static DROPPED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

    // Windows calls this for everything that happens to the window. We keep the drops and pass on the rest
    unsafe extern "system" fn receive(window: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
        if message != WM_DROPFILES {
            return unsafe { DefSubclassProc(window, message, w, l) };
        }
        let drop = w as HDROP;
        let mut paths = Vec::new();
        unsafe {
            for i in 0..DragQueryFileW(drop, u32::MAX, std::ptr::null_mut(), 0) {
                let length = DragQueryFileW(drop, i, std::ptr::null_mut(), 0);
                let mut text = vec![0u16; length as usize + 1]; // it ends with a zero
                DragQueryFileW(drop, i, text.as_mut_ptr(), length + 1);
                paths.push(PathBuf::from(OsString::from_wide(&text[..length as usize])));
            }
            DragFinish(drop);
        }
        if let Ok(mut dropped) = DROPPED.lock() {
            dropped.extend(paths);
        }
        0
    }

    // gives false while the window isn't in front yet
    pub fn listen() -> bool {
        unsafe {
            let window = GetActiveWindow();
            !window.is_null() && SetWindowSubclass(window, Some(receive), 1, 0) != 0
        }
    }
}

#[cfg(windows)]
pub fn take() -> Vec<PathBuf> {
    use std::sync::atomic::{AtomicBool, Ordering};
    static LISTENING: AtomicBool = AtomicBool::new(false);
    if !LISTENING.load(Ordering::Relaxed) {
        LISTENING.store(system::listen(), Ordering::Relaxed);
    }
    system::DROPPED.lock().map(|mut dropped| std::mem::take(&mut *dropped)).unwrap_or_default()
}

#[cfg(not(windows))]
pub fn take() -> Vec<PathBuf> {
    macroquad::prelude::get_dropped_files().into_iter().filter_map(|file| file.path).collect()
}
