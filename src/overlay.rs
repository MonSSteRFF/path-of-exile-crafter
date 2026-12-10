#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Visibility {
    pub craft: u8,
    pub manual: u8,
    pub scan: u8,
    pub picking: u8,
    pub shade: u8,
    pub point_shade: u8,
    pub lines: u8,
}
impl Default for Visibility {
    fn default() -> Self {
        Self {
            craft: 40,
            manual: 40,
            scan: 40,
            picking: 40,
            shade: 0,
            point_shade: 0,
            lines: 100,
        }
    }
}
pub fn alpha(percent: u8) -> u8 {
    ((u16::from(percent.min(100)) * 255 + 50) / 100).max(1) as u8
}
#[test]
fn visibility_defaults_keep_input_capture() {
    let v: Visibility = serde_json::from_str("{}").unwrap();
    assert_eq!(alpha(v.shade), 1);
    assert_eq!(alpha(v.craft), 102);
    assert_eq!(alpha(v.lines), 255);
    assert_eq!(alpha(10), 26);
}
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

const PASS_THROUGH: u32 = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE;
const POSITION_FLAGS: u32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED;

pub struct CraftOverlay {
    hwnd: HWND,
    previous: u32,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Sample {
    Window(u8),
    Shade(u8),
    Lines,
}

pub struct Preview {
    pub sample: Sample,
    restore: Option<(HWND, bool)>,
    _shade: Option<crate::selection::Window>,
}
impl Preview {
    pub fn new(frame: &eframe::Frame, sample: Sample) -> Option<Self> {
        let mut guard = Self {
            sample,
            restore: None,
            _shade: None,
        };
        match sample {
            Sample::Window(value) => {
                let RawWindowHandle::Win32(handle) = frame.window_handle().ok()?.as_raw() else {
                    return None;
                };
                let hwnd = handle.hwnd.get() as HWND;
                unsafe {
                    let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                    guard.restore = Some((hwnd, style & WS_EX_LAYERED != 0));
                    SetWindowLongW(hwnd, GWL_EXSTYLE, (style | WS_EX_LAYERED) as i32);
                    SetLayeredWindowAttributes(hwnd, 0, alpha(value), LWA_ALPHA);
                }
            }
            Sample::Shade(value) => {
                guard._shade = Some(crate::selection::preview_shade(value).ok()?)
            }
            Sample::Lines => {}
        }
        Some(guard)
    }
}
impl Drop for Preview {
    fn drop(&mut self) {
        if let Some((hwnd, layered)) = self.restore {
            unsafe {
                SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
                if !layered {
                    let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                    SetWindowLongW(hwnd, GWL_EXSTYLE, (style & !WS_EX_LAYERED) as i32);
                }
            }
        }
    }
}
impl CraftOverlay {
    pub fn start(frame: &eframe::Frame, visibility: u8) -> Result<Self, String> {
        let RawWindowHandle::Win32(handle) =
            frame.window_handle().map_err(|e| e.to_string())?.as_raw()
        else {
            return Err("Не удалось получить окно программы".into());
        };
        Self::attach(handle.hwnd.get() as HWND, visibility)
    }
    fn attach(hwnd: HWND, visibility: u8) -> Result<Self, String> {
        unsafe {
            let previous = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            let guard = Self { hwnd, previous };
            SetWindowLongW(hwnd, GWL_EXSTYLE, (previous | PASS_THROUGH) as i32);
            if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & PASS_THROUGH != PASS_THROUGH
                || SetLayeredWindowAttributes(hwnd, 0, alpha(visibility), LWA_ALPHA) == 0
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
#[ignore = "opens visible native windows"]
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
        let overlay = CraftOverlay::attach(app, 40).unwrap();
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
