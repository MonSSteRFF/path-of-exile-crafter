use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bind {
    key: u32,
    mods: u8,
}
impl Bind {
    fn plain(key: u32) -> Self {
        Self { key, mods: 0 }
    }
    pub fn label(self) -> String {
        let mut s = String::new();
        for (bit, name) in [(1, "Ctrl+"), (2, "Alt+"), (4, "Shift+")] {
            if self.mods & bit != 0 {
                s.push_str(name);
            }
        }
        let name = match self.key {
            k @ (48..=57 | 65..=90) => char::from_u32(k).unwrap().to_string(),
            k @ 96..=105 => format!("NumPad {}", k - 96),
            k @ 112..=135 => format!("F{}", k - 111),
            k => match k {
                8 => "Backspace",
                9 => "Tab",
                13 => "Enter",
                19 => "Pause",
                20 => "Caps Lock",
                32 => "Space",
                33 => "Page Up",
                34 => "Page Down",
                35 => "End",
                36 => "Home",
                37 => "Left",
                38 => "Up",
                39 => "Right",
                40 => "Down",
                45 => "Insert",
                46 => "Delete",
                106 => "NumPad *",
                107 => "NumPad +",
                109 => "NumPad -",
                110 => "NumPad .",
                111 => "NumPad /",
                186 => ";",
                187 => "=",
                188 => ",",
                189 => "-",
                190 => ".",
                191 => "/",
                192 => "`",
                219 => "[",
                220 => "\\",
                221 => "]",
                222 => "'",
                _ => return format!("{s}VK {k:02X}"),
            }
            .into(),
        };
        s + &name
    }
}
pub type Bindings = [Bind; 3];
pub fn defaults() -> Bindings {
    [97, 98, 99].map(Bind::plain)
}
pub fn migrate(pass: Option<Bind>) -> Bindings {
    let mut keys = defaults();
    if let Some(key) = pass {
        assign(&mut keys, 2, key);
    }
    keys
}
pub fn legacy_pass(vk: i32) -> Bindings {
    migrate(matches!(vk,96..=105|112..=123).then(|| Bind::plain(vk as u32)))
}
pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Bindings, D::Error> {
    let keys = Vec::<Bind>::deserialize(d)?;
    Ok(match keys.as_slice() {
        [start, stop, pass] => [*start, *stop, *pass],
        [_, _, _, pass] => migrate(Some(*pass)),
        _ => defaults(),
    })
}
#[derive(Default)]
struct State {
    pressed: std::collections::BTreeSet<u32>,
    bindings: Option<Bindings>,
    hits: [bool; 3],
    recording: bool,
    recording_window: usize,
    captured: Option<Bind>,
}
impl State {
    fn event(&mut self, key: u32, up: bool) -> bool {
        if up {
            self.pressed.remove(&key);
            return false;
        }
        if !self.pressed.insert(key) {
            return self.recording;
        }
        if matches!(key,0..=7|16..=18|91|92|160..=165|255) {
            return false;
        }
        let held = |a| u8::from(self.pressed.contains(&a) || self.pressed.contains(&(a + 1)));
        let bind = Bind {
            key,
            mods: held(162) | held(164) << 1 | held(160) << 2,
        };
        if self.recording {
            self.captured.get_or_insert(bind);
            return true;
        }
        if let Some(keys) = self.bindings
            && let Some(i) = keys.iter().position(|k| *k == bind)
        {
            self.hits[i] = true;
        }
        false
    }
}
thread_local! { static STATE:RefCell<State>=RefCell::new(State::default()); }

// Shift temporarily maps the number pad to navigation keys on Windows.
fn physical_key(vk: u32, scan: u32, extended: bool) -> u32 {
    if extended {
        return vk;
    }
    match scan {
        0x47..=0x49 => 103 + scan - 0x47,
        0x4b..=0x4d => 100 + scan - 0x4b,
        0x4f..=0x51 => 97 + scan - 0x4f,
        0x52 => 96,
        0x53 => 110,
        _ => vk,
    }
}
unsafe extern "system" fn keyboard(code: i32, w: usize, l: isize) -> isize {
    if code == 0 {
        let e = unsafe { &*(l as *const KBDLLHOOKSTRUCT) };
        // Ignore the crafter's own Shift, Ctrl+Alt+C and other simulated input.
        if e.flags & LLKHF_INJECTED == 0 {
            let key = physical_key(e.vkCode, e.scanCode, e.flags & LLKHF_EXTENDED != 0);
            let foreground = unsafe { GetForegroundWindow() } as usize;
            if STATE.with(|s| {
                let mut s = s.borrow_mut();
                if s.recording && foreground != s.recording_window {
                    s.recording = false;
                }
                s.event(key, e.flags & LLKHF_UP != 0)
            }) {
                return 1;
            }
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, w, l) }
}
pub struct Hook(HHOOK);
impl Hook {
    pub fn install() -> Result<Self, String> {
        let h =
            unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), std::ptr::null_mut(), 0) };
        if h.is_null() {
            Err(format!(
                "Горячие клавиши недоступны: {}",
                std::io::Error::last_os_error()
            ))
        } else {
            Ok(Self(h))
        }
    }
}
impl Drop for Hook {
    fn drop(&mut self) {
        unsafe {
            UnhookWindowsHookEx(self.0);
        }
    }
}
pub fn listen(keys: Bindings, recording: bool) {
    let foreground = unsafe { GetForegroundWindow() } as usize;
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.bindings = Some(keys);
        if recording && !s.recording {
            s.recording_window = foreground;
        }
        s.recording = recording;
        if !recording {
            s.captured = None;
        }
    });
}
pub fn poll() -> ([bool; 3], Option<Bind>) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let mut hits = std::mem::take(&mut s.hits);
        // Avoid carrying physical modifiers into the first game click.
        if !hits[1] && s.pressed.range(160..=165).next().is_some() {
            s.hits[0] = hits[0];
            hits[0] = false;
        }
        (hits, s.captured.take())
    })
}
pub fn assign(keys: &mut Bindings, index: usize, key: Bind) -> bool {
    if key.key == 27 {
        return true;
    }
    if keys
        .iter()
        .enumerate()
        .any(|(i, k)| i != index && *k == key)
    {
        return false;
    }
    keys[index] = key;
    true
}
#[test]
fn capture_and_match_exact_modifiers_once() {
    let mut s = State {
        recording: true,
        ..Default::default()
    };
    for k in [163, 164, 160] {
        assert!(!s.event(k, false));
    }
    let k = physical_key(35, 0x4f, false);
    assert_eq!(k, 97);
    assert_eq!(physical_key(35, 0x4f, true), 35);
    assert!(s.event(k, false));
    let bind = s.captured.unwrap();
    assert_eq!(bind.label(), "Ctrl+Alt+Shift+NumPad 1");
    let mut keys = defaults();
    assert!(assign(&mut keys, 1, bind));
    assert!(!assign(&mut keys, 2, bind));
    s.bindings = Some(keys);
    s.recording = false;
    s.event(k, false);
    assert_eq!(s.hits, [false; 3]);
    s.event(k, true);
    s.event(k, false);
    s.event(160, true);
    s.event(k, false);
    assert_eq!(s.hits, [false, true, false]);
}
#[test]
fn migrate_split_start_and_resume_once() {
    let old = [97, 98, 113, 99].map(Bind::plain);
    let load = |v: serde_json::Value| {
        serde_json::from_value::<crate::Config>(serde_json::json!({"bindings":v}))
            .unwrap()
            .bindings
    };
    assert_eq!(
        load(serde_json::json!(old)).map(Bind::label),
        ["NumPad 1", "NumPad 2", "NumPad 3"]
    );
    let custom = Bind { key: 65, mods: 3 };
    let mut old = old;
    old[3] = custom;
    assert_eq!(load(serde_json::json!(old))[2], custom);
    let saved = [custom, Bind::plain(114), Bind::plain(99)];
    assert_eq!(load(serde_json::json!(saved)), saved);
    assert_eq!(legacy_pass(98), defaults());
}
