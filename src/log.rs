use std::{
    collections::VecDeque,
    fs::{self, File},
    io::{self, Write},
    path::Path,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

static FILE: OnceLock<Mutex<File>> = OnceLock::new();
static CLICK_FILE: OnceLock<Mutex<File>> = OnceLock::new();
#[derive(Default, Clone, Copy)]
pub struct Totals {
    pub clicks: usize,
    pub alteration: usize,
    pub augmentation: usize,
    pub transmutation: usize,
    pub annulment: usize,
}

#[derive(Default)]
struct Activity {
    totals: Totals,
    session_clicks: u64,
    elapsed: Duration,
    started: Option<Instant>,
    recent: VecDeque<Instant>,
    limits: [usize; 2],
}

impl Activity {
    fn click_delay(&self, now: Instant) -> Duration {
        let mut delay = Duration::ZERO;
        for (limit, seconds) in self.limits.into_iter().zip([1, 60]) {
            if limit > 0 && limit <= self.recent.len() {
                let oldest = self.recent[self.recent.len() - limit];
                delay = delay
                    .max(Duration::from_secs(seconds).saturating_sub(now.duration_since(oldest)));
            }
        }
        delay
    }

    fn rates(&self, now: Instant) -> (f64, f64) {
        let active = self
            .started
            .map_or(Duration::ZERO, |start| now.duration_since(start));
        let seconds = (self.elapsed + active).as_secs_f64();
        let cps = if seconds > 0.0 {
            self.session_clicks as f64 / seconds
        } else {
            0.0
        };
        (cps, cps * 60.0)
    }

    fn finish(&mut self, now: Instant) {
        if let Some(start) = self.started.take() {
            self.elapsed += now.duration_since(start);
        }
    }
}

static ACTIVITY: std::sync::LazyLock<Mutex<Activity>> = std::sync::LazyLock::new(Default::default);

static LAUNCH: OnceLock<Instant> = OnceLock::new();
pub fn uptime() -> Duration {
    LAUNCH.get_or_init(Instant::now).elapsed()
}
fn time_path() -> io::Result<std::path::PathBuf> {
    Ok(std::env::current_exe()?.with_file_name("runtime-ms.txt"))
}
pub fn lifetime() -> Duration {
    static PRIOR: OnceLock<Duration> = OnceLock::new();
    let prior = PRIOR.get_or_init(|| {
        Duration::from_millis(
            time_path()
                .ok()
                .and_then(|p| fs::read_to_string(p).ok())
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(0),
        )
    });
    *prior + uptime()
}
pub fn checkpoint(force: bool) {
    static LAST: Mutex<u64> = Mutex::new(0);
    let mut last = LAST.lock().unwrap();
    let now = uptime().as_secs();
    if !force && now.saturating_sub(*last) < 60 {
        return;
    }
    *last = now;
    let result = time_path().and_then(|path| {
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, lifetime().as_millis().to_string())?;
        fs::rename(tmp, path)
    });
    if let Err(e) = result {
        event(format!("TIME save failed {e}"))
    }
    log_time();
}
pub fn active_time() -> Duration {
    let a = ACTIVITY.lock().unwrap();
    a.elapsed + a.started.map_or(Duration::ZERO, |t| t.elapsed())
}
pub fn log_time() {
    let line = format!(
        "TIME uptime_s={:.3} active_craft_s={:.3} lifetime_s={:.3}",
        uptime().as_secs_f64(),
        active_time().as_secs_f64(),
        lifetime().as_secs_f64()
    );
    event(&line);
    click_event(line);
}
pub fn reset_run_totals() {
    ACTIVITY.lock().unwrap().totals = Totals::default();
}

pub fn set_limits(limits: [usize; 2]) {
    ACTIVITY.lock().unwrap().limits = limits;
}

pub fn click_delay() -> Duration {
    ACTIVITY.lock().unwrap().click_delay(Instant::now())
}

pub struct ActiveCraft;

pub fn begin_craft() -> ActiveCraft {
    ACTIVITY.lock().unwrap().started = Some(Instant::now());
    ActiveCraft
}

impl Drop for ActiveCraft {
    fn drop(&mut self) {
        ACTIVITY.lock().unwrap().finish(Instant::now());
        log_time();
    }
}

pub fn activity() -> (Totals, f64, f64) {
    let activity = ACTIVITY.lock().unwrap();
    let (cps, cpm) = activity.rates(Instant::now());
    (activity.totals, cps, cpm)
}

pub fn click(right: bool, point: crate::model::Point, currency: Option<usize>) {
    let (total, cps, cpm) = {
        let mut activity = ACTIVITY.lock().unwrap();
        let now = Instant::now();
        while activity
            .recent
            .front()
            .is_some_and(|at| now.duration_since(*at) >= Duration::from_secs(60))
        {
            activity.recent.pop_front();
        }
        activity.recent.push_back(now);
        activity.session_clicks += 1;
        activity.totals.clicks += 1;
        match currency {
            Some(3) => activity.totals.alteration += 1,
            Some(4) => activity.totals.augmentation += 1,
            Some(9) => activity.totals.annulment += 1,
            Some(8) => activity.totals.transmutation += 1,
            _ => {}
        }
        let (cps, cpm) = activity.rates(now);
        (activity.totals.clicks, cps, cpm)
    };
    let button = if right { "right" } else { "left" };
    click_event(format!(
        "CLICK {button} {point:?} total={total} CPS={cps:.2} CPM={cpm:.2} currency={currency:?}"
    ));
}

pub fn click_event(message: impl std::fmt::Display) {
    if let Some(file) = CLICK_FILE.get()
        && let Ok(mut file) = file.lock()
    {
        let _ = writeln!(file, "{} {message}", timestamp());
    }
}

fn timestamp() -> String {
    let mut time = std::mem::MaybeUninit::uninit();
    let t = unsafe {
        GetLocalTime(time.as_mut_ptr());
        time.assume_init()
    };
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}-{:03}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
    )
}

fn open(dir: &Path) -> io::Result<File> {
    fs::create_dir_all(dir)?;
    let prefix = format!("poe-{}-{}", timestamp(), std::process::id());
    let mut serial = 0;
    let file = loop {
        let path = dir.join(format!("{prefix}-{serial:06}.log"));
        match File::create_new(path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => serial += 1,
            result => break result?,
        }
    };
    let mut logs = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Some(id) = name
            .strip_prefix("poe-")
            .and_then(|s| s.strip_suffix(".log"))
        else {
            continue;
        };
        let fields: Vec<_> = id.split('-').collect();
        if fields.len() == 5
            && fields[0].len() == 8
            && fields[1].len() == 6
            && fields[2].len() == 3
            && fields
                .iter()
                .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            && entry.file_type()?.is_file()
        {
            logs.push((entry.metadata()?.created()?, entry.path()));
        }
    }
    logs.sort();
    for (_, path) in logs.iter().rev().skip(5) {
        if let Err(e) = fs::remove_file(path)
            && e.kind() != io::ErrorKind::NotFound
        {
            return Err(e);
        }
    }
    Ok(file)
}
pub fn init() -> io::Result<()> {
    let dir = std::env::current_exe()?.with_file_name("logs");
    let file = open(&dir)?;
    let _ = FILE.set(Mutex::new(file));
    let _ = CLICK_FILE.set(Mutex::new(open(&dir.join("clicks"))?));
    event(format!("START PoE Crafter {}", env!("CARGO_PKG_VERSION")));
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        event(format!("PANIC {info}"));
        previous(info)
    }));
    Ok(())
}
pub fn event(message: impl std::fmt::Display) {
    if let Some(file) = FILE.get()
        && let Ok(mut file) = file.lock()
    {
        let _ = writeln!(file, "{} {message}", timestamp());
    }
}
#[test]
fn currency_counts_only_application_clicks_and_resets_per_run() {
    reset_run_totals();
    click(true, (10, 20), None);
    click(false, (20, 30), None);
    for id in [3, 3, 4, 8, 9] {
        click(false, (30, 40), Some(id));
    }
    let (totals, _, _) = activity();
    assert_eq!(
        (
            totals.clicks,
            totals.alteration,
            totals.augmentation,
            totals.transmutation,
            totals.annulment
        ),
        (7, 2, 1, 1, 1)
    );
    reset_run_totals();
    let (totals, _, _) = activity();
    assert_eq!(totals.clicks, 0);
}

#[test]
fn both_limits_apply_across_pause_and_run_boundaries() {
    let start = Instant::now();
    let at = |s| start + Duration::from_secs(s);
    let mut activity = Activity::default();
    activity.recent.extend([at(0), at(10), at(10)]);
    assert_eq!(activity.click_delay(at(10)), Duration::ZERO);
    activity.limits = [2, 3];
    assert_eq!(activity.click_delay(at(10)), Duration::from_secs(50));
    activity.limits = [2, 0];
    assert_eq!(activity.click_delay(at(10)), Duration::from_secs(1));
    activity.limits = [0, 3];
    assert_eq!(activity.click_delay(at(60)), Duration::ZERO);
}

#[test]
fn averages_accumulate_only_active_crafting_time() {
    let start = Instant::now();
    let at = |seconds| start + Duration::from_secs(seconds);
    let mut activity = Activity::default();
    assert_eq!(activity.rates(start), (0.0, 0.0));
    activity.started = Some(at(20));
    activity.session_clicks = 12;
    activity.finish(at(26));
    assert_eq!(activity.rates(at(300)), (2.0, 120.0));
    activity.started = Some(at(300));
    activity.session_clicks += 3;
    assert_eq!(activity.rates(at(304)), (1.5, 90.0));
    activity.finish(at(304));
    assert_eq!(activity.rates(at(900)), (1.5, 90.0));
}

#[test]
fn rotation_keeps_five_and_preserves_unrelated_files() {
    let dir = std::env::temp_dir().join(format!("poe-test-{}-{}", std::process::id(), timestamp()));
    fs::create_dir(&dir).unwrap();
    let other = dir.join("poe-other.log");
    File::create(&other).unwrap();
    for n in 0..8 {
        writeln!(open(&dir).unwrap(), "{n}").unwrap()
    }
    let mut remaining = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path != other {
            remaining.push(
                fs::read_to_string(&path)
                    .unwrap()
                    .trim()
                    .parse::<usize>()
                    .unwrap(),
            )
        }
    }
    remaining.sort();
    assert_eq!(remaining, [3, 4, 5, 6, 7]);
    assert!(other.exists());
    fs::remove_dir_all(dir).unwrap();
}
