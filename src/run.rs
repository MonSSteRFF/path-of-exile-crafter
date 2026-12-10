use crate::{input::Input, model::*};
use std::collections::VecDeque;
#[derive(Clone, Copy, Debug, PartialEq)]
enum Task {
    Currency(usize),
    Inventory(Point),
    Scan(usize, usize, Point),
    Load(usize, Point),
    LocateBatch,
    Transmute(usize),
    VerifyMagic(usize),
    Craft(usize),
    Store,
}
#[derive(Default, Clone)]
pub struct Status {
    pub text: String,
    pub done: usize,
    pub total: usize,
    pub skipped: usize,
    pub rolls: usize,
    pub point: Option<Point>,
}
#[derive(Default)]
pub struct Job {
    tasks: VecDeque<Task>,
    bases: Vec<(usize, Point)>,
    planned: bool,
    needs_transmute: bool,
    last_roll: Option<(Action, Item)>,
    pub status: Status,
    inventory: Vec<Point>,
    blocked: std::collections::BTreeSet<Point>,
    normal: std::collections::BTreeSet<Point>,
    transferred: Vec<String>,
    loaded: VecDeque<(Point, String)>,
    outputs: Vec<usize>,
    output_index: usize,
    occupied: std::collections::BTreeSet<Point>,
    pub output_full: bool,
    pending: Option<String>,
    previous: String,
    repeats: u8,
}
impl Job {
    pub fn interrupted_move(&self) -> Option<Point> {
        self.pending.as_ref()?;
        self.status.point
    }
    pub fn new(p: &Plan) -> Self {
        let mut j = Self::default();
        for i in [3, 4, 9] {
            if !p.uses_currency(i) {
                continue;
            }
            j.tasks.push_back(Task::Currency(i))
        }
        for id in p.ids(5) {
            if p.unused_base_area(id) {
                continue;
            }
            let grid = p.area(id);
            if grid.enabled {
                for i in 0..grid.columns * grid.rows {
                    if p.selected(id, i) {
                        j.tasks.push_back(Task::Scan(id, i, grid.center(i)))
                    }
                }
            } else {
                for (i, &pt) in p.positions(id, false).iter().enumerate() {
                    j.tasks.push_back(Task::Scan(id, i, pt))
                }
            }
        }
        for id in p.ids(6) {
            for &pt in p.positions(id, false) {
                j.tasks.push_back(Task::Inventory(pt))
            }
        }
        j
    }
    fn record_item(&mut self, p: &Plan, id: usize, index: usize, pt: Point, eligible: bool) {
        if p.area(id).enabled {
            let Some(cells) = p.area(id).footprint(index, p.size) else {
                self.status.skipped += 1;
                return;
            };
            if cells.iter().any(|c| !p.selected(id, *c)) {
                self.status.skipped += 1;
                return;
            }
            // The current task is popped by the caller after processing.
            self.tasks
                .retain(|task| !matches!(task,Task::Scan(card,i,_) if *card==id && *i!=index && cells.contains(i)));
        }
        if eligible {
            self.bases.push((id, pt));
            self.status.total += 1
        } else {
            self.status.skipped += 1
        }
    }
    fn inventory_item(&mut self, pt: Point, eligible: Option<Item>) {
        if let Some(item) = eligible {
            if item.normal {
                self.needs_transmute = true;
                self.normal.insert(pt);
            }
            self.loaded.push_back((pt, item.identity));
            self.status.total += 1;
        } else {
            self.blocked.insert(pt);
            self.status.skipped += 1;
        }
    }
    fn schedule(&mut self, p: &Plan) -> Result<(), String> {
        self.inventory = p
            .ids(6)
            .into_iter()
            .flat_map(|id| p.positions(id, false).iter().copied())
            .filter(|pt| !self.blocked.contains(pt))
            .collect();
        self.inventory.sort_unstable();
        self.inventory.dedup();
        self.outputs.clear();
        for id in p.ids(7) {
            if !self
                .outputs
                .iter()
                .any(|&old| p.positions(old, true) == p.positions(id, true))
            {
                self.outputs.push(id);
            }
        }
        if self.inventory.is_empty() {
            return Err("Нет мест в инвентаре".into());
        }
        if self.outputs.is_empty() {
            return Err("Нет вкладки результатов".into());
        }
        if self.bases.is_empty() && self.loaded.is_empty() {
            return Err(
                "Нет подходящих баз. Проверьте Normal/Magic, ilvl и английский Ctrl+Alt+C".into(),
            );
        }
        if self.needs_transmute {
            if p.currency_slots(8).is_empty() {
                return Err(
                    "Найдены Normal. Укажите слоты Orb of Transmutation и запустите заново".into(),
                );
            }
            self.tasks.push_back(Task::Currency(8));
        }
        let mut remaining = self.bases.as_slice();
        let mut existing = self.loaded.len();
        while existing > 0 || !remaining.is_empty() {
            let free = self
                .inventory
                .len()
                .checked_sub(existing)
                .ok_or("Проверьте разметку инвентаря")?;
            let (batch, rest) = remaining.split_at(free.min(remaining.len()));
            let count = existing + batch.len();
            self.tasks
                .extend(batch.iter().map(|&(id, src)| Task::Load(id, src)));
            self.tasks.push_back(Task::LocateBatch);
            self.tasks.extend((0..count).map(Task::Craft));
            self.tasks.extend(std::iter::repeat_n(Task::Store, count));
            remaining = rest;
            existing = 0;
        }
        self.planned = true;
        Ok(())
    }
    fn load(
        &mut self,
        p: &Plan,
        b: &Base,
        io: &mut Input,
        id: usize,
        from: Point,
    ) -> Result<(), String> {
        if self.pending.is_none() {
            let item = read_item(io, b, from, p.click_grid([id], from))?;
            if !p.eligible(b, &item) {
                return Err("База изменилась".into());
            }
            io.quick_transfer()?;
            self.pending = Some(item.identity);
        }
        // A pause can happen after the click. Reconcile before sending another one.
        io.after_click(io.delay)?;
        if io.confirm(from, false)?.is_some() && {
            io.wait(90)?;
            io.confirm(from, false)?.is_some()
        } {
            return Err(format!(
                "База осталась в {from:?}. Проверьте свободное место в инвентаре."
            ));
        }
        self.transferred
            .push(self.pending.take().ok_or("Нет данных переноса")?);
        crate::log::event(format!("TRANSFER sent from {from:?}"));
        Ok(())
    }
    fn locate_batch(
        &mut self,
        mut identify: impl FnMut(Point) -> Result<Option<String>, String>,
    ) -> Result<(), String> {
        // Commit only a complete match. A pause here retries the scan, never the clicks.
        let mut missing = self.transferred.clone();
        let mut found = self.loaded.clone();
        for &pt in &self.inventory {
            if missing.is_empty() {
                break;
            }
            if self.loaded.iter().any(|entry| entry.0 == pt) {
                continue;
            }
            let Some(identity) = identify(pt)? else {
                continue;
            };
            let index = missing
                .iter()
                .position(|name| name == &identity)
                .ok_or_else(|| format!("Неожиданный предмет в инвентаре в {pt:?}"))?;
            missing.swap_remove(index);
            found.push_back((pt, identity));
        }
        if !missing.is_empty() {
            crate::log::event(format!("BATCH matched={found:?} missing={missing:?}"));
            return Err(format!(
                "Подтверждено {} из {} предметов партии. Проверьте фактический перенос, разметку и чтение Ctrl+Alt+C. Подробности в журнале.",
                found.len(),
                self.loaded.len() + self.transferred.len()
            ));
        }
        self.loaded = found;
        self.transferred.clear();
        crate::log::event(format!("TRANSFER batch located {:?}", self.loaded));
        Ok(())
    }
    fn queue_transmutations(&mut self) {
        // LocateBatch is still at the front. Insert before the first Craft.
        for (index, (pt, _)) in self.loaded.iter().enumerate().rev() {
            if self.normal.remove(pt) {
                self.tasks.insert(1, Task::Transmute(index));
            }
        }
    }
    fn next_output(&mut self) -> Result<(), String> {
        self.occupied.clear();
        self.output_index += 1;
        if self.output_index < self.outputs.len() {
            return Ok(());
        }
        self.output_index = 0;
        self.output_full = true;
        Err("Не удалось выгрузить предмет. Проверьте место во вкладках результатов и нажмите «Продолжить».".into())
    }
    fn has_space(&mut self, p: &Plan, io: &mut Input) -> Result<bool, String> {
        let Some(places) = p.output_spaces(self.outputs[self.output_index]) else {
            return Ok(true);
        };
        // Only occupied cells remain occupied after the next transfer.
        let mut empty = std::collections::BTreeSet::new();
        'place: for cells in places {
            if cells.iter().any(|pt| self.occupied.contains(pt)) {
                continue;
            }
            for pt in cells {
                if empty.contains(&pt) {
                    continue;
                }
                if io.read(pt, false)?.is_some() {
                    self.occupied.insert(pt);
                    continue 'place;
                }
                empty.insert(pt);
            }
            return Ok(true);
        }
        Ok(false)
    }
    fn store(&mut self, p: &Plan, b: &Base, io: &mut Input, from: Point) -> Result<bool, String> {
        if self.pending.is_none() {
            if !self.has_space(p, io)? {
                self.next_output()?;
                return Ok(false);
            }
            let item = read_item(io, b, from, p.click_grid(p.ids(6), from))?;
            if item.identity != self.loaded[0].1 || p.decide(b, &item) != Action::Keep {
                return Err(format!("Результат в {from:?} изменился"));
            }
            io.quick_transfer()?;
            self.pending = Some(item.identity);
        }
        io.after_click(io.delay)?;
        let mut remaining = io.confirm(from, true)?;
        if remaining.is_some() {
            io.wait(90)?;
            remaining = io.confirm(from, true)?;
        }
        if let Some(raw) = remaining {
            if b.parse(&raw).map(|item| item.identity) != self.pending {
                return Err(format!("Проверьте предмет в {from:?}"));
            }
            self.pending = None;
            self.next_output()?;
            return Ok(false);
        }
        self.pending = None;
        self.loaded.pop_front();
        self.status.done += 1;
        crate::log::event(format!(
            "TRANSFER stored {from:?} tab={}",
            self.outputs[self.output_index]
        ));
        Ok(true)
    }
    pub fn run(
        &mut self,
        p: &Plan,
        b: &Base,
        io: &mut Input,
        report: impl Fn(&Status),
    ) -> Result<(), String> {
        self.occupied.clear();
        self.output_full = false;

        let mut stock = Stock::default();
        let mut shift_anchor = None;
        loop {
            if self.tasks.is_empty() && !self.planned {
                self.schedule(p)?
            }
            let Some(&task) = self.tasks.front() else {
                return Ok(());
            };
            let (page, pt, label) = match task {
                Task::Currency(i) => (
                    None,
                    p.currency_slots(i).first().ok_or("Нет привязки валюты")?.1,
                    "Проверка валюты",
                ),
                Task::Scan(id, _, x) => (Some(id), x, "Проверка баз"),
                Task::Inventory(x) => (None, x, "Проверка инвентаря"),
                Task::Transmute(i) => (None, self.loaded[i].0, "Трансмутка · Normal → Magic"),
                Task::VerifyMagic(i) => (None, self.loaded[i].0, "Проверка трансмутки"),
                Task::Load(id, x) => (Some(id), x, "В инвентарь"),
                Task::LocateBatch => (None, self.inventory[0], "Проверка партии"),
                Task::Store => (
                    Some(self.outputs[self.output_index]),
                    self.loaded.front().ok_or("Нет предмета для выгрузки")?.0,
                    "В результат",
                ),
                Task::Craft(index) => (
                    None,
                    self.loaded.get(index).ok_or("Предмет партии не найден")?.0,
                    "Крафт",
                ),
            };
            self.status.text = label.into();
            if let Task::Scan(id, index, _) = task
                && p.area(id).enabled
            {
                self.status.text = format!(
                    "{label} · {} / {} · найдено {}",
                    index + 1,
                    p.area(id).columns * p.area(id).rows,
                    self.bases.len()
                );
            }
            self.status.point = (task != Task::LocateBatch).then_some(pt);
            crate::log::event(format!(
                "TASK {task:?} done={} rolls={}",
                self.status.done, self.status.rolls
            ));
            report(&self.status);
            // Inventory stays visible regardless of the active stash tab.
            if let Some(page) = page {
                stock.open(p, io, page)?;
            }
            match task {
                Task::Currency(i) => {
                    stock.find(p, io, i)?;
                }
                Task::Inventory(..) => {
                    if let Some(raw) = io.confirm(pt, true)? {
                        self.inventory_item(pt, b.parse(&raw).filter(|item| p.eligible(b, item)));
                    }
                }
                Task::Scan(id, index, _) => {
                    if let Some(raw) = io.read(pt, true)? {
                        if let Some(item) = b.parse(&raw) {
                            let count = self.bases.len();
                            self.record_item(p, id, index, pt, p.eligible(b, &item));
                            self.needs_transmute |= item.normal && self.bases.len() > count;
                        } else {
                            self.status.skipped += 1
                        }
                    }
                }
                Task::Load(id, from) => self.load(p, b, io, id, from)?,
                Task::LocateBatch => {
                    let mut normal = self.normal.clone();
                    self.locate_batch(|pt| {
                        let Some(raw) = io.read_batch_slot(pt)? else {
                            return Ok(None);
                        };
                        let item = b
                            .parse(&raw)
                            .ok_or_else(|| format!("Не удалось распознать предмет в {pt:?}"))?;
                        crate::log::event(format!("BATCH slot={pt:?} item={}", item.identity));
                        if item.normal {
                            normal.insert(pt);
                        }
                        Ok(Some(item.identity))
                    })?;
                    self.normal = normal;
                    self.queue_transmutations();
                }
                Task::Transmute(index) => {
                    let raw = required_item_text(io, pt)?;
                    let item = b
                        .parse(&raw)
                        .filter(|it| it.identity == self.loaded[index].1 && p.eligible(b, it))
                        .ok_or_else(|| format!("База в {pt:?} изменилась"))?;
                    if item.normal {
                        let target = io.aim(pt, p.click_grid(p.ids(6), pt), false, &raw, true)?;
                        stock.apply(p, io, 8, target, true)?;
                        self.status.rolls += 1;
                        // Persist verification before any interruptible wait.
                        self.tasks[0] = Task::VerifyMagic(index);
                        io.after_click(io.delay)?;
                        continue;
                    }
                    if !matches!(self.tasks.get(1), Some(Task::Transmute(_))) {
                        io.release();
                    }
                }
                Task::VerifyMagic(index) => {
                    let until = std::time::Instant::now() + std::time::Duration::from_millis(200);
                    loop {
                        let raw = required_item_text(io, pt)?;
                        let item = b
                            .parse(&raw)
                            .filter(|it| it.identity == self.loaded[index].1)
                            .ok_or_else(|| format!("Не удалось подтвердить предмет в {pt:?}"))?;
                        if !item.normal {
                            break;
                        }
                        if std::time::Instant::now() >= until {
                            return Err(format!(
                                "Предмет в {pt:?} остался Normal. Проверьте трансмутки."
                            ));
                        }
                        io.wait(10)?;
                    }
                    if !matches!(self.tasks.get(1), Some(Task::Transmute(_))) {
                        io.release();
                    }
                }
                Task::Store => {
                    if !self.store(p, b, io, pt)? {
                        continue;
                    }
                }
                Task::Craft(index) => {
                    let x = if io.shift { io.expected } else { pt };
                    let mut raw = required_item_text(io, x)?;
                    // A local client may still be displaying the previous roll. Poll
                    // for a changed description before spending another orb.
                    if io.turbo && raw == self.previous {
                        let until =
                            std::time::Instant::now() + std::time::Duration::from_millis(180);
                        while raw == self.previous && std::time::Instant::now() < until {
                            io.wait(2)?;
                            raw = required_item_text(io, x)?;
                        }
                    }
                    let item = b.parse(&raw).ok_or("Не удалось прочитать моды")?;
                    if item.identity != self.loaded[index].1 {
                        return Err(format!("Предмет в {x:?} изменился"));
                    }
                    if !p.eligible(b, &item) {
                        return Err("Слишком низкий ilvl".into());
                    }
                    let action = p.next_action(b, &item, self.last_roll.as_ref())?;
                    crate::log::event(format!(
                        "ITEM {} {:?} action={action:?}",
                        item.identity, item.mods
                    ));
                    if action != Action::Keep {
                        if raw == self.previous {
                            self.repeats += 1
                        } else {
                            self.repeats = 0
                        }
                        if self.repeats >= 2 {
                            self.repeats = 0;
                            return Err(
                                "Результат не меняется. Проверьте остаток валюты и режим Shift"
                                    .into(),
                            );
                        }
                        let currency = match action {
                            Action::Annul(_) => 9,
                            Action::Transmute => 8,
                            Action::Augment => 4,
                            Action::Alter => 3,
                            Action::Keep => unreachable!(),
                        };
                        let grid = p.click_grid(p.ids(6), pt);
                        // Keep the entire held-Shift sequence around its first hit.
                        // Manual points have no measured margin, so stay near the verified center.
                        let anchor = if io.shift && grid.is_some() {
                            shift_anchor.unwrap_or(pt)
                        } else {
                            pt
                        };
                        let target = io.aim(
                            anchor,
                            grid,
                            io.shift || (grid.is_none() && currency == 3),
                            &raw,
                            true,
                        )?;
                        if !io.shift {
                            shift_anchor = Some(target);
                        }
                        self.previous = raw;
                        stock.apply(p, io, currency, target, false)?;
                        self.last_roll = Some((action, item));
                        self.status.rolls += 1;
                        io.after_click(io.delay)?;
                        continue;
                    }
                    io.release();
                    shift_anchor = None;
                    self.last_roll = None;
                    self.previous.clear();
                    self.repeats = 0;
                }
            }
            self.tasks.pop_front();
        }
    }
}

use crate::currency::count as stack;
#[derive(Default)]
struct Stock {
    tab: Option<Point>,
    cursor: [usize; 10],
    remaining: [usize; 10],
}
impl Stock {
    fn open(&mut self, p: &Plan, io: &mut Input, page: usize) -> Result<(), String> {
        let button = *p
            .positions(page, true)
            .first()
            .ok_or("Не задана точка вкладки")?;
        if self.tab != Some(button) {
            crate::log::event(format!("TAB {page} {button:?}"));
            io.release();
            io.go(button)?;
            io.click(false)?;
            let delay = io.motion.tab_delay(p.tab.max(io.delay), io.turbo);
            crate::log::event(format!("TAB wait_ms={delay}"));
            io.wait(delay)?;
            self.tab = Some(button);
        }
        Ok(())
    }
    fn find(&mut self, p: &Plan, io: &mut Input, i: usize) -> Result<Point, String> {
        let name = crate::currency::ORBS
            .iter()
            .find(|(kind, _)| *kind == i)
            .ok_or("Неизвестная валюта")?
            .1;
        let slots = p.currency_slots(i);
        let mut reason = String::new();
        for offset in 0..slots.len() {
            let index = (self.cursor[i] + offset) % slots.len();
            let (tab, pt) = slots[index];
            self.open(p, io, tab)?;
            let mut description = io.read(pt, false)?;
            if description.is_none() {
                io.wait(120)?;
                description = io.read(pt, false)?;
            }
            let Some(text) = description else {
                reason = format!("Нет ответа на Ctrl+C в {pt:?}");
                crate::log::event(format!("CURRENCY {name} {reason}"));
                continue;
            };
            let size = text
                .lines()
                .find(|line| line.trim().starts_with("Stack Size:"));
            if let Some(count) = stack(&text, name) {
                crate::log::event(format!("CURRENCY {name} {pt:?} {size:?} count={count}"));
                self.cursor[i] = index;
                self.remaining[i] = count;
                let ids = p.currency_tabs[&tab]
                    .items
                    .iter()
                    .copied()
                    .filter(|&id| p.kind(id) == i);
                return io.aim(pt, p.click_grid(ids, pt), false, &text, false);
            }
            reason = if text.lines().any(|line| line.trim() == name) {
                format!("Не удалось прочитать размер стопки в {pt:?}")
            } else if text.starts_with("Item Class:") {
                format!(
                    "В {pt:?} найдено «{}»",
                    text.lines().nth(2).unwrap_or_default()
                )
            } else {
                format!("В {pt:?} получен неизвестный формат описания")
            };
            crate::log::event(format!("CURRENCY expected={name} {size:?} {reason}"));
        }
        Err(format!("Не удалось выбрать {name}. {reason}."))
    }
    fn apply(
        &mut self,
        p: &Plan,
        io: &mut Input,
        i: usize,
        target: Point,
        batch_transmute: bool,
    ) -> Result<(), String> {
        debug_assert!(!batch_transmute || i == 8);
        // Direct selection respects explicit Aug slots when several stacks are assigned.
        let shortcut = i == 4 && self.remaining[4] > 0 && io.selected && {
            let slots = p.currency_slots(4);
            slots.len() == 1 && p.positions(slots[0].0, true).first().copied() == self.tab
        };
        let repeat = io.selected
            && ((i == 3 && self.remaining[3] > 1) || (batch_transmute && self.remaining[8] > 0));
        let orb = if shortcut || repeat {
            let source = if shortcut { 3 } else { i };
            p.currency_slots(source)[self.cursor[source]].1
        } else {
            io.release();
            self.find(p, io, i)?
        };
        let hold = shortcut || batch_transmute || (i == 3 && self.remaining[3] > 1);
        crate::log::event(format!(
            "ROLL source={orb:?} target={target:?} shift={hold} alt={shortcut}"
        ));
        io.roll(orb, target, shortcut, hold, i)?;
        self.remaining[i] -= 1;
        if self.remaining[i] == 0 {
            if batch_transmute {
                // An exhausted stack clears the game cursor. Only release Shift here.
                io.selected = false;
                io.release();
            }
            self.cursor[i] = (self.cursor[i] + 1) % p.currency_slots(i).len()
        }
        Ok(())
    }
}
#[test]
fn currency_tab_thousands() {
    let text = "Item Class: Stackable Currency\r\nRarity: Currency\r\nOrb of Alteration\r\n--------\r\nStack Size: 4\u{a0}337/20";
    for separator in ["\u{a0}", "\u{202f}", " ", ","] {
        assert_eq!(
            stack(&text.replace('\u{a0}', separator), "Orb of Alteration"),
            Some(4337)
        );
    }
}
#[test]
fn grid_skips_covered_cells_but_keeps_adjacent_flasks() {
    let p = Plan {
        grid: Grid {
            enabled: true,
            bounds: Some([(-100, 10), (0, 210)]),
            columns: 2,
            rows: 4,
        },
        ..Default::default()
    };
    assert!(p.grid.valid());
    assert_eq!(p.grid.center(0), (-75, 35));
    assert_eq!(p.grid.center(7), (-25, 185));
    let mut job = Job::default();
    for i in 0..8 {
        job.tasks.push_back(Task::Scan(5, i, p.grid.center(i)))
    }
    job.record_item(&p, 5, 0, p.grid.center(0), true);
    job.tasks.pop_front();
    job.record_item(&p, 5, 1, p.grid.center(1), true);
    job.tasks.pop_front();
    assert_eq!(job.tasks.front(), Some(&Task::Scan(5, 4, (-75, 135))));
    assert_eq!(job.bases.len(), 2);
    job.record_item(&p, 5, 4, p.grid.center(4), false);
    assert!(!job.tasks.contains(&Task::Scan(5, 6, p.grid.center(6))));
    assert_eq!(job.status.skipped, 1);
    assert!(p.grid.footprint(7, [1, 2]).is_none());
    assert_eq!(p.grid.footprint(0, [2, 4]).unwrap().len(), 8);
}
#[test]
fn old_presets_use_manual_points() {
    let mut p = Plan::default();
    p.points[5].push((42, 55));
    let mut json = serde_json::to_value(p).unwrap();
    json.as_object_mut().unwrap().remove("grid");
    json["points"].as_array_mut().unwrap().pop();
    let restored: Plan = serde_json::from_value(json).unwrap();
    assert!(!restored.grid.enabled);
    assert_eq!(restored.points[5], [(42, 55)]);
}
#[test]
fn normal_flask_requires_transmutation() {
    let db: Catalog = serde_json::from_str(include_str!("catalog.json")).unwrap();
    let b = &db["Utility Flask"];
    let text = "Item Class: Utility Flasks\nRarity: Normal\nSuperior Granite Flask\n--------\nItem Level: 85";
    let item = b.parse(text).unwrap();
    let mut p = Plan::default();
    assert_eq!(p.decide(b, &item), Action::Transmute);
    assert!(b.parse(&text.replace("Normal", "Rare")).is_none());
    assert!(b.parse(&format!("{text}\nCorrupted")).is_none());
    let mut job = Job {
        needs_transmute: true,
        bases: vec![(5, (1, 1))],
        ..Default::default()
    };
    p.points[6].push((2, 2));
    p.points[7].push((3, 3));
    assert!(job.schedule(&p).is_err());
    p.points[8].push((4, 4));
    p.migrate_currency();
    job.schedule(&p).unwrap();
    assert_eq!(job.tasks.front(), Some(&Task::Currency(8)));
}
#[test]
fn selected_slots_respect_size_and_currency_type() {
    let mut p = Plan::default();
    let g = Grid {
        enabled: true,
        columns: 2,
        rows: 2,
        bounds: Some([(0, 0), (100, 100)]),
    };
    for i in [3, 6, 8] {
        p.set_area(i, g);
        p.excluded.entry(i).or_default().insert(0);
    }
    let mut p: Plan = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    p.resolve_slots().unwrap();
    assert_eq!(p.points[6], [(75, 25)]);
    assert_eq!(p.points[8], [(75, 25), (25, 75), (75, 75)]);
    let text = "Orb of Alteration\r\nStack Size: 12/20";
    assert_eq!(stack(text, "Orb of Alteration"), Some(12));
    assert_eq!(stack(text, "Orb of Transmutation"), None);
}
#[test]
fn inventory_only_can_start_with_no_base_tab() {
    let mut p = Plan {
        aug: false,
        ..Default::default()
    };
    for id in [1, 2, 3, 6, 7, 8] {
        p.points[id].push((10, 20));
    }
    p.migrate_currency();
    assert!(p.layout_ready());
    let mut j = Job::new(&p);
    assert!(j.tasks.contains(&Task::Inventory((10, 20))));
    assert!(!j.tasks.iter().any(|t| matches!(t, Task::Scan(..))));
    j.tasks.clear();
    j.inventory_item(
        (10, 20),
        Some(Item {
            normal: true,
            level: 85,
            identity: "A".into(),
            mods: [None, None],
        }),
    );
    j.schedule(&p).unwrap();
    assert_eq!(j.status.total, 1);
    assert_eq!(j.tasks.pop_front(), Some(Task::Currency(8)));
    j.locate_batch(|_| panic!("already in inventory")).unwrap();
    j.queue_transmutations();
    assert_eq!(
        j.tasks,
        VecDeque::from([
            Task::LocateBatch,
            Task::Transmute(0),
            Task::Craft(0),
            Task::Store
        ])
    );
}
#[test]
fn mixed_inventory_fills_only_free_slots_and_transmutes_before_crafting() {
    let mut p = Plan::default();
    p.points[6] = vec![(0, 0), (1, 0), (2, 0), (3, 0)];
    p.points[7].push((9, 0));
    p.points[8].push((10, 0));
    p.migrate_currency();
    let mut j = Job {
        bases: vec![(5, (4, 0)), (5, (5, 0))],
        ..Default::default()
    };
    for (x, normal) in [(0, true), (1, false)] {
        j.inventory_item(
            (x, 0),
            Some(Item {
                normal,
                level: 85,
                identity: "A".into(),
                mods: [None, None],
            }),
        );
    }
    j.inventory_item((2, 0), None);
    j.schedule(&p).unwrap();
    assert_eq!(j.status.skipped, 1);
    assert_eq!(j.tasks.pop_front(), Some(Task::Currency(8)));
    assert_eq!(j.tasks.pop_front(), Some(Task::Load(5, (4, 0))));
    j.transferred.push("A".into());
    j.locate_batch(|pt| {
        assert_eq!(pt, (3, 0));
        Ok(Some("A".into()))
    })
    .unwrap();
    j.normal.insert((3, 0));
    j.queue_transmutations();
    assert_eq!(
        j.tasks,
        VecDeque::from([
            Task::LocateBatch,
            Task::Transmute(0),
            Task::Transmute(2),
            Task::Craft(0),
            Task::Craft(1),
            Task::Craft(2),
            Task::Store,
            Task::Store,
            Task::Store,
            Task::Load(5, (5, 0)),
            Task::LocateBatch,
            Task::Craft(0),
            Task::Store
        ])
    );
    assert!(j.normal.is_empty());
}
#[test]
fn batches_finish_crafting_before_unloading() {
    let mut p = Plan::default();
    p.points[6] = vec![(10, 0), (11, 0)];
    p.points[7] = vec![(20, 0)];
    let mut j = Job {
        bases: vec![(5, (1, 0)), (5, (2, 0)), (5, (3, 0))],
        ..Default::default()
    };
    j.schedule(&p).unwrap();
    assert_eq!(
        j.tasks,
        VecDeque::from([
            Task::Load(5, (1, 0)),
            Task::Load(5, (2, 0)),
            Task::LocateBatch,
            Task::Craft(0),
            Task::Craft(1),
            Task::Store,
            Task::Store,
            Task::Load(5, (3, 0)),
            Task::LocateBatch,
            Task::Craft(0),
            Task::Store
        ])
    );
}
#[test]
fn full_outputs_preserve_current_item_and_retry_from_first_tab() {
    let mut job = Job {
        outputs: vec![7, 9],
        tasks: VecDeque::from([Task::Store]),
        loaded: VecDeque::from([((5, 6), "flask".into())]),
        ..Default::default()
    };
    job.next_output().unwrap();
    assert_eq!(job.output_index, 1);
    assert!(!job.output_full);
    assert!(job.next_output().is_err());
    assert!(job.output_full);
    assert_eq!(job.output_index, 0);
    assert_eq!(job.tasks.front(), Some(&Task::Store));
    assert_eq!(job.loaded.len(), 1);
    assert_eq!(job.status.done, 0);
}
fn required_item_text(io: &mut Input, pt: Point) -> Result<String, String> {
    io.confirm(pt, true)?.ok_or_else(|| {
        format!("Не удалось найти предмет в игре в {pt:?}. Повторная проверка не дала описания")
    })
}

fn read_item(io: &mut Input, b: &Base, pt: Point, grid: Option<Grid>) -> Result<Item, String> {
    let text = required_item_text(io, pt)?;
    let item = b
        .parse(&text)
        .ok_or_else(|| format!("Не удалось распознать предмет в {pt:?}"))?;
    let target = io.aim(pt, grid, false, &text, true)?;
    if target != io.expected {
        io.go(target)?
    }
    Ok(item)
}
#[test]
fn locate_batch_handles_duplicates_and_interrupted_scan() {
    let mut job = Job {
        inventory: vec![(1, 0), (2, 0), (3, 0), (4, 0), (5, 0)],
        transferred: vec!["A".into(), "B".into(), "A".into()],
        ..Default::default()
    };
    assert!(
        job.locate_batch(|pt| if pt.0 == 1 {
            Ok(Some("A".into()))
        } else {
            Err("pause".into())
        })
        .is_err()
    );
    assert!(job.loaded.is_empty());
    assert_eq!(job.transferred.len(), 3);
    assert!(job.locate_batch(|_| Ok(Some("B".into()))).is_err());
    assert!(job.locate_batch(|_| Ok(None)).is_err());
    job.locate_batch(|pt| {
        Ok(match pt.0 {
            1 => Some("B".into()),
            2 => None,
            3 | 4 => Some("A".into()),
            _ => panic!("scanned past complete batch"),
        })
    })
    .unwrap();
    assert!(job.transferred.is_empty());
    assert_eq!(
        job.loaded.iter().map(|x| x.0).collect::<Vec<_>>(),
        [(1, 0), (3, 0), (4, 0)]
    );
}
#[test]
fn separate_tabs_keep_identical_coordinates_and_shared_inventory() {
    let mut p = Plan {
        grid: Grid {
            enabled: true,
            columns: 1,
            rows: 2,
            bounds: Some([(0, 0), (50, 100)]),
        },
        ..Default::default()
    };
    p.points[0] = vec![(20, 10)];
    p.points[2] = vec![(40, 10)];
    p.points[6] = vec![(500, 500)];
    p.points[7] = vec![(25, 25)];
    let src = p.add_area(5);
    p.set_area(src, p.grid);
    p.positions_mut(src, true).push((30, 10));
    let out = p.add_area(7);
    p.positions_mut(out, true).push((50, 10));
    p.positions_mut(out, false).push((25, 25));
    let inv = p.add_area(6);
    p.positions_mut(inv, false).push((500, 500));
    assert!(p.overlapping_cards());
    p.positions_mut(inv, false)[0] = (550, 500);
    let mut p: Plan = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert!(!p.overlapping_cards());
    let mut j = Job::new(&p);
    j.record_item(&p, 5, 0, (25, 25), true);
    assert!(j.tasks.contains(&Task::Scan(src, 1, (25, 75))));
    j.record_item(&p, src, 0, (25, 25), true);
    j.tasks.clear();
    j.schedule(&p).unwrap();
    assert_eq!(j.tasks[1], Task::Load(src, (25, 25)));
    assert_eq!(j.inventory, [(500, 500), (550, 500)]);
    assert_eq!(j.outputs, [7, out]);
    p.excluded.entry(src).or_default().insert(1);
    p.remove_area(5);
    assert_eq!(p.positions(5, true), [(30, 10)]);
    assert!(!p.selected(5, 1));
    assert_eq!(p.ids(5), [5]);
}
