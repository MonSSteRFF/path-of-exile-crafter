#![windows_subsystem = "windows"]
mod currency;
mod hotkeys;
mod input;
mod log;
mod marker;
mod model;
mod motion;
mod overlay;
mod placement;
mod presets;
mod run;
mod selection;
mod ui;
use eframe::egui::*;
use model::*;
use run::*;
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Config {
    plans: Vec<Plan>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unavailable: Vec<Plan>,
    current: usize,
    light: bool,
    topmost: bool,
    en: bool,
    visibility: overlay::Visibility,
    motion: motion::Settings,
    turbo: bool,
    #[serde(deserialize_with = "hotkeys::deserialize")]
    bindings: hotkeys::Bindings,
    click_limits: [usize; 2],
}
impl Default for Config {
    fn default() -> Self {
        Self {
            plans: vec![Plan::default()],
            unavailable: vec![],
            current: 0,
            light: false,
            topmost: false,
            en: false,
            visibility: Default::default(),
            motion: Default::default(),
            turbo: false,
            bindings: hotkeys::defaults(),
            click_limits: [5, 240],
        }
    }
}
fn app_dir() -> std::path::PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned()
}
fn path() -> std::path::PathBuf {
    app_dir().join("saves").join("presets.json")
}
fn prepare_saves(root: &std::path::Path) -> std::io::Result<()> {
    let saves = root.join("saves");
    std::fs::create_dir_all(&saves)?;
    for name in ["presets.json", "runtime-ms.txt"] {
        let old = root.join(name);
        let new = saves.join(name);
        if old.try_exists()? && !new.try_exists()? {
            std::fs::rename(old, new)?;
        }
    }
    Ok(())
}
#[test]
fn migrate_legacy_saves_without_overwriting_existing_data() {
    let root = std::env::temp_dir().join(format!(
        "poe-saves-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    for name in ["presets.json", "runtime-ms.txt"] {
        std::fs::write(root.join(name), name).unwrap();
    }
    prepare_saves(&root).unwrap();
    std::fs::write(root.join("presets.json"), "older").unwrap();
    prepare_saves(&root).unwrap();
    for name in ["presets.json", "runtime-ms.txt"] {
        let file = root.join("saves").join(name);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), name);
        std::fs::remove_file(file).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(root.join("presets.json")).unwrap(),
        "older"
    );
    std::fs::remove_file(root.join("presets.json")).unwrap();
    std::fs::remove_dir(root.join("saves")).unwrap();
    std::fs::remove_dir(root).unwrap();
}
type CraftWorker = thread::JoinHandle<(Job, Result<(), String>, bool)>;
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Page {
    Crafter,
    Filters,
    Layout,
    Settings,
}
struct App {
    scanner: currency::Scanner,
    db: Arc<Catalog>,
    cfg: Config,
    saved: Vec<u8>,
    search: [String; 2],
    page: Page,
    capture: Option<(usize, bool)>,
    picking: Option<((usize, bool), selection::PointSession)>,
    selection: Option<(usize, selection::Session)>,
    show_grid: Option<model::Grid>,
    editing_area: Option<usize>,

    marker: marker::Marker,
    keyboard: Result<hotkeys::Hook, String>,
    binding: Option<usize>,
    binding_conflict: bool,
    delete_preset: bool,
    stop: Arc<AtomicBool>,
    status: Arc<Mutex<Status>>,
    worker: Option<CraftWorker>,
    overlay: Option<overlay::CraftOverlay>,
    sample: Option<overlay::Sample>,
    sample_window: Option<overlay::Preview>,
    paused: Option<Job>,
    message: String,
    last_report: String,
    last_plan: Option<Plan>,
    preview: Option<Point>,
    reset: bool,
    finished: bool,
    stopped: bool,
    failed: bool,
    logged_state: &'static str,
}
impl App {
    fn new() -> Self {
        let mut cfg: Config = std::fs::read(path())
            .ok()
            .and_then(|s| {
                let mut cfg: Config = serde_json::from_slice(&s).ok()?;
                let old: serde_json::Value = serde_json::from_slice(&s).ok()?;
                if old.get("bindings").is_none() {
                    let key = |name: &str| old[name].as_i64().and_then(|v| i32::try_from(v).ok());
                    cfg.bindings = hotkeys::legacy_pass(key("pass_key").unwrap_or(99));
                }
                Some(cfg)
            })
            .unwrap_or_default();
        let db: Catalog = serde_json::from_str(include_str!("catalog.json")).unwrap();
        cfg.plans.append(&mut cfg.unavailable);
        let mut current = 0;
        for (index, p) in std::mem::take(&mut cfg.plans).into_iter().enumerate() {
            if db.contains_key(&p.base) {
                if index == cfg.current {
                    current = cfg.plans.len()
                }
                cfg.plans.push(p)
            } else {
                cfg.unavailable.push(p)
            }
        }
        cfg.current = current;
        let message = if cfg.unavailable.is_empty() {
            String::new()
        } else {
            format!(
                "Сохранены пресеты с неизвестной базой в saves/presets.json (unavailable): {}",
                cfg.unavailable.len()
            )
        };
        if cfg.plans.is_empty() {
            cfg.plans.push(Plan::default())
        }
        for p in &mut cfg.plans {
            p.migrate_currency()
        }
        cfg.current = cfg.current.min(cfg.plans.len() - 1);
        Self {
            db: Arc::new(db),
            scanner: Default::default(),
            saved: vec![],
            cfg,
            search: Default::default(),
            page: Page::Crafter,
            capture: None,
            picking: None,
            selection: None,
            show_grid: None,
            editing_area: None,

            marker: Default::default(),
            keyboard: hotkeys::Hook::install(),
            binding: None,
            binding_conflict: false,
            delete_preset: false,
            stop: Default::default(),
            status: Default::default(),
            worker: None,
            overlay: None,
            sample: None,
            sample_window: None,
            paused: None,
            message,
            last_report: String::new(),
            last_plan: None,
            preview: None,
            reset: false,
            finished: false,
            stopped: false,
            failed: false,
            logged_state: "STARTUP",
        }
    }
    fn save(&mut self) {
        self.message = match self.persist() {
            Ok(_) if self.cfg.en => "Saved to saves/presets.json".into(),
            Ok(_) => "Сохранено в saves/presets.json".into(),
            Err(e) => e.to_string(),
        }
    }
    fn can_stop(&self) -> bool {
        self.paused.is_some() || (self.worker.is_some() && !self.reset)
    }
    fn state_name(&self) -> &'static str {
        if self.scanner.worker.is_some() {
            "SCANNING"
        } else if self.picking.is_some() || self.selection.is_some() {
            "MAPPING"
        } else if self.worker.is_some() {
            if self.reset { "STOPPING" } else { "RUNNING" }
        } else if self.paused.is_some() {
            "PAUSED"
        } else if self.finished {
            "COMPLETED"
        } else if self.stopped && self.failed {
            "ERROR"
        } else if self.stopped {
            "STOPPED"
        } else {
            "IDLE"
        }
    }
    fn record_state(&mut self) {
        let next = self.state_name();
        if self.logged_state == next {
            return;
        }
        let detail = if matches!(next, "PAUSED" | "ERROR") {
            self.message.replace('\n', " | ")
        } else {
            String::new()
        };
        log::event(format!(
            "STATUS {} -> {} {}",
            self.logged_state, next, detail
        ));
        self.logged_state = next;
    }
    fn clear_progress(&mut self) {
        self.failed = false;
        *self.status.lock().unwrap() = Status::default();
        self.last_plan = None;
        self.paused = None;
        self.finished = false;
        self.stopped = true;
        self.reset = false;
        self.overlay = None;
        self.marker.show(None);
        self.message.clear();
    }
    fn stop_run(&mut self) {
        self.reset = true;
        self.finished = false;
        self.stop.store(true, Ordering::Relaxed);
        self.paused = None;
        self.capture = None;
        self.message.clear();
        if self.worker.is_none() {
            self.clear_progress();
            log::event("STOP paused run ended");
        }
    }
    fn fail(&mut self, error: String) {
        log::event(format!("STOP {error}"));
        if self.paused.is_none() {
            self.clear_progress();
            self.failed = true;
        }
        self.message = error;
    }
    fn start(&mut self, frame: &eframe::Frame) {
        if self.worker.is_some() {
            return;
        }
        let current = &self.cfg.plans[self.cfg.current];
        // Queued tasks reference the original card IDs, coordinates and item identities.
        let mut p = if self.paused.is_some() {
            let Some(mut snapshot) = self.last_plan.clone() else {
                self.message = "Нет сохранённого плана партии".into();
                return;
            };
            snapshot.click = current.click;
            snapshot.tab = current.tab;
            snapshot
        } else {
            current.clone()
        };
        if let Err(e) = p
            .resolve_slots()
            .and_then(|_| p.validate(&self.db[&p.base]))
        {
            self.fail(e);
            return;
        }
        // A manually enabled overlay already owns the original window styles.
        if self.overlay.is_none() {
            match overlay::CraftOverlay::start(frame, self.cfg.visibility.craft) {
                Ok(overlay) => self.overlay = Some(overlay),
                Err(error) => {
                    self.fail(error);
                    return;
                }
            }
        }
        log::event(format!(
            "START CRAFT base={} filters={:?} open_slots={:?} resume={} click_ms={} tab_ms={}",
            p.base,
            p.filters,
            p.open_slots,
            self.paused.is_some(),
            p.click,
            p.tab
        ));
        self.save();
        self.capture = None;
        self.reset = false;
        self.finished = false;
        self.stopped = false;
        self.failed = false;
        self.page = Page::Crafter;
        let turbo = self.cfg.turbo;
        let motion = self.cfg.motion;
        log::set_limits(if turbo { [0, 0] } else { self.cfg.click_limits });
        log::event(format!("TURBO {turbo}"));
        if self.paused.is_none() {
            log::reset_run_totals();
            self.last_plan = Some(p.clone());
        }
        let mut job = self.paused.take().unwrap_or_else(|| Job::new(&p));
        *self.status.lock().unwrap() = job.status.clone();
        let (db, status, stop) = (self.db.clone(), self.status.clone(), self.stop.clone());
        stop.store(false, Ordering::Relaxed);
        self.message.clear();
        log::click_event("START");
        self.worker = Some(thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            if stop.load(Ordering::Relaxed) {
                return (job, Err("Остановлено пользователем".into()), false);
            }
            if let Err(error) = input::focus_game() {
                return (job, Err(error), false);
            }
            thread::sleep(Duration::from_millis(150));
            let mut io = input::Input {
                mouse_pause: Default::default(),
                expected: input::cursor(),
                motion,
                turbo,
                delay: if turbo { 0 } else { p.click.max(30) },
                stop: &stop,
                selected: false,
                shift: false,
            };
            let _active_craft = log::begin_craft();
            let result = job.run(&p, &db[&p.base], &mut io, |s| {
                let mut current = status.lock().unwrap();
                if current.text != s.text {
                    log::event(format!("STAGE {} -> {}", current.text, s.text));
                }
                *current = s.clone()
            });
            (job, result, io.mouse_pause.get())
        }));
    }
    fn update_frame(&mut self, c: &Context, frame: &mut eframe::Frame) {
        log::checkpoint(false);
        c.request_repaint_after(Duration::from_millis(25));
        let (mut hit, captured) = hotkeys::poll();
        self.sample = None;
        if hit.iter().any(|&v| v) {
            self.sample_window = None;
        }
        if let Some(i) = self.binding {
            hit = [false; 3];
            if self.page != Page::Settings || !c.input(|i| i.focused) {
                self.binding = None;
            } else if let Some(key) = captured {
                self.binding_conflict = !hotkeys::assign(&mut self.cfg.bindings, i, key);
                if !self.binding_conflict {
                    self.binding = None;
                }
            }
        }
        if let Some((_, session)) = &self.picking {
            if !session.is_finished() {
                let status = self.status.lock().unwrap().clone();
                self.draw(c, &status, false, false, &mut false, &mut false);
                return;
            }
            self.overlay = None;
            let ((id, tab), session) = self.picking.take().unwrap();
            match session.join() {
                Ok(Ok(Some(pt))) => {
                    let plan = &mut self.cfg.plans[self.cfg.current];
                    if !tab {
                        let mut g = plan.area(id);
                        g.enabled = false;
                        plan.set_area(id, g);
                    }
                    let points = plan.positions_mut(id, tab);
                    if tab {
                        points.clear()
                    }
                    if !points.contains(&pt) {
                        points.push(pt)
                    }
                    self.save();
                }
                Ok(Ok(None)) => self.message.clear(),
                Ok(Err(e)) => self.message = e,
                Err(_) => self.message = "Ошибка записи точки".into(),
            }
            c.send_viewport_cmd(ViewportCommand::Focus);
        }
        if self.poll_scan(c, hit[1]) {
            return;
        }
        if let Some((_, session)) = &self.selection {
            if !session.is_finished() {
                return;
            }
            let (i, session) = self.selection.take().unwrap();
            match session.join() {
                Ok(Ok(Some(grid))) => {
                    let p = &mut self.cfg.plans[self.cfg.current];
                    let old = p.area(i);
                    if (old.columns, old.rows) != (grid.columns, grid.rows) {
                        p.excluded.remove(&i);
                    }
                    p.set_area(i, grid);
                    self.save();
                }
                Ok(Ok(None)) => {}
                Ok(Err(e)) => self.message = e,
                Err(_) => self.message = "Ошибка разметки".into(),
            }
            c.send_viewport_cmd(ViewportCommand::Focus);
        }
        if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
            self.overlay = None;
            match self.worker.take().unwrap().join() {
                Ok(_) if self.reset => {
                    log::event("STOP requested by user");
                    log::click_event("STOP requested by user");
                    self.clear_progress();
                }
                Ok((j, r, mouse_pause)) => {
                    *self.status.lock().unwrap() = j.status.clone();
                    self.finished = r.is_ok();
                    self.stopped = false;
                    match r {
                        Ok(()) => {
                            log::click_event("DONE");
                            log::event(format!(
                                "DONE items={} rolls={}",
                                j.status.done, j.status.rolls
                            ));
                            self.message.clear()
                        }
                        Err(e) => {
                            let message = match j.interrupted_move() {
                                Some(pt) => format!("Проверьте перенос в {pt:?}. {e}"),
                                None => e,
                            };
                            if mouse_pause || j.output_full {
                                log::event(format!("PAUSE {message}"));
                                self.message = message;
                                self.paused = Some(j)
                            } else {
                                let (_, cps, cpm) = log::activity();
                                let stage = if j.status.text.is_empty() {
                                    "Path of Exile"
                                } else {
                                    &j.status.text
                                };
                                let point = j
                                    .status
                                    .point
                                    .map(|pt| format!(" {pt:?}"))
                                    .unwrap_or_default();
                                let report = format!(
                                    "{message}\n{stage}{point} · CPS {cps:.2} · CPM {cpm:.2}"
                                );
                                log::click_event(format!("STOP {}", report.replace('\n', " | ")));
                                log::event(report.replace('\n', " | "));
                                self.last_report = report;
                                self.fail(message)
                            }
                        }
                    }
                }
                Err(_) => self.fail("Worker error".into()),
            }
        }
        self.record_state();
        if hit[2] && self.worker.is_none() {
            if self.overlay.is_some() {
                self.overlay = None;
            } else {
                match overlay::CraftOverlay::start(frame, self.cfg.visibility.manual) {
                    Ok(window) => self.overlay = Some(window),
                    Err(e) => self.message = e,
                }
            }
        }
        let mut start = hit[0];
        let mut stop = hit[1] && self.can_stop();
        self.preview = None;
        self.show_grid = None;
        let running = self.worker.is_some();
        let paused = self.paused.is_some();
        let s = self.status.lock().unwrap().clone();

        self.draw(c, &s, running, paused, &mut start, &mut stop);
        if start || self.overlay.is_some() || self.page != Page::Settings || !c.input(|i| i.focused)
        {
            self.sample = None;
        }
        if self.sample_window.as_ref().map(|p| p.sample) != self.sample {
            self.sample_window = None;
            self.sample_window = self
                .sample
                .and_then(|sample| overlay::Preview::new(frame, sample));
        }
        if let Err(e) = self.persist() {
            self.message = e.to_string()
        }
        if self.capture.is_some() && !running && !stop {
            self.marker.show(None);
            match overlay::CraftOverlay::start(frame, self.cfg.visibility.picking) {
                Ok(window) => {
                    self.overlay = Some(window);
                    self.picking = Some((
                        self.capture.take().unwrap(),
                        selection::pick_point(self.cfg.visibility.point_shade),
                    ));
                }
                Err(e) => {
                    self.capture = None;
                    self.message = e;
                }
            }
            return;
        }
        if stop {
            self.stop_run();
            c.request_repaint();
        } else if std::mem::take(&mut self.scanner.requested)
            && !running
            && self.selection.is_none()
        {
            self.scan_currency(frame);
            return;
        } else if start && self.selection.is_none() && self.start_blocker().is_none() {
            self.start(frame)
        }
        let outline = self.show_grid.and_then(|g| g.bounds.map(|b| (g, b)));
        self.marker.set_visibility(self.cfg.visibility.lines);
        self.marker
            .show(if self.sample == Some(overlay::Sample::Lines) {
                let (x, y) = input::cursor();
                Some(((x - 150, y - 70), (x - 30, y + 50), 4, 4))
            } else if let Some((g, [a, b])) = outline {
                Some((a, b, g.columns, g.rows))
            } else {
                self.preview
                    .map(|(x, y)| ((x - 10, y - 10), (x + 10, y + 10), 1, 1))
            });
    }
}
impl eframe::App for App {
    fn update(&mut self, c: &Context, frame: &mut eframe::Frame) {
        self.record_state();
        self.update_frame(c, frame);
        if self.page != Page::Settings {
            self.binding = None;
        }
        hotkeys::listen(self.cfg.bindings, self.binding.is_some());
        self.record_state();
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.scanner.worker.take() {
            let _ = worker.join();
        }
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
        self.save();
        log::checkpoint(true);
        log::event(format!("STATUS {} -> EXIT", self.logged_state));
        log::event("EXIT")
    }
}
fn main() -> eframe::Result {
    prepare_saves(&app_dir()).map_err(|e| eframe::Error::AppCreation(e.into()))?;
    log::uptime();
    let mut app = App::new();
    if let Err(error) = log::init() {
        app.message = if app.cfg.en {
            format!("Could not open log: {error}")
        } else {
            format!("Не удалось открыть журнал: {error}")
        };
    }
    match &app.keyboard {
        Ok(_) => log::event(format!(
            "HOTKEYS ready {:?}",
            app.cfg.bindings.map(hotkeys::Bind::label)
        )),
        Err(error) => {
            log::event(format!("HOTKEYS error {error}"));
            app.message = error.clone();
        }
    }
    let topmost = app.cfg.topmost;
    eframe::run_native(
        "PoE Crafter",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_icon(ui::app_icon())
                .with_inner_size([788., 875.])
                .with_min_inner_size([350., 500.])
                .with_window_level(if topmost {
                    WindowLevel::AlwaysOnTop
                } else {
                    WindowLevel::Normal
                }),
            ..Default::default()
        },
        Box::new(move |cc| {
            placement::apply(cc);
            ui::configure(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}
#[test]
fn stop_is_available_on_pause_and_unlocks_the_editor() {
    let mut app = App::new();
    assert!(!app.can_stop());
    app.paused = Some(Job::default());
    app.status.lock().unwrap().total = 24;
    app.status.lock().unwrap().done = 13;
    app.message = "pause warning".into();
    app.last_plan = Some(Plan::default());
    assert!(app.can_stop());
    assert_eq!(app.state_name(), "PAUSED");
    assert!(app.start_blocker().is_none());
    app.stop_run();
    assert_eq!(app.state_name(), "STOPPED");
    assert!(app.paused.is_none() && app.worker.is_none() && app.stopped);
    assert_eq!(app.status.lock().unwrap().total, 0);
    assert_eq!(app.status.lock().unwrap().done, 0);
    assert!(app.message.is_empty() && app.last_plan.is_none());
    assert!(!app.can_stop());
}
