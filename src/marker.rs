use crate::model::Point;
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::HWND, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

type Outline = (Point, Point, usize, usize);
#[derive(Default)]
pub struct Marker {
    window: HWND,
    previous: Option<Outline>,
    transparency: u8,
}
impl Marker {
    pub fn set_visibility(&mut self, percent: u8) {
        let t = 100 - percent.min(100);
        if self.transparency == t {
            return;
        }
        self.transparency = t;
        if !self.window.is_null() {
            unsafe {
                SetLayeredWindowAttributes(
                    self.window,
                    0,
                    crate::overlay::alpha(percent),
                    LWA_ALPHA,
                );
            }
        }
    }
    pub fn show(&mut self, outline: Option<Outline>) {
        if self.previous == outline {
            return;
        }
        self.previous = outline;
        // Only the border and grid lines belong to the window. The holes expose
        // the game directly, without a second renderer or a focus change.
        unsafe {
            let Some((a, b, cols, rows)) = outline else {
                if !self.window.is_null() {
                    ShowWindow(self.window, SW_HIDE);
                }
                return;
            };
            if self.window.is_null() {
                let name = windows_sys::w!("PoeCrafterMarker");
                let class = WNDCLASSW {
                    lpfnWndProc: Some(DefWindowProcW),
                    lpszClassName: name,
                    hbrBackground: CreateSolidBrush(0x004848ff),
                    ..std::mem::zeroed()
                };
                RegisterClassW(&class);
                self.window = CreateWindowExW(
                    WS_EX_LAYERED
                        | WS_EX_TRANSPARENT
                        | WS_EX_TOOLWINDOW
                        | WS_EX_NOACTIVATE
                        | WS_EX_TOPMOST,
                    name,
                    std::ptr::null(),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                );
                if self.window.is_null() {
                    return;
                }
                SetLayeredWindowAttributes(
                    self.window,
                    0,
                    crate::overlay::alpha(100 - self.transparency),
                    LWA_ALPHA,
                );
            }
            let w = (a.0 - b.0).abs().max(2);
            let h = (a.1 - b.1).abs().max(2);
            let region = CreateRectRgn(0, 0, 0, 0);
            let line = CreateRectRgn(0, 0, 0, 0);
            for col in 0..=cols {
                let x = (w - 2) * col as i32 / cols as i32;
                SetRectRgn(line, x, 0, x + 2, h);
                CombineRgn(region, region, line, RGN_OR);
            }
            for row in 0..=rows {
                let y = (h - 2) * row as i32 / rows as i32;
                SetRectRgn(line, 0, y, w, y + 2);
                CombineRgn(region, region, line, RGN_OR);
            }
            DeleteObject(line);
            if SetWindowRgn(self.window, region, 0) == 0 {
                DeleteObject(region);
                return;
            }
            SetWindowPos(
                self.window,
                HWND_TOPMOST,
                a.0.min(b.0),
                a.1.min(b.1),
                w,
                h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            InvalidateRect(self.window, std::ptr::null(), 1);
        }
    }
}
impl Drop for Marker {
    fn drop(&mut self) {
        if !self.window.is_null() {
            unsafe {
                DestroyWindow(self.window);
            }
        }
    }
}
#[test]
#[ignore = "opens a visible native marker"]
fn marker_reuses_window_and_has_open_center() {
    let mut marker = Marker::default();
    let outline = Some(((-100, -100), (-80, -80), 1, 1));
    marker.show(outline);
    let handle = marker.window;
    assert!(!handle.is_null());
    marker.show(None);
    marker.show(outline);
    assert_eq!(marker.window, handle);
    unsafe {
        let region = CreateRectRgn(0, 0, 0, 0);
        assert_ne!(GetWindowRgn(handle, region), 0);
        assert_ne!(PtInRegion(region, 0, 10), 0);
        assert_ne!(PtInRegion(region, 19, 10), 0);
        assert_eq!(PtInRegion(region, 10, 10), 0);
        assert_eq!(PtInRegion(region, 20, 10), 0);
        DeleteObject(region);
    }
}
