use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

const PASS_THROUGH: u32 = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE;
const POSITION_FLAGS: u32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED;

pub struct CraftOverlay {
    hwnd: HWND,
    previous: u32,
}
impl CraftOverlay {
    pub fn start(frame: &eframe::Frame) -> Result<Self, String> {
        let RawWindowHandle::Win32(handle) =
            frame.window_handle().map_err(|e| e.to_string())?.as_raw()
        else {
            return Err("Не удалось получить окно программы".into());
        };
        Self::attach(handle.hwnd.get() as HWND)
    }
    fn attach(hwnd: HWND) -> Result<Self, String> {
        unsafe {
            let previous = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            let guard = Self { hwnd, previous };
            SetWindowLongW(hwnd, GWL_EXSTYLE, (previous | PASS_THROUGH) as i32);
            if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & PASS_THROUGH != PASS_THROUGH
                || SetLayeredWindowAttributes(hwnd, 0, 102, LWA_ALPHA) == 0
                || SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, POSITION_FLAGS) == 0
            {
                return Err("Не удалось включить прозрачность и сквозные клики".into());
            }
            Ok(guard)
        }
    }
}
impl Drop for CraftOverlay {
    fn drop(&mut self) {
        unsafe {
            let level = if self.previous & WS_EX_TOPMOST != 0 {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            };
            SetLayeredWindowAttributes(self.hwnd, 0, 255, LWA_ALPHA);
            let current = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
            let restored = (current & !PASS_THROUGH) | (self.previous & PASS_THROUGH);
            SetWindowLongW(self.hwnd, GWL_EXSTYLE, restored as i32);
            SetWindowPos(self.hwnd, level, 0, 0, 0, 0, POSITION_FLAGS);
        }
    }
}

#[test]
fn overlay_passes_clicks_and_restores_window() {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::POINT;
    unsafe {
        let create = || {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                windows_sys::w!("BUTTON"),
                null(),
                WS_POPUP | WS_VISIBLE,
                50,
                50,
                100,
                100,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            )
        };
        let game = create();
        let app = create();
        let hit = || WindowFromPoint(POINT { x: 75, y: 75 });
        assert_eq!(hit(), app);
        let overlay = CraftOverlay::attach(app).unwrap();
        let mut alpha = 0;
        GetLayeredWindowAttributes(app, null_mut(), &mut alpha, null_mut());
        assert_eq!(alpha, 102);
        assert_eq!(hit(), game);
        drop(overlay);
        assert_eq!(hit(), app);
        assert_eq!(
            GetWindowLongW(app, GWL_EXSTYLE) as u32 & (PASS_THROUGH | WS_EX_TOPMOST),
            WS_EX_TOPMOST
        );
        DestroyWindow(app);
        DestroyWindow(game);
    }
}
