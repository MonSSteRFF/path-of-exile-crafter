use crate::model::Point;
use std::{
    ptr::null_mut,
    thread::sleep,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{BOOL, HWND, LPARAM, POINT},
    System::{DataExchange::*, Memory::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
pub fn down(k: i32) -> bool {
    unsafe { GetAsyncKeyState(k) < 0 }
}
pub fn cursor() -> Point {
    unsafe {
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        (p.x, p.y)
    }
}
// SetCursorPos can return before the next cursor sample reflects the move.
// Only retry reads. Never drag the pointer back over a user's movement.
fn settled_position(
    expected: Point,
    intermediate: bool,
    mut read: impl FnMut() -> Point,
    mut retry: impl FnMut() -> bool,
) -> Result<Point, Point> {
    loop {
        let actual = read();
        if actual == expected
            || (intermediate
                && actual.0.abs_diff(expected.0) <= 1
                && actual.1.abs_diff(expected.1) <= 1)
        {
            return Ok(actual);
        }
        if !retry() {
            return Err(actual);
        }
    }
}
fn is_game(hwnd: HWND) -> bool {
    unsafe {
        let mut buf = [0; 128];
        let n = GetClassNameW(hwnd, buf.as_mut_ptr(), 128);
        if String::from_utf16_lossy(&buf[..n as usize]) != "POEWindowClass" {
            return false;
        }
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), 128);
        String::from_utf16_lossy(&buf[..n as usize]).trim() == "Path of Exile"
    }
}
unsafe extern "system" fn locate(hwnd: HWND, data: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(hwnd) != 0 && is_game(hwnd) {
            *(data as *mut HWND) = hwnd;
            return 0;
        }
    }
    1
}
pub fn game_bounds() -> Option<[Point; 2]> {
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    unsafe {
        let hwnd = FindWindowW(
            windows_sys::w!("POEWindowClass"),
            windows_sys::w!("Path of Exile"),
        );
        let mut origin = POINT { x: 0, y: 0 };
        let mut rect = std::mem::zeroed();
        if hwnd.is_null()
            || IsIconic(hwnd) != 0
            || GetClientRect(hwnd, &mut rect) == 0
            || ClientToScreen(hwnd, &mut origin) == 0
            || rect.right <= 0
            || rect.bottom <= 0
        {
            return None;
        }
        Some([
            (origin.x, origin.y),
            (origin.x + rect.right, origin.y + rect.bottom),
        ])
    }
}
fn focused(hwnd: HWND) -> bool {
    unsafe {
        if hwnd.is_null() || GetForegroundWindow() != hwnd || IsIconic(hwnd) != 0 {
            return false;
        }
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..std::mem::zeroed()
        };
        GetGUIThreadInfo(0, &mut info) != 0
            && (info.hwndFocus == hwnd || IsChild(hwnd, info.hwndFocus) != 0)
    }
}
pub fn game() -> bool {
    let hwnd = unsafe { GetForegroundWindow() };
    is_game(hwnd) && focused(hwnd)
}
pub fn focus_game() -> Result<(), String> {
    unsafe {
        let mut hwnd = GetForegroundWindow();
        if !is_game(hwnd) {
            hwnd = null_mut();
            EnumWindows(Some(locate), (&mut hwnd as *mut HWND) as LPARAM);
        }
        crate::log::event(format!(
            "FOCUS target={hwnd:?} foreground={:?}",
            GetForegroundWindow()
        ));
        if hwnd.is_null() {
            return Err("Окно Path of Exile не найдено".into());
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        for attempt in 0..2 {
            if !focused(hwnd) {
                if attempt == 1 && !down(18) {
                    key(18, true);
                    key(18, false)
                }
                SetForegroundWindow(hwnd);
            }
            for _ in 0..20 {
                if focused(hwnd) {
                    crate::log::event(format!(
                        "FOCUS confirmed Path of Exile attempt={}",
                        attempt + 1
                    ));
                    return Ok(());
                }
                sleep(Duration::from_millis(20));
            }
        }
        Err("Windows не передала фокус Path of Exile".into())
    }
}
#[test]
#[ignore = "activates an open Path of Exile window without clicking"]
fn activate_open_game() {
    focus_game().unwrap();
    sleep(Duration::from_millis(350));
    assert!(game());
}
fn key(k: u8, on: bool) {
    unsafe { keybd_event(k, 0, if on { 0 } else { KEYEVENTF_KEYUP }, 0) }
}
fn clipboard(seq: u32) -> Result<Option<String>, String> {
    unsafe {
        if GetClipboardSequenceNumber() == seq {
            return Ok(None);
        }
        if OpenClipboard(null_mut()) == 0 {
            return Err("Буфер занят".into());
        }
        let h = GetClipboardData(13);
        let p = GlobalLock(h) as *const u16;
        let result = if p.is_null() {
            Err("Нет текста в буфере".into())
        } else {
            let data = std::slice::from_raw_parts(p, GlobalSize(h) / 2);
            let text = String::from_utf16_lossy(
                &data[..data.iter().position(|v| *v == 0).unwrap_or(data.len())],
            );
            GlobalUnlock(h);
            Ok(Some(text))
        };
        CloseClipboard();
        result
    }
}
pub struct Input<'a> {
    pub mouse_pause: std::cell::Cell<bool>,
    pub expected: Point,
    pub delay: u64,
    pub motion: crate::motion::Settings,
    pub turbo: bool,
    pub stop: &'a std::sync::atomic::AtomicBool,
    pub selected: bool,
    pub shift: bool,
}
impl Input<'_> {
    fn pulse(&self, ms: u64) {
        if !self.turbo {
            sleep(Duration::from_millis(ms))
        }
    }
    pub fn check(&self) -> Result<(), String> {
        self.check_position(false)
    }
    fn check_position(&self, moving: bool) -> Result<(), String> {
        if self.stop.load(std::sync::atomic::Ordering::Relaxed) {
            Err("Остановлено пользователем".into())
        } else if !game() {
            if unsafe {
                FindWindowW(
                    windows_sys::w!("POEWindowClass"),
                    windows_sys::w!("Path of Exile"),
                )
            }
            .is_null()
            {
                Err(
                    "Окно игры закрылось или недоступно. Не удалось подтвердить положение предмета"
                        .into(),
                )
            } else {
                Err("Окно Path of Exile потеряло фокус".into())
            }
        } else {
            self.verify_position(
                self.expected,
                moving,
                if moving { "curve" } else { "stationary" },
            )
            .map(|_| ())
        }
    }
    fn verify_position(
        &self,
        target: Point,
        intermediate: bool,
        phase: &str,
    ) -> Result<Point, String> {
        let begin = Instant::now();
        let result = settled_position(target, intermediate, cursor, || {
            if begin.elapsed() >= Duration::from_millis(32)
                || self.stop.load(std::sync::atomic::Ordering::Relaxed)
            {
                return false;
            }
            sleep(Duration::from_millis(1));
            true
        });
        if self.stop.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("Остановлено пользователем".into());
        }
        result.map_err(|actual|{
            crate::log::event(format!("CURSOR mismatch phase={phase} previous={:?} target={target:?} actual={actual:?} elapsed_ms={}",self.expected,begin.elapsed().as_millis()));
            self.mouse_pause.set(true);
            "Пауза из-за движения мыши. Нажмите «Продолжить».".into()
        })
    }
    pub fn wait(&self, ms: u64) -> Result<(), String> {
        let start = Instant::now();
        let duration = Duration::from_millis(ms);
        loop {
            self.check()?;
            let left = duration.saturating_sub(start.elapsed());
            if left.is_zero() {
                return Ok(());
            }
            sleep(left.min(Duration::from_millis(10)));
        }
    }
    pub fn after_click(&self, base: u64) -> Result<(), String> {
        self.wait(self.motion.delay(base, self.turbo))
    }
    // With no grid, verify the sampled point before using it. Never click a
    // different description just because it is close to the saved coordinate.
    pub fn aim(
        &mut self,
        center: Point,
        grid: Option<crate::model::Grid>,
        repeat: bool,
        raw: &str,
        advanced: bool,
    ) -> Result<Point, String> {
        let pt = self.motion.aim(center, grid, repeat, self.expected);
        if grid.is_some() || pt == center {
            return Ok(pt);
        }
        if self.read(pt, advanced)?.as_deref() == Some(raw) {
            return Ok(pt);
        }
        if self.confirm(center, advanced)?.as_deref() == Some(raw) {
            return Ok(center);
        }
        Err(format!("Не удалось подтвердить предмет в {center:?}"))
    }
    fn move_to(&mut self, p: Point) -> Result<(), String> {
        self.check()?;
        let start = self.expected;
        if start == p {
            return Ok(());
        }
        if self.motion.smooth_enabled(self.turbo) {
            let distance = f64::from(start.0.abs_diff(p.0)).hypot(f64::from(start.1.abs_diff(p.1)));
            let duration = Duration::from_millis(self.motion.duration(distance));
            let curve = crate::motion::Curve::new(start, p);
            let (left, top, w, h) = unsafe {
                (
                    GetSystemMetrics(SM_XVIRTUALSCREEN),
                    GetSystemMetrics(SM_YVIRTUALSCREEN),
                    GetSystemMetrics(SM_CXVIRTUALSCREEN),
                    GetSystemMetrics(SM_CYVIRTUALSCREEN),
                )
            };
            let begin = Instant::now();
            loop {
                let elapsed = begin.elapsed();
                if elapsed >= duration {
                    break;
                }
                let (x, y) = curve.at(elapsed.as_secs_f64() / duration.as_secs_f64());
                let pt = (
                    x.clamp(left, left + w.max(1) - 1),
                    y.clamp(top, top + h.max(1) - 1),
                );
                self.check_position(true)?;
                if curve.advances(self.expected, pt) {
                    self.set_position(pt)?
                }
                sleep(
                    duration
                        .saturating_sub(begin.elapsed())
                        .min(Duration::from_millis(3)),
                );
            }
        }
        self.check_position(self.motion.smooth_enabled(self.turbo))?;
        self.set_position(p)?;
        self.verify_position(p, false, "destination").map(|_| ())
    }
    fn set_position(&mut self, p: Point) -> Result<(), String> {
        if unsafe { SetCursorPos(p.0, p.1) } == 0 {
            return Err(format!("Не удалось переместить курсор в {p:?}"));
        }
        self.expected = p;
        Ok(())
    }
    pub fn go(&mut self, p: Point) -> Result<(), String> {
        self.move_to(p)?;
        self.wait(self.delay)
    }
    fn check_target(&self) -> Result<(), String> {
        self.check()?;
        let (x, y) = self.expected;
        unsafe {
            let target = WindowFromPoint(POINT { x, y });
            let game = GetForegroundWindow();
            if target != game && IsChild(game, target) == 0 {
                return Err(format!(
                    "Другое окно перекрывает точку ({x}, {y}). Освободите её и запустите крафт заново."
                ));
            }
        }
        Ok(())
    }
    pub fn click(&self, right: bool) -> Result<(), String> {
        self.wait_for_click()?;
        self.send_click(right, None)
    }
    pub fn quick_transfer(&self) -> Result<(), String> {
        self.wait_for_click()?;
        self.check_target()?;
        key(17, true);
        key(16, true);
        self.pulse(20);
        let result = self.send_click(false, None);
        key(16, false);
        key(17, false);
        result
    }
    fn wait_for_click(&self) -> Result<(), String> {
        loop {
            let delay = crate::log::click_delay();
            if delay.is_zero() {
                return Ok(());
            }
            self.wait(delay.as_millis().clamp(1, 25) as u64)?;
        }
    }
    fn send_click(&self, right: bool, currency: Option<usize>) -> Result<(), String> {
        self.check_target()?;
        let (a, b) = if right {
            (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
        } else {
            (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
        };
        unsafe {
            mouse_event(a, 0, 0, 0, 0);
            self.pulse(16);
            mouse_event(b, 0, 0, 0, 0)
        };
        crate::log::click(right, self.expected, currency);
        Ok(())
    }
    pub fn release(&mut self) {
        if self.shift {
            key(16, false);
            self.shift = false
        }
        if self.selected && game() {
            key(27, true);
            key(27, false);
            self.selected = false
        }
    }
    pub fn roll(
        &mut self,
        orb: Point,
        target: Point,
        aug: bool,
        fast: bool,
        currency: usize,
    ) -> Result<(), String> {
        if !self.selected || !fast {
            if self.selected {
                self.release();
                self.wait(self.delay)?
            }
            self.go(orb)?;
            self.click(true)?;
            self.selected = true;
            if fast {
                key(16, true);
                self.shift = true
            }
            self.after_click(self.delay)?;
        }
        self.go(target)?;
        self.wait_for_click()?;
        if fast && aug {
            key(18, true);
            self.pulse(20)
        }
        let result = self.send_click(false, Some(currency));
        if fast && aug {
            key(18, false)
        }
        result?;
        if !fast {
            self.selected = false
        }
        Ok(())
    }
    pub fn read(&mut self, p: Point, advanced: bool) -> Result<Option<String>, String> {
        self.move_to(p)?;
        // Allow the game to update the hovered cell independently of mouse click pacing.
        self.wait(self.motion.hover_delay(self.turbo))?;
        let result = self.copy_hovered(advanced, Duration::from_millis(32))?;
        if result.is_none() && advanced && self.shift {
            key(16, false);
            self.shift = false;
            let result = self.copy_hovered(true, Duration::from_millis(160));
            if self.check().is_ok() {
                key(16, true);
                self.shift = true
            }
            return result;
        }
        Ok(result)
    }
    pub fn read_batch_slot(&mut self, p: Point) -> Result<Option<String>, String> {
        self.move_to(p)?;
        // A missing clipboard update is ambiguous. Let the tooltip settle and
        // retry at the same coordinate, even when click delays are disabled.
        let result = retry_batch_copy(self.motion.hover_delay(self.turbo), |wait, timeout| {
            self.wait(wait)?;
            self.copy_hovered(true, Duration::from_millis(timeout))
        })?;
        if let Some((attempt, raw)) = result {
            crate::log::event(format!("BATCH slot={p:?} read attempt={attempt}"));
            return Ok(Some(raw));
        }
        crate::log::event(format!(
            "BATCH slot={p:?} no clipboard update after 3 attempts"
        ));
        Ok(None)
    }
    pub fn confirm(&mut self, p: Point, advanced: bool) -> Result<Option<String>, String> {
        let result = self.read(p, advanced)?;
        if result.is_some() {
            return Ok(result);
        }
        // Recheck before a transfer or currency use when a slow frame may look empty.
        self.wait(40)?;
        self.copy_hovered(advanced, Duration::from_millis(160))
    }
    fn copy_hovered(&self, advanced: bool, timeout: Duration) -> Result<Option<String>, String> {
        self.check_target()?;
        let seq = unsafe { GetClipboardSequenceNumber() };
        key(17, true);
        if advanced {
            key(18, true)
        }
        key(67, true);
        // The game still needs to register the copy shortcut in speed mode.
        sleep(Duration::from_millis(5));
        key(67, false);
        if advanced {
            key(18, false)
        }
        key(17, false);
        let mut last_error = None;
        let deadline = Instant::now() + timeout;
        loop {
            self.check()?;
            match clipboard(seq) {
                Ok(Some(s)) => return Ok(Some(s)),
                Ok(None) => {}
                Err(e) => last_error = Some(e),
            }
            if Instant::now() >= deadline {
                break;
            }
            sleep(Duration::from_millis(if self.turbo { 1 } else { 2 }));
        }
        if let Some(e) = last_error {
            return Err(format!("{e} {:?}", self.expected));
        }
        Ok(None)
    }
}
fn retry_batch_copy(
    hover_ms: u64,
    mut copy: impl FnMut(u64, u64) -> Result<Option<String>, String>,
) -> Result<Option<(usize, String)>, String> {
    for (i, (wait, timeout)) in [(hover_ms.max(25), 65), (30, 110), (30, 180)]
        .into_iter()
        .enumerate()
    {
        if let Some(raw) = copy(wait, timeout)? {
            return Ok(Some((i + 1, raw)));
        }
    }
    Ok(None)
}

#[test]
fn batch_copy_recovers_missed_updates_and_respects_stop() {
    let mut reads = [None, None, Some("flask".to_string())].into_iter();
    assert_eq!(
        retry_batch_copy(30, |_, _| Ok(reads.next().unwrap())).unwrap(),
        Some((3, "flask".into()))
    );
    assert_eq!(retry_batch_copy(11, |_, _| Ok(None)).unwrap(), None);
    let mut calls = 0;
    assert!(
        retry_batch_copy(11, |_, _| {
            calls += 1;
            Err("stop".into())
        })
        .is_err()
    );
    assert_eq!(calls, 1);
}
impl Drop for Input<'_> {
    fn drop(&mut self) {
        self.release()
    }
}
pub fn click_position((x, y): Point) -> Result<(), String> {
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    unsafe {
        let hwnd = FindWindowW(
            windows_sys::w!("POEWindowClass"),
            windows_sys::w!("Path of Exile"),
        );
        let mut pt = POINT { x, y };
        let mut rect = std::mem::zeroed();
        if hwnd.is_null()
            || IsIconic(hwnd) != 0
            || ScreenToClient(hwnd, &mut pt) == 0
            || GetClientRect(hwnd, &mut rect) == 0
            || pt.x < 0
            || pt.y < 0
            || pt.x >= rect.right
            || pt.y >= rect.bottom
        {
            return Err("Точка вне окна Path of Exile / Point outside Path of Exile".into());
        }
        let pos = ((pt.y as isize) << 16) | (pt.x as isize & 0xffff);
        for (msg, keys) in [(WM_MOUSEMOVE, 0), (WM_LBUTTONDOWN, 1), (WM_LBUTTONUP, 0)] {
            if PostMessageW(hwnd, msg, keys, pos) == 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
        }
        Ok(())
    }
}
#[test]
fn delayed_cursor_samples_do_not_pause_but_manual_displacement_does() {
    let mut samples = [(10, 20), (11, 20), (50, 40)].into_iter();
    assert_eq!(
        settled_position((50, 40), false, || samples.next().unwrap(), || true),
        Ok((50, 40))
    );
    assert!(settled_position((50, 40), true, || (49, 41), || false).is_ok());
    assert!(settled_position((50, 40), false, || (49, 41), || false).is_err());
    let mut retries = 3;
    assert_eq!(
        settled_position(
            (50, 40),
            true,
            || (80, 50),
            || {
                retries -= 1;
                retries > 0
            }
        ),
        Err((80, 50))
    );
}
