use crate::model::{Grid, Point};
use serde::{Deserialize, Serialize};
use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub delay_ms: u64,
    pub turbo_tab_ms: u64,
    pub hover_ms: u64,
    pub turbo_hover_ms: u64,
    pub smooth: bool,
    pub travel_ms: u64,
    pub variation: u32,
    pub spread: u32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            delay_ms: 10,
            turbo_tab_ms: 30,
            hover_ms: 30,
            turbo_hover_ms: 11,
            smooth: true,
            travel_ms: 50,
            variation: 25,
            spread: 40,
        }
    }
}

fn sample(max: u32) -> u32 {
    if max == 0 {
        return 0;
    }
    let mut bytes = [0u8; 4];
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            4,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status < 0 {
        return max / 2;
    }
    ((u64::from(u32::from_ne_bytes(bytes)) * (u64::from(max) + 1)) >> 32) as u32
}
impl Settings {
    pub fn smooth_enabled(self, turbo: bool) -> bool {
        self.smooth && !turbo
    }
    pub fn delay(self, base: u64, turbo: bool) -> u64 {
        if turbo {
            return 0;
        }
        base.saturating_add(u64::from(sample(self.delay_ms.min(1000) as u32)))
    }
    pub fn hover_delay(self, turbo: bool) -> u64 {
        (if turbo {
            self.turbo_hover_ms
        } else {
            self.hover_ms
        })
        .min(5000)
    }

    pub fn tab_delay(self, base: u64, turbo: bool) -> u64 {
        if turbo {
            self.turbo_tab_ms.clamp(30, 5000)
        } else {
            self.delay(base, false)
        }
    }
    pub fn duration(self, distance: f64) -> u64 {
        let base = self.travel_ms.clamp(1, 2000);
        let delta = base * u64::from(self.variation.min(90)) / 100;
        let duration = base - delta + u64::from(sample((2 * delta) as u32));
        // A small correction inside the current cell needs only a few frames.
        if distance < 10. {
            duration.div_ceil(4)
        } else {
            duration
        }
    }
    pub fn aim(self, center: Point, grid: Option<Grid>, repeat: bool, previous: Point) -> Point {
        let spread = self.spread.min(100) as i32;
        let (rx, ry) = grid.filter(|g| g.enabled && g.valid()).map_or((6, 6), |g| {
            let [(x, y), (r, b)] = g.bounds.unwrap();
            // Leave a margin even at maximum spread and on fractional cell widths.
            let radius = |size: i32, n: usize| ((size / n as i32 - 1) / 2 - 2).max(0);
            (radius(r - x, g.columns), radius(b - y, g.rows))
        });
        let radius = |r: i32| {
            let v = (i64::from(r) * i64::from(spread) / 100) as i32;
            if repeat { v.min(1) } else { v }
        };
        let (rx, ry) = (radius(rx), radius(ry));
        let offset = |r: i32| sample((2 * r) as u32) as i32 - r;
        let mut pt = (
            center.0.saturating_add(offset(rx)),
            center.1.saturating_add(offset(ry)),
        );
        if pt == previous && (rx > 0 || ry > 0) {
            if rx > 0 {
                pt.0 = if pt.0 > center.0 { pt.0 - 1 } else { pt.0 + 1 }
            } else {
                pt.1 = if pt.1 > center.1 { pt.1 - 1 } else { pt.1 + 1 }
            }
        }
        pt
    }
}

pub struct Curve {
    from: Point,
    to: Point,
    bend: f64,
}
impl Curve {
    pub fn new(from: Point, to: Point) -> Self {
        let sign = if sample(1) == 0 { -1. } else { 1. };
        Self {
            from,
            to,
            bend: sign * (0.05 + f64::from(sample(100)) * 0.001),
        }
    }
    // Rounding and screen-edge clipping can turn a forward curve sample into
    // a sideways or backward pixel. Skip those samples instead of backtracking.
    pub fn advances(&self, last: Point, next: Point) -> bool {
        let delta = |a: Point, b: Point| {
            (
                i128::from(a.0) - i128::from(b.0),
                i128::from(a.1) - i128::from(b.1),
            )
        };
        let dot = |a: (i128, i128), b: (i128, i128)| a.0 * b.0 + a.1 * b.1;
        let axis = delta(self.to, self.from);
        let before = delta(self.to, last);
        let after = delta(self.to, next);
        dot(delta(next, last), axis) > 0
            && dot(after, axis) >= 0
            && dot(after, after) < dot(before, before)
    }
    pub fn at(&self, t: f64) -> Point {
        let t = t.clamp(0., 1.);
        let t = t * t * (3. - 2. * t);
        let (x, y) = (f64::from(self.from.0), f64::from(self.from.1));
        let (dx, dy) = (f64::from(self.to.0) - x, f64::from(self.to.1) - y);
        let d = dx.hypot(dy);
        let arc = if d < 3. {
            0.
        } else {
            4. * t * (1. - t) * self.bend * (180. / d).min(1.)
        };
        (
            (x + dx * t - dy * arc).round() as i32,
            (y + dy * t + dx * arc).round() as i32,
        )
    }
}

#[test]
fn bounds_and_short_shift_paths() {
    let g = Grid {
        enabled: true,
        columns: 24,
        rows: 24,
        bounds: Some([(-879, 3), (-10, 872)]),
    };
    let s = Settings {
        spread: 100,
        ..Default::default()
    };
    let c = g.center(0);
    let mut last = c;
    for _ in 0..256 {
        let pt = s.aim(c, Some(g), false, c);
        assert!((-877..-845).contains(&pt.0) && (5..37).contains(&pt.1));
        let next = s.aim(c, Some(g), true, last);
        assert_ne!(last, next);
        let path = Curve::new(last, next);
        for i in 0..=20 {
            let p = path.at(i as f64 / 20.);
            assert!(p.0.abs_diff(c.0) <= 1 && p.1.abs_diff(c.1) <= 1)
        }
        last = next;
        assert!((150..=160).contains(&s.delay(150, false)));
        assert!((38..=62).contains(&s.duration(500.)));
    }
    let path = Curve::new((0, 0), (500, 0));
    assert_eq!(path.at(0.), (0, 0));
    assert_eq!(path.at(1.), (500, 0));
    assert_ne!(path.at(0.5).1, 0);
    let off = Settings {
        spread: 0,
        delay_ms: 0,
        ..s
    };
    assert_eq!(off.aim(c, Some(g), false, c), c);
    assert_eq!(off.delay(150, false), 150);
}

#[test]
fn held_clicks_stay_in_the_first_cell_without_drift() {
    let g = Grid {
        enabled: true,
        columns: 12,
        rows: 5,
        bounds: Some([(30, 20), (873, 373)]),
    };
    let settings = Settings {
        spread: 100,
        ..Default::default()
    };
    for cell in 0..60 {
        let center = g.center(cell);
        let anchor = settings.aim(center, Some(g), false, center);
        let mut previous = anchor;
        for _ in 0..100 {
            let next = settings.aim(anchor, Some(g), true, previous);
            assert_ne!(previous, next);
            assert!(next.0.abs_diff(anchor.0) <= 1 && next.1.abs_diff(anchor.1) <= 1);
            assert!(next.0.abs_diff(center.0) < 35 && next.1.abs_diff(center.1) < 35);
            previous = next;
        }
    }
}
#[test]
fn rounded_paths_always_advance_toward_target() {
    for target in [
        (1, 0),
        (2, -1),
        (0, 600),
        (-500, 2),
        (700, 400),
        (-120, -200),
    ] {
        for bend in [-0.15, 0.05, 0.15] {
            let curve = Curve {
                from: (0, 0),
                to: target,
                bend,
            };
            let mut last = curve.from;
            let distance = |p: Point| f64::from(p.0 - target.0).hypot(f64::from(p.1 - target.1));
            for i in 1..=500 {
                let p = curve.at(i as f64 / 500.);
                if curve.advances(last, p) {
                    assert!(distance(p) < distance(last));
                    assert!((p.0 - last.0) * target.0 + (p.1 - last.1) * target.1 > 0);
                    last = p;
                }
            }
            assert_eq!(last, target);
        }
    }
}
#[test]
fn speed_mode_skips_timing_but_keeps_click_spread() {
    let settings = Settings::default();
    assert!(settings.smooth_enabled(false));
    assert!(!settings.smooth_enabled(true));
    for base in [0, 150, 500, 5000] {
        assert_eq!(settings.delay(base, true), 0);
    }
    let center = (100, 100);
    assert_ne!(settings.aim(center, None, false, center), center);
    assert!(settings.delay(500, false) >= 500);
}
#[test]
fn hover_delays_migrate_and_save_independently() {
    let mut settings: Settings = serde_json::from_str(r#"{"turbo_tab_ms":75}"#).unwrap();
    assert_eq!(settings.hover_delay(false), 30);
    assert_eq!(settings.hover_delay(true), 11);
    settings.turbo_hover_ms = 19;
    settings.hover_ms = 45;
    let saved: Settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
    assert_eq!(saved.hover_delay(false), 45);
    assert_eq!(saved.hover_delay(true), 19);
    assert_eq!(saved.tab_delay(100, true), 75);
}
#[test]
fn speed_mode_has_separate_tab_delay() {
    let mut settings: Settings = serde_json::from_str("{}").unwrap();
    assert_eq!(settings.tab_delay(500, true), 30);
    settings.turbo_tab_ms = 75;
    assert_eq!(settings.tab_delay(500, true), 75);
    assert_eq!(settings.delay(150, true), 0);
    assert!((500..=510).contains(&settings.tab_delay(500, false)));
}
