use crate::{
    input::{self, Input},
    log,
    model::{Grid, Plan, Point},
    selection,
};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};
use std::{sync::Arc, thread, time::Duration};

pub const ORBS: [(usize, &str); 4] = [
    (3, "Orb of Alteration"),
    (4, "Orb of Augmentation"),
    (8, "Orb of Transmutation"),
    (9, "Orb of Annulment"),
];

#[derive(Clone, Copy, PartialEq, Default, Serialize, Deserialize, Debug)]
pub enum Layout {
    #[default]
    Special,
    Essence,
    Normal,
    Quad,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Stack {
    pub name: String,
    pub count: usize,
    pub point: Point,
}
pub fn count(text: &str, name: &str) -> Option<usize> {
    if !text.lines().any(|line| line.trim() == name) {
        return None;
    }
    let value = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("Stack Size:"))
        .unwrap_or("1")
        .split('/')
        .next()?
        .replace(|c: char| c.is_whitespace() || c == ',', "")
        .parse()
        .ok()?;
    (value > 0).then_some(value)
}
fn parse(text: &str) -> Option<(String, usize)> {
    let mut lines = text.lines().map(str::trim);
    if !lines.next()?.starts_with("Item Class:") || lines.next()? != "Rarity: Currency" {
        return None;
    }
    let name = lines.next()?;
    if name.is_empty() || name.starts_with("---") {
        return None;
    }
    Some((name.into(), count(text, name)?))
}

// Special tabs have irregular offsets. Several neighbouring probes may hit one icon.
// Limit merging to a single normal slot so adjacent equal stacks remain distinct.
fn consolidate(
    grid: Grid,
    mut hits: BTreeMap<usize, (String, usize)>,
    special: bool,
) -> Vec<Stack> {
    let mut result = Vec::new();
    while let Some((index, item)) = hits.pop_first() {
        let mut points = vec![grid.center(index)];
        if special {
            for other in [index + 1, index + grid.columns, index + grid.columns + 1] {
                if other % grid.columns < index % grid.columns || hits.get(&other) != Some(&item) {
                    continue;
                }
                hits.remove(&other);
                points.push(grid.center(other));
            }
        }
        let n = points.len() as i32;
        let point = (
            points.iter().map(|p| p.0).sum::<i32>() / n,
            points.iter().map(|p| p.1).sum::<i32>() / n,
        );
        result.push(Stack {
            name: item.0,
            count: item.1,
            point,
        });
    }
    result
}

pub fn scan(
    layout: Layout,
    turbo: bool,
    motion: crate::motion::Settings,
    stop: &AtomicBool,
    progress: &AtomicUsize,
) -> Result<Vec<Stack>, String> {
    input::focus_game()?;
    let bounds = input::game_bounds().ok_or("Не удалось определить границы игры")?;
    let grid = selection::panel_grid(bounds, false, layout != Layout::Normal);
    if !grid.valid() {
        return Err("Проверьте размер окна игры".into());
    }
    let mut io = Input {
        expected: input::cursor(),
        motion,
        delay: 0,
        turbo,
        stop,
        mouse_pause: Default::default(),
        selected: false,
        shift: false,
    };
    let mut hits = BTreeMap::new();
    let total = grid.columns * grid.rows;
    log::event(format!("SCAN currency bounds={bounds:?} probes={total}"));
    for index in 0..total {
        if let Some(item) = io
            .read(grid.center(index), false)
            .map_err(|e| scan_error(&io, e))?
            .as_deref()
            .and_then(parse)
        {
            hits.insert(index, item);
        }
        progress.store((index + 1) * 95 / total, Ordering::Relaxed);
    }
    let mut found = Vec::new();
    let candidates = consolidate(
        grid,
        hits,
        matches!(layout, Layout::Special | Layout::Essence),
    );
    let count = candidates.len();
    for (index, stack) in candidates.into_iter().enumerate() {
        progress.store(95 + index * 5 / count, Ordering::Relaxed);
        if let Some((name, count)) = io
            .confirm(stack.point, false)
            .map_err(|e| scan_error(&io, e))?
            .as_deref()
            .and_then(parse)
            && name == stack.name
        {
            log::event(format!("FOUND {name} count={count} {:?}", stack.point));
            found.push(Stack { count, ..stack });
        }
    }
    io.check().map_err(|e| scan_error(&io, e))?;
    if found.is_empty() {
        return Err("Валюта не найдена. Проверьте открытую вкладку и английский текст предметов. Пресет сохранён без изменений.".into());
    }
    progress.store(100, Ordering::Relaxed);
    Ok(found)
}
fn scan_error(io: &Input, error: String) -> String {
    if io.mouse_pause.get() {
        "Поиск отменён из-за движения мыши. Запустите поиск заново.".into()
    } else {
        error
    }
}

pub fn apply(plan: &mut Plan, tab: usize, found: Vec<Stack>) -> usize {
    let mut updated = 0;
    for (id, name) in ORBS {
        let mut points: Vec<_> = found
            .iter()
            .filter(|s| s.name == name)
            .map(|s| s.point)
            .collect();
        if points.is_empty() {
            continue;
        }
        let existing: Vec<_> = plan.currency_tabs[&tab]
            .items
            .iter()
            .copied()
            .filter(|&x| plan.kind(x) == id)
            .collect();
        let id = existing
            .first()
            .copied()
            .unwrap_or_else(|| plan.add_currency(tab, id));
        for &other in existing.iter().skip(1) {
            // Preserve additional named cards and their manual assignments.
            points.retain(|pt| !plan.contains_slot(other, *pt));
        }
        *plan.positions_mut(id, false) = points;
        let mut grid = plan.area(id);
        grid.enabled = false;
        plan.set_area(id, grid);
        updated += 1;
    }
    plan.currency_tabs.get_mut(&tab).unwrap().detected = found;
    updated
}

#[derive(Default)]
pub struct Scanner {
    tab: usize,
    pub requested: bool,
    progress: Arc<AtomicUsize>,
    pub worker: Option<thread::JoinHandle<Result<Vec<Stack>, String>>>,
    summary: String,
}
impl Scanner {
    pub fn controls(
        &mut self,
        ui: &mut egui::Ui,
        plan: &Plan,
        tab: usize,
        preview: &mut Option<Point>,
        en: bool,
    ) {
        let t = |ru: &'static str, us: &'static str| if en { us } else { ru };
        let plan = &plan.currency_tabs[&tab];
        ui.horizontal_wrapped(|ui| {
            if ui.button(t("Найти валюту", "Find currency")).clicked() {
                self.tab = tab;
                self.requested = true;
            }
        });
        ui.small(t("Откройте вкладку в игре. Поиск обновит позиции найденных сфер. Кнопку вкладки для крафта укажите отдельно.","Open the tab in game. Found orbs replace their positions. Set the tab button separately."));
        if self.tab == tab && !self.summary.is_empty() {
            ui.label(&self.summary);
        }
        if !plan.detected.is_empty() {
            ui.collapsing(t("Последний поиск", "Last scan"), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("detected_currency")
                    .max_height(155.)
                    .show(ui, |ui| {
                        for stack in &plan.detected {
                            if ui
                                .label(format!(
                                    "{} × {}   {:?}",
                                    stack.name, stack.count, stack.point
                                ))
                                .hovered()
                            {
                                *preview = Some(stack.point)
                            }
                        }
                    });
            });
        }
    }
}
impl crate::App {
    pub fn scan_currency(&mut self, frame: &eframe::Frame) {
        match crate::overlay::CraftOverlay::start(frame, self.cfg.visibility.scan) {
            Ok(window) => self.overlay = Some(window),
            Err(error) => {
                self.fail(error);
                return;
            }
        }
        self.marker.show(None);
        self.capture = None;
        self.finished = false;
        self.stopped = false;
        self.stop.store(false, Ordering::Relaxed);
        self.scanner.progress.store(0, Ordering::Relaxed);
        let stop = self.stop.clone();
        let progress = self.scanner.progress.clone();
        let turbo = self.cfg.turbo;
        let motion = self.cfg.motion;
        let layout = self.cfg.plans[self.cfg.current].currency_tabs[&self.scanner.tab].layout;
        self.scanner.worker = Some(thread::spawn(move || {
            thread::sleep(Duration::from_millis(180));
            scan(layout, turbo, motion, &stop, &progress)
        }));
    }
    pub fn poll_scan(&mut self, c: &egui::Context, stop_hit: bool) -> bool {
        let Some(worker) = &self.scanner.worker else {
            return false;
        };
        if stop_hit || input::down(27) {
            self.stop.store(true, Ordering::Relaxed)
        }
        if !worker.is_finished() {
            let percent = self.scanner.progress.load(Ordering::Relaxed);
            egui::CentralPanel::default().show(c, |ui| {
                ui.heading(if self.cfg.en {
                    "Scanning open tab"
                } else {
                    "Поиск валюты в открытой вкладке"
                });
                ui.add(egui::ProgressBar::new(percent as f32 / 100.).show_percentage());
                ui.label(format!(
                    "{} {}",
                    if self.cfg.en {
                        "Cancel"
                    } else {
                        "Отмена"
                    },
                    self.cfg.bindings[1].label()
                ));
            });
            return true;
        }
        let result = self.scanner.worker.take().unwrap().join();
        self.overlay = None;
        c.send_viewport_cmd(egui::ViewportCommand::Focus);
        if self.stop.load(Ordering::Relaxed) {
            self.message = "Поиск отменён".into();
        } else {
            match result {
                Ok(Ok(found)) => {
                    let count = found.len();
                    let updated = apply(
                        &mut self.cfg.plans[self.cfg.current],
                        self.scanner.tab,
                        found,
                    );
                    self.save();
                    self.message = format!(
                        "{} · {} {count} · {} {updated}/4",
                        self.message,
                        if self.cfg.en {
                            "Stacks"
                        } else {
                            "Стопок"
                        },
                        if self.cfg.en {
                            "Updated"
                        } else {
                            "Обновлено"
                        }
                    );
                }
                Ok(Err(e)) => self.fail(e),
                Err(_) => self.fail("Ошибка поиска валюты".into()),
            }
        }
        self.scanner.summary = self.message.clone();
        log::event(format!("SCAN {}", self.message));
        false
    }
}

#[test]
fn irregular_slots_and_regular_stacks() {
    let grid = Grid {
        enabled: true,
        columns: 24,
        rows: 24,
        bounds: Some([(0, 0), (960, 960)]),
    };
    let item=parse("Item Class: Stackable Currency\r\nRarity: Currency\r\nOrb of Alteration\r\n--------\r\nStack Size: 4\u{a0}337/20").unwrap();
    let hits = [0, 1, 24, 25, 2, 3, 26, 27]
        .into_iter()
        .map(|i| (i, item.clone()))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(consolidate(grid, hits.clone(), false).len(), 8);
    let found = consolidate(grid, hits, true);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].count, 4337);
    let mut plan = Plan::default();
    plan.points[4].push((99, 99));
    plan.migrate_currency();
    let tab = *plan.currency_tabs.keys().next().unwrap();
    assert_eq!(apply(&mut plan, tab, found), 1);
    assert_eq!(plan.currency_slots(3), [(tab, (40, 40)), (tab, (120, 40))]);
    assert_eq!(plan.currency_slots(4), [(tab, (99, 99))]);
}
#[test]
fn essence_and_non_currency() {
    assert_eq!(
        parse(
            "Item Class: Stackable Currency\nRarity: Currency\nDeafening Essence of Greed\n--------\nStack Size: 12/9"
        ),
        Some(("Deafening Essence of Greed".into(), 12))
    );
    assert_eq!(
        parse("Item Class: Utility Flasks\nRarity: Magic\nGranite Flask"),
        None
    );
}
#[test]
fn scan_updates_only_the_selected_tab() {
    let mut p = Plan::default();
    let a = p.add_currency_tab();
    let b = p.add_currency_tab();
    for (tab, x) in [(a, 12), (b, 25), (a, 30)] {
        apply(
            &mut p,
            tab,
            vec![Stack {
                name: ORBS[0].1.into(),
                count: 15,
                point: (x, 4),
            }],
        );
    }
    assert_eq!(p.currency_slots(3), [(a, (30, 4)), (b, (25, 4))]);
    assert_eq!(p.currency_tabs[&b].detected[0].point, (25, 4));
}
