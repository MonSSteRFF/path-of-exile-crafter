use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::*,
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};

// Measured outer frame at 96 DPI, centered against the bottom of the work area.
// The last seven pixels are the invisible Windows resize border.
fn bounds(work: [i32; 4], dpi: u32, frame: [i32; 2]) -> [i32; 4] {
    let [left, top, right, bottom] = work;
    let scale = |v: i32| (v * dpi as i32 + 48) / 96;
    let border = scale(7);
    let width = ((right - left) * 804 + 1280) / 2560;
    let height = ((bottom - top) * 907 + 696) / 1392 + border;
    let width = width.max(scale(350) + frame[0]).min(right - left);
    let height = height.max(scale(500) + frame[1]).min(bottom - top + border);
    [
        left + (right - left - width) / 2,
        bottom + border - height,
        width,
        height,
    ]
}

pub fn apply(ctx: &eframe::CreationContext<'_>) {
    let Ok(handle) = ctx.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    unsafe {
        let hwnd = handle.hwnd.get() as HWND;
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..std::mem::zeroed()
        };
        let mut outer: RECT = std::mem::zeroed();
        let mut client: RECT = std::mem::zeroed();
        if GetMonitorInfoW(monitor, &mut info) == 0
            || GetWindowRect(hwnd, &mut outer) == 0
            || GetClientRect(hwnd, &mut client) == 0
        {
            return;
        }
        let work = info.rcWork;
        let frame = [
            outer.right - outer.left - client.right,
            outer.bottom - outer.top - client.bottom,
        ];
        let [x, y, w, h] = bounds(
            [work.left, work.top, work.right, work.bottom],
            GetDpiForWindow(hwnd),
            frame,
        );
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
}

#[test]
fn placement_scales_and_respects_monitor_origin() {
    assert_eq!(
        bounds([0, 0, 2560, 1392], 96, [16, 39]),
        [878, 485, 804, 914]
    );
    assert_eq!(
        bounds([-1920, 40, 0, 1072], 96, [16, 39]),
        [-1262, 400, 603, 679]
    );
    let [_, y, w, h] = bounds([0, 0, 1920, 1032], 144, [24, 59]);
    assert!(w >= 549 && h >= 809 && y >= 0);
}
