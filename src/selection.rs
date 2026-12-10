use crate::{
    marker::Marker,
    model::{Grid, Point},
};
use std::{
    ptr::{null, null_mut},
    thread,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub type Session = thread::JoinHandle<Result<Option<Grid>, String>>;

pub fn begin(
    grid: Grid,
    template: Option<Grid>,
    en: bool,
    ctx: eframe::egui::Context,
    visibility: crate::overlay::Visibility,
) -> Session {
    let owner = unsafe { GetActiveWindow() } as usize;
    thread::spawn(move || {
        let owner = owner as HWND;
        if owner.is_null() {
            return Err("Нет активного окна".into());
        }
        unsafe {
            ShowWindowAsync(owner, SW_HIDE);
        }
        let result = std::panic::catch_unwind(|| unsafe { select(grid, template, en, visibility) })
            .unwrap_or_else(|_| Err("Ошибка разметки".into()));
        unsafe {
            ShowWindowAsync(owner, SW_SHOW);
            SetForegroundWindow(owner);
        }
        ctx.request_repaint();
        result
    })
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub(crate) struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

// Forward button notifications into the selector's own message loop.
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_COMMAND if w >> 16 == EN_CHANGE as usize => {
                PostMessageW(hwnd, WM_APP + 1, 0, 0);
                0
            }
            WM_COMMAND if w == 1 || w == 2 => {
                PostMessageW(hwnd, WM_APP, w, 0);
                0
            }
            WM_CLOSE => {
                PostMessageW(hwnd, WM_APP, 2, 0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}
fn control(
    parent: HWND,
    class: &str,
    label: &str,
    id: usize,
    style: u32,
    [x, y, w, h]: [i32; 4],
) -> Result<HWND, String> {
    unsafe {
        let child = CreateWindowExW(
            0,
            wide(class).as_ptr(),
            wide(label).as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            x,
            y,
            w,
            h,
            parent,
            id as HMENU,
            null_mut(),
            null(),
        );
        if child.is_null() {
            return Err("Не удалось создать панель сетки".into());
        }
        SendMessageW(
            child,
            WM_SETFONT,
            GetStockObject(DEFAULT_GUI_FONT) as usize,
            1,
        );
        Ok(child)
    }
}
fn number(edit: HWND) -> Option<usize> {
    let mut buf = [0; 16];
    let n = unsafe { GetWindowTextW(edit, buf.as_mut_ptr(), 16) };
    String::from_utf16_lossy(&buf[..n as usize])
        .parse()
        .ok()
        .filter(|v| (1..=24).contains(v))
}
#[derive(Clone, Copy)]
struct Drag {
    anchor: Point,
    original: Option<[Point; 2]>,
}
impl Drag {
    fn new(anchor: Point, bounds: Option<[Point; 2]>) -> Self {
        let (x, y) = anchor;
        Self {
            anchor,
            original: bounds.filter(|&[(l, t), (r, b)]| x >= l && x <= r && y >= t && y <= b),
        }
    }
    fn update(self, (x, y): Point, [(left, top), (right, bottom)]: [Point; 2]) -> [Point; 2] {
        let (ax, ay) = self.anchor;
        let (x, y) = (x.clamp(left, right), y.clamp(top, bottom));
        if let Some([(l, t), (r, b)]) = self.original {
            let dx = (x - ax).clamp(left - l, right - r);
            let dy = (y - ay).clamp(top - t, bottom - b);
            [(l + dx, t + dy), (r + dx, b + dy)]
        } else {
            [(ax.min(x), ay.min(y)), (ax.max(x), ay.max(y))]
        }
    }
}
// Measured inside the 2560×1440 game client. Both panels scale with client
// height. The stash is anchored to the left edge and inventory to the right.
pub fn panel_grid([(left, top), (right, bottom)]: [Point; 2], inventory: bool, quad: bool) -> Grid {
    let scale = |v: i32| (v * (bottom - top) + 720) / 1440;
    let (a, b, columns, rows) = if inventory {
        (
            (right - scale(865), top + scale(784)),
            (right - scale(22), top + scale(1136)),
            12,
            5,
        )
    } else {
        let count = if quad { 24 } else { 12 };
        (
            (left + scale(22), top + scale(178)),
            (left + scale(866), top + scale(1022)),
            count,
            count,
        )
    };
    Grid {
        enabled: true,
        bounds: Some([a, b]),
        columns,
        rows,
    }
}

fn selected_area(template: Grid, [(x, y), (right, bottom)]: [Point; 2]) -> Grid {
    let [(l, t), (r, b)] = template.bounds.expect("panel geometry");
    // Ignore small slips across a grid line. A click selects the containing cell.
    let axis = |a: i32, b: i32, start: i32, end: i32, count: usize| {
        let pitch = (end - start) as f64 / count as f64;
        // Custom stash layouts can extend beyond the standard panel.
        if a < start - 8 || b > end + 8 {
            let cells = ((b - a) as f64 / pitch).round().clamp(1.0, 24.0) as usize;
            if b - a < (pitch * 0.5) as i32 {
                let center = a + (b - a) / 2;
                let size = pitch.round() as i32;
                return (center - size / 2, center - size / 2 + size, 1);
            }
            return (a, b, cells);
        }
        let tolerance = (pitch * 0.14).min((b - a) as f64 / 2.0);
        let first = ((f64::from(a - start) + tolerance) / pitch).floor() as i32;
        let last = (((f64::from(b - start) - tolerance) / pitch).ceil() as i32).max(first + 1);
        let edge = |i: i32| start + (i as f64 * pitch).round() as i32;
        let first = first.clamp(0, count as i32 - 1);
        let last = last.clamp(first + 1, count as i32);
        (edge(first), edge(last), (last - first) as usize)
    };
    let (x, right, columns) = axis(x, right, l, r, template.columns);
    let (y, bottom, rows) = axis(y, bottom, t, b, template.rows);
    Grid {
        enabled: true,
        bounds: Some([(x, y), (right, bottom)]),
        columns,
        rows,
    }
}

unsafe fn select(
    mut grid: Grid,
    template: Option<Grid>,
    en: bool,
    visibility: crate::overlay::Visibility,
) -> Result<Option<Grid>, String> {
    unsafe {
        let t = |ru: &'static str, us: &'static str| if en { us } else { ru };
        let (cover, desktop) = cover(crate::overlay::alpha(visibility.shade))?;
        let (left, top) = desktop[0];
        let flags = WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
        let panel = Window(CreateWindowExW(
            flags,
            windows_sys::w!("PoeGridPanel"),
            null(),
            WS_POPUP | WS_BORDER,
            0,
            0,
            246,
            157,
            cover.0,
            null_mut(),
            null_mut(),
            null(),
        ));
        if panel.0.is_null() {
            return Err("Не удалось открыть настройки сетки".into());
        }
        let label = |text: &str, rect| control(panel.0, "STATIC", text, 0, 0, rect);
        label(t("Столбцы", "Columns"), [12, 12, 100, 18])?;
        label(t("Строки", "Rows"), [127, 12, 100, 18])?;
        let edit = |n: usize, x, id| {
            control(
                panel.0,
                "EDIT",
                &n.to_string(),
                id,
                WS_BORDER | ES_NUMBER as u32,
                [x, 32, 104, 24],
            )
        };
        let cols = edit(grid.columns, 12, 3)?;
        let rows = edit(grid.rows, 127, 4)?;
        label(
            t(
                "1–24. Тяните рамку для сдвига. Снаружи можно выделить заново.",
                "1–24. Drag inside to move or outside to redraw.",
            ),
            [12, 64, 222, 39],
        )?;
        let apply = control(
            panel.0,
            "BUTTON",
            t("Применить", "Apply"),
            1,
            0,
            [12, 110, 104, 32],
        )?;
        control(
            panel.0,
            "BUTTON",
            t("Отмена", "Cancel"),
            2,
            0,
            [127, 110, 104, 32],
        )?;
        ShowWindow(cover.0, SW_SHOW);
        SetForegroundWindow(cover.0);
        let mut marker = Marker::default();
        marker.set_visibility(visibility.lines);
        let mut drag: Option<Drag> = None;
        grid.enabled = true;
        grid.bounds = None;
        let mut shown = None;
        loop {
            let valid = if let (Some(c), Some(r)) = (number(cols), number(rows)) {
                grid.columns = c;
                grid.rows = r;
                grid.valid()
            } else {
                false
            };
            EnableWindow(apply, valid.into());
            if let Some([a, b]) = grid.bounds {
                marker.show(Some((a, b, grid.columns, grid.rows)));
                if drag.is_none() && shown != grid.bounds {
                    let mut monitor = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..std::mem::zeroed()
                    };
                    GetMonitorInfoW(
                        MonitorFromPoint(
                            POINT {
                                x: b.0 - 1,
                                y: b.1 - 1,
                            },
                            MONITOR_DEFAULTTONEAREST,
                        ),
                        &mut monitor,
                    );
                    let work = monitor.rcWork;
                    let x = if b.0 + 258 <= work.right {
                        b.0 + 10
                    } else {
                        (a.0 - 256).max(work.left)
                    };
                    let y = a.1.clamp(work.top, (work.bottom - 157).max(work.top));
                    SetWindowPos(
                        panel.0,
                        HWND_TOPMOST,
                        x,
                        y,
                        246,
                        157,
                        SWP_SHOWWINDOW | SWP_NOACTIVATE,
                    );
                    shown = grid.bounds;
                }
            }
            let mut msg: MSG = std::mem::zeroed();
            if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                return Ok(None);
            }
            // Mouse messages carry client coordinates, including negative values during capture.
            let pt = (
                left + msg.lParam as i16 as i32,
                top + (msg.lParam >> 16) as i16 as i32,
            );
            match msg.message {
                WM_KEYDOWN if msg.wParam == VK_ESCAPE as usize => return Ok(None),
                WM_APP if msg.wParam == 2 => return Ok(None),
                WM_APP | WM_KEYDOWN
                    if drag.is_none()
                        && ((msg.message == WM_APP && msg.wParam == 1)
                            || (msg.message == WM_KEYDOWN && msg.wParam == VK_RETURN as usize)) =>
                {
                    if let (Some(c), Some(r)) = (number(cols), number(rows)) {
                        grid.columns = c;
                        grid.rows = r;
                        if grid.valid() {
                            return Ok(Some(grid));
                        }
                    }
                }
                WM_LBUTTONDOWN if msg.hwnd == cover.0 => {
                    SetCapture(cover.0);
                    drag = Some(Drag::new(pt, grid.bounds));
                    ShowWindow(panel.0, SW_HIDE);
                    shown = None;
                }
                WM_MOUSEMOVE | WM_LBUTTONUP if drag.is_some() => {
                    let current = drag.unwrap();
                    let bounds = current.update(pt, desktop);
                    grid.bounds = Some(bounds);
                    if current.original.is_none()
                        && let Some(panel) = template
                    {
                        grid = selected_area(panel, bounds);
                        if number(cols) != Some(grid.columns) {
                            SetWindowTextW(cols, wide(&grid.columns.to_string()).as_ptr());
                        }
                        if number(rows) != Some(grid.rows) {
                            SetWindowTextW(rows, wide(&grid.rows.to_string()).as_ptr());
                        }
                    }
                    if msg.message == WM_LBUTTONUP {
                        ReleaseCapture();
                        drag = None;
                    }
                }
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }
}
#[test]
#[ignore = "opens a temporary Windows selection surface"]
fn native_selection() {
    unsafe {
        let session = thread::spawn(|| select(Grid::default(), None, false, Default::default()));
        let mut cover = null_mut();
        for _ in 0..100 {
            cover = FindWindowW(windows_sys::w!("PoeAreaSelection"), null());
            if !cover.is_null() && IsWindowVisible(cover) != 0 {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!cover.is_null());
        let panel = FindWindowW(windows_sys::w!("PoeGridPanel"), null());
        let mut alpha = 0;
        GetLayeredWindowAttributes(cover, null_mut(), &mut alpha, null_mut());
        assert_eq!(alpha, 1);
        assert_eq!(
            GetWindowLongW(cover, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT,
            0
        );
        for (msg, x, y) in [
            (WM_LBUTTONDOWN, 10, 20),
            (WM_LBUTTONUP, 210, 220),
            (WM_LBUTTONDOWN, 110, 120),
            (WM_LBUTTONUP, 130, 150),
        ] {
            PostMessageW(cover, msg, 0, x | (y << 16));
        }
        let columns = GetDlgItem(panel, 3);
        let rows = GetDlgItem(panel, 4);
        assert_ne!(SetWindowTextW(columns, windows_sys::w!("5")), 0);
        assert_ne!(SetWindowTextW(rows, windows_sys::w!("4")), 0);
        PostMessageW(GetDlgItem(panel, 1), BM_CLICK, 0, 0);
        for _ in 0..100 {
            if session.is_finished() {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(session.is_finished());
        let grid = session.join().unwrap().unwrap().unwrap();
        assert_eq!((grid.columns, grid.rows), (5, 4));
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        assert_eq!(grid.bounds, Some([(x + 30, y + 50), (x + 230, y + 250)]));
    }
}
#[test]
fn automatic_grids_follow_game_origin_and_resolution() {
    let game = [(0, 0), (2560, 1440)];
    let stash = panel_grid(game, false, false);
    assert_eq!(stash.bounds, Some([(22, 178), (866, 1022)]));
    let single = selected_area(stash, [(55, 213), (55, 213)]);
    assert_eq!((single.columns, single.rows), (1, 1));
    assert_eq!(single.center(0), (57, 213));
    let part = selected_area(stash, [(20, 177), (234, 460)]);
    assert_eq!((part.columns, part.rows), (3, 4));
    let quad = selected_area(panel_grid(game, false, true), [(20, 177), (234, 460)]);
    assert_eq!((quad.columns, quad.rows), (6, 8));
    let inv = panel_grid([(-1920, 40), (0, 1120)], true, false);
    assert_eq!((inv.columns, inv.rows), (12, 5));
    assert_eq!(inv.bounds, Some([(-649, 628), (-17, 892)]));
}

#[test]
fn draw_and_move() {
    let screen = [(-500, 0), (500, 500)];
    let rect = Drag::new((100, 200), None).update((-100, 50), screen);
    assert_eq!(rect, [(-100, 50), (100, 200)]);
    let moved = Drag::new((0, 100), Some(rect)).update((490, 490), screen);
    assert_eq!(moved, [(300, 350), (500, 500)]);
}

pub(crate) fn preview_shade(value: u8) -> Result<Window, String> {
    let (window, _) = cover(crate::overlay::alpha(value))?;
    unsafe {
        let style = GetWindowLongW(window.0, GWL_EXSTYLE) as u32;
        SetWindowLongW(
            window.0,
            GWL_EXSTYLE,
            (style | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE) as i32,
        );
        ShowWindow(window.0, SW_SHOWNOACTIVATE);
    }
    Ok(window)
}
fn cover(alpha: u8) -> Result<(Window, [Point; 2]), String> {
    unsafe {
        let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);

        let class = windows_sys::w!("PoeAreaSelection");
        static REGISTER: std::sync::Once = std::sync::Once::new();
        REGISTER.call_once(|| {
            let wc = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                lpszClassName: class,
                hCursor: LoadCursorW(null_mut(), IDC_CROSS),
                hbrBackground: CreateSolidBrush(0),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
            let panel = WNDCLASSW {
                lpszClassName: windows_sys::w!("PoeGridPanel"),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: GetSysColorBrush(COLOR_BTNFACE),
                ..wc
            };
            RegisterClassW(&panel);
        });
        let flags = WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
        // A nonzero alpha and normal hit testing intercept input over the entire desktop.
        let cover = Window(CreateWindowExW(
            flags | WS_EX_LAYERED,
            class,
            null(),
            WS_POPUP,
            left,
            top,
            width,
            height,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        ));
        if cover.0.is_null() || SetLayeredWindowAttributes(cover.0, 0, alpha, LWA_ALPHA) == 0 {
            return Err("Не удалось открыть слой разметки".into());
        }

        Ok((cover, [(left, top), (left + width, top + height)]))
    }
}
pub type PointSession = thread::JoinHandle<Result<Option<Point>, String>>;
pub fn pick_point(shade: u8) -> PointSession {
    thread::spawn(move || unsafe {
        let (cover, _) = cover(crate::overlay::alpha(shade))?;
        ShowWindow(cover.0, SW_SHOW);
        SetForegroundWindow(cover.0);
        let mut pressed = None;
        loop {
            let mut msg: MSG = std::mem::zeroed();
            if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                return Ok(None);
            }
            match msg.message {
                WM_KEYDOWN if msg.wParam == VK_ESCAPE as usize => return Ok(None),
                WM_APP | WM_RBUTTONDOWN => return Ok(None),
                WM_LBUTTONDOWN => {
                    SetCapture(cover.0);
                    pressed = Some((msg.pt.x, msg.pt.y));
                }
                WM_LBUTTONUP if pressed.is_some() => {
                    ReleaseCapture();
                    return Ok(pressed);
                }
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    })
}
