use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
fn read_points<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[Vec<Point>; 9], D::Error> {
    let mut points = Vec::<Vec<Point>>::deserialize(d)?;
    if points.len() == 8 {
        points.push(Vec::new())
    }
    points
        .try_into()
        .map_err(|_| serde::de::Error::custom("Invalid position list"))
}
pub type Point = (i32, i32);
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Grid {
    pub enabled: bool,
    pub bounds: Option<[Point; 2]>,
    pub columns: usize,
    pub rows: usize,
}
impl Default for Grid {
    fn default() -> Self {
        Self {
            enabled: false,
            bounds: None,
            columns: 12,
            rows: 12,
        }
    }
}
impl Grid {
    pub fn valid(&self) -> bool {
        let Some([(x, y), (right, bottom)]) = self.bounds else {
            return false;
        };
        (1..=24).contains(&self.columns)
            && (1..=24).contains(&self.rows)
            && right - x >= self.columns as i32
            && bottom - y >= self.rows as i32
    }
    pub fn center(&self, index: usize) -> Point {
        let [(x, y), (right, bottom)] = self.bounds.expect("validated grid");
        let axis =
            |a: i32, b: i32, i: usize, n: usize| a + (b - a) * (2 * i + 1) as i32 / (2 * n) as i32;
        (
            axis(x, right, index % self.columns, self.columns),
            axis(y, bottom, index / self.columns, self.rows),
        )
    }
    pub fn footprint(&self, index: usize, [w, h]: [u8; 2]) -> Option<Vec<usize>> {
        let (w, h) = (w as usize, h as usize);
        if w == 0
            || h == 0
            || index % self.columns + w > self.columns
            || index / self.columns + h > self.rows
        {
            return None;
        }
        Some(
            (0..h)
                .flat_map(|row| (0..w).map(move |col| index + row * self.columns + col))
                .collect(),
        )
    }
}
pub type Catalog = BTreeMap<String, Base>;
#[derive(Deserialize)]
pub struct Base {
    #[serde(default)]
    pub foreign_names: Vec<String>,
    #[serde(default)]
    pub map_group: String,
    pub category: String,
    pub names: Vec<String>,
    pub mods: BTreeMap<String, Affix>,
}
#[derive(Deserialize)]
pub struct Affix {
    pub weights: Vec<u64>,
    pub excluded: Vec<String>,
    pub name: String,
    pub side: usize,
    pub tiers: Vec<(u32, String)>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct CurrencyTab {
    pub layout: crate::currency::Layout,
    pub items: Vec<usize>,
    pub detected: Vec<crate::currency::Stack>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Plan {
    #[serde(default)]
    pub unchecked_outputs: BTreeSet<usize>,
    #[serde(default)]
    pub exact: Option<String>,
    #[serde(default)]
    pub currency_tabs: BTreeMap<usize, CurrencyTab>,
    #[serde(default)]
    pub extra: BTreeMap<usize, ExtraArea>,
    #[serde(default)]
    pub labels: BTreeMap<usize, String>,
    #[serde(default)]
    pub detected: Vec<crate::currency::Stack>,
    pub name: String,
    pub base: String,
    pub size: [u8; 2],
    pub aug: bool,
    #[serde(default)]
    pub annul: bool,
    pub any: [bool; 2],
    pub filters: BTreeMap<String, usize>,
    // Per side, inclusive minimum and maximum free explicit affixes.
    #[serde(default)]
    pub open_slots: [[Option<u8>; 2]; 2],
    #[serde(deserialize_with = "read_points")]
    pub points: [Vec<Point>; 9],
    #[serde(default)]
    pub areas: BTreeMap<usize, Grid>,
    #[serde(default)]
    pub excluded: BTreeMap<usize, BTreeSet<usize>>,
    #[serde(default)]
    pub grid: Grid,
    pub click: u64,
    pub tab: u64,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct ExtraArea {
    pub kind: usize,
    pub tab: Vec<Point>,
    pub points: Vec<Point>,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            unchecked_outputs: Default::default(),
            exact: None,
            currency_tabs: Default::default(),
            extra: Default::default(),
            labels: Default::default(),
            name: "Utility".into(),
            detected: Vec::new(),
            base: "Utility Flask".into(),
            size: [1, 2],
            aug: true,
            annul: false,
            any: [true, true],
            filters: Default::default(),
            open_slots: Default::default(),
            points: Default::default(),
            areas: Default::default(),
            excluded: Default::default(),
            grid: Grid {
                enabled: true,
                ..Default::default()
            },
            click: 150,
            tab: 500,
        }
    }
}
#[derive(Clone)]
pub struct Item {
    pub normal: bool,
    pub level: u32,
    pub identity: String,
    pub mods: [Option<(usize, String)>; 2],
}
fn words(s: &str) -> String {
    s.split(|c: char| !c.is_ascii_alphabetic())
        .filter(|w| !w.is_empty())
        .map(|w| match w.to_ascii_lowercase().as_str() {
            "charges" => "charge".into(),
            x => x.to_owned(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}
impl Base {
    pub fn parse(&self, s: &str) -> Option<Item> {
        let lines: Vec<_> = s.lines().map(str::trim).collect();
        let normal = lines.contains(&"Rarity: Normal");
        if !(normal || lines.contains(&"Rarity: Magic"))
            || lines.iter().any(|x| {
                matches!(
                    *x,
                    "Corrupted" | "Mirrored" | "Unidentified" | "Split (Unmodifiable)"
                )
            })
        {
            return None;
        }
        let name = *lines.get(lines.iter().position(|x| x.starts_with("Rarity: "))? + 1)?;
        let base = self
            .names
            .iter()
            .filter(|b| format!(" {name} ").contains(&format!(" {b} ")))
            .max_by_key(|b| b.len())?;
        if self.foreign_names.iter().any(|other| {
            other.len() > base.len() && format!(" {name} ").contains(&format!(" {other} "))
        }) {
            return None;
        }
        let level = lines
            .iter()
            .find_map(|x| x.strip_prefix("Item Level: "))?
            .parse()
            .ok()?;
        if self.category == "Map" {
            if !lines.contains(&"Item Class: Maps") {
                return None;
            }
            let tier: u32 = lines
                .iter()
                .find_map(|x| x.strip_prefix("Map Tier: "))?
                .parse()
                .ok()?;
            let expected = match tier {
                1..=5 => "Low Tier (1-5)",
                6..=10 => "Mid Tier (6-10)",
                11..=16 => "Top Tier (11-16)",
                17 => "Uber Tier",
                _ => return None,
            };
            if self.map_group != expected {
                return None;
            }
        }
        let mut mods = Default::default();
        let slots: &mut [Option<(usize, String)>; 2] = &mut mods;
        for (i, line) in lines.iter().enumerate() {
            let side = if line.contains("Prefix Modifier") {
                0
            } else if line.contains("Suffix Modifier") {
                1
            } else {
                continue;
            };
            let tier = line
                .split("Tier: ")
                .nth(1)
                .or_else(|| {
                    if self.category == "Jewel" || self.category == "Map" {
                        Some("1)")
                    } else {
                        None
                    }
                })?
                .split(')')
                .next()?
                .parse()
                .ok()?;
            let body = lines[i + 1..]
                .iter()
                .take_while(|x| !x.starts_with('{') && !x.starts_with("---"))
                .filter(|x| !x.starts_with('('))
                .copied()
                .collect::<Vec<_>>()
                .join(" ");
            if slots[side].is_some() || body.is_empty() {
                return None;
            }
            slots[side] = Some((tier, words(&body)));
        }
        if normal != slots.iter().all(Option::is_none) {
            return None;
        }
        Some(Item {
            normal,
            level,
            identity: format!("{base}/{level}"),
            mods,
        })
    }
}
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Action {
    Annul(usize),
    Transmute,
    Keep,
    Alter,
    Augment,
}
impl Plan {
    // IDs 0..8 retain the original preset format. Additional cards use stable IDs.
    pub fn migrate_currency(&mut self) {
        if !self.currency_tabs.is_empty()
            || (self.points[1].is_empty()
                && self.detected.is_empty()
                && [3, 4, 8]
                    .iter()
                    .all(|&k| self.points[k].is_empty() && !self.areas.contains_key(&k)))
        {
            return;
        }
        let tab = self.add_currency_tab();
        if let Some(label) = self.labels.remove(&1) {
            self.labels.insert(tab, label);
        }
        let button = std::mem::take(&mut self.points[1]);
        *self.positions_mut(tab, true) = button;
        self.currency_tabs.get_mut(&tab).unwrap().detected = std::mem::take(&mut self.detected);
        for k in [3, 4, 8] {
            if self.points[k].is_empty() && !self.areas.contains_key(&k) {
                continue;
            }
            let id = self.add_currency(tab, k);
            if let Some(label) = self.labels.remove(&k) {
                self.labels.insert(id, label);
            }
            let pts = std::mem::take(&mut self.points[k]);
            *self.positions_mut(id, false) = pts;
            if let Some(g) = self.areas.remove(&k) {
                self.set_area(id, g)
            }
            if let Some(e) = self.excluded.remove(&k) {
                self.excluded.insert(id, e);
            }
        }
    }
    pub fn add_currency_tab(&mut self) -> usize {
        let id = self.add_area(1);
        self.currency_tabs.insert(
            id,
            CurrencyTab {
                layout: Default::default(),
                items: vec![],
                detected: vec![],
            },
        );
        id
    }
    pub fn add_currency(&mut self, tab: usize, kind: usize) -> usize {
        let id = self.add_area(kind);
        self.currency_tabs.get_mut(&tab).unwrap().items.push(id);
        id
    }
    pub fn set_currency_kind(&mut self, id: usize, kind: usize) {
        self.extra.get_mut(&id).unwrap().kind = kind;
    }
    pub fn remove_currency(&mut self, id: usize) {
        for tab in self.currency_tabs.values_mut() {
            tab.items.retain(|&x| x != id)
        }
        self.remove_area(id)
    }
    pub fn remove_currency_tab(&mut self, id: usize) {
        if let Some(tab) = self.currency_tabs.remove(&id) {
            for item in tab.items {
                self.remove_area(item)
            }
            self.remove_area(id)
        }
    }
    pub fn currency_slots(&self, kind: usize) -> Vec<(usize, Point)> {
        let mut slots = vec![];
        for (&tab, card) in &self.currency_tabs {
            for &id in &card.items {
                if self.kind(id) == kind {
                    slots.extend(self.positions(id, false).iter().map(|&pt| (tab, pt)));
                }
            }
        }
        slots
    }
    pub fn ids(&self, kind: usize) -> Vec<usize> {
        std::iter::once(kind)
            .chain(
                self.extra
                    .iter()
                    .filter_map(|(&id, a)| (a.kind == kind).then_some(id)),
            )
            .collect()
    }
    pub fn add_area(&mut self, kind: usize) -> usize {
        let id = self.extra.keys().next_back().copied().unwrap_or(8) + 1;
        self.extra.insert(
            id,
            ExtraArea {
                kind,
                tab: vec![],
                points: vec![],
            },
        );
        id
    }
    pub fn remove_area(&mut self, id: usize) {
        if id < 9 {
            let Some(next) = self.ids(id).get(1).copied() else {
                return;
            };
            self.unchecked_outputs.remove(&id);
            if self.unchecked_outputs.remove(&next) {
                self.unchecked_outputs.insert(id);
            }
            let g = self.area(next);
            let a = self.extra.remove(&next).unwrap();
            self.labels.remove(&id);
            if let Some(label) = self.labels.remove(&next) {
                self.labels.insert(id, label);
            }
            self.points[id] = a.points;
            if id != 6 {
                *self.positions_mut(id, true) = a.tab;
            }
            self.set_area(id, g);
            self.excluded.remove(&id);
            if let Some(set) = self.excluded.remove(&next) {
                self.excluded.insert(id, set);
            }
            self.areas.remove(&next);
        } else {
            self.unchecked_outputs.remove(&id);
            self.extra.remove(&id);
            self.labels.remove(&id);
            self.areas.remove(&id);
            self.excluded.remove(&id);
        }
    }
    pub fn kind(&self, id: usize) -> usize {
        self.extra.get(&id).map_or(id, |a| a.kind)
    }
    fn legacy_index(id: usize, tab: bool) -> usize {
        if tab {
            match id {
                5 => 0,
                7 => 2,
                _ => 1,
            }
        } else {
            id
        }
    }
    pub fn positions(&self, id: usize, tab: bool) -> &[Point] {
        match self.extra.get(&id) {
            Some(a) => {
                if tab {
                    &a.tab
                } else {
                    &a.points
                }
            }
            None => &self.points[Self::legacy_index(id, tab)],
        }
    }
    pub fn positions_mut(&mut self, id: usize, tab: bool) -> &mut Vec<Point> {
        match self.extra.get_mut(&id) {
            Some(a) => {
                if tab {
                    &mut a.tab
                } else {
                    &mut a.points
                }
            }
            None => &mut self.points[Self::legacy_index(id, tab)],
        }
    }
    pub fn click_grid(&self, ids: impl IntoIterator<Item = usize>, pt: Point) -> Option<Grid> {
        ids.into_iter().find_map(|id| {
            let g = self.area(id);
            (g.enabled
                && g.valid()
                && (0..g.columns * g.rows).any(|i| self.selected(id, i) && g.center(i) == pt))
            .then_some(g)
        })
    }
    pub fn area(&self, i: usize) -> Grid {
        if i == 5 {
            return self.grid;
        }
        self.areas.get(&i).copied().unwrap_or_else(|| Grid {
            rows: if self.kind(i) == 6 { 5 } else { 12 },
            ..Default::default()
        })
    }
    pub fn set_area(&mut self, i: usize, g: Grid) {
        if i == 5 {
            self.grid = g
        } else {
            self.areas.insert(i, g);
        }
    }
    pub fn selected(&self, i: usize, cell: usize) -> bool {
        !self.excluded.get(&i).is_some_and(|set| set.contains(&cell))
    }
    pub fn resolve_slots(&mut self) -> Result<(), String> {
        for i in (3..=8)
            .chain(self.extra.keys().copied())
            .collect::<Vec<_>>()
        {
            let g = self.area(i);
            if (self.kind(i) == 7 && self.unchecked_outputs.contains(&i))
                || !g.enabled
                || self.kind(i) == 5
                || !self.uses_currency(self.kind(i))
            {
                continue;
            }
            if !g.valid() {
                return Err("Задайте границы всех включённых сеток".into());
            }
            let size = if matches!(self.kind(i), 6 | 7) {
                self.size
            } else {
                [1, 1]
            };
            let mut used = BTreeSet::new();
            let mut points = Vec::new();
            for index in 0..g.columns * g.rows {
                if let Some(cells) = g.footprint(index, size)
                    && cells
                        .iter()
                        .all(|c| self.selected(i, *c) && !used.contains(c))
                {
                    used.extend(cells);
                    points.push(g.center(index));
                }
            }
            *self.positions_mut(i, false) = points;
        }
        Ok(())
    }
    pub fn allows_mod(&self, m: &Affix) -> bool {
        self.exact
            .as_ref()
            .is_none_or(|name| !m.excluded.contains(name))
    }
    pub fn side_weight(&self, b: &Base, side: usize) -> u64 {
        b.mods
            .values()
            .filter(|m| m.side == side && self.allows_mod(m))
            .flat_map(|m| &m.weights)
            .sum()
    }
    pub fn mod_weight(&self, m: &Affix, tier: usize) -> u64 {
        if !self.allows_mod(m) {
            return 0;
        }
        m.weights.iter().take(tier).sum()
    }
    pub fn average_clicks(&self, b: &Base, m: &Affix, tier: usize) -> Option<f64> {
        self.clicks_for_weight(b, m.side, self.mod_weight(m, tier))
    }
    pub fn selected_odds(&self, b: &Base, side: usize) -> (u64, Option<f64>) {
        let weight = self
            .filters
            .iter()
            .filter_map(|(key, &tier)| {
                let m = b.mods.get(key)?;
                (m.side == side).then(|| self.mod_weight(m, tier))
            })
            .sum();
        (weight, self.clicks_for_weight(b, side, weight))
    }
    fn clicks_for_weight(&self, b: &Base, index: usize, weight: u64) -> Option<f64> {
        let hit = weight as f64;
        let side = self.side_weight(b, index) as f64;
        let other = self.side_weight(b, 1 - index) as f64;
        if hit == 0. || side == 0. {
            return None;
        }
        // Estimate equal chances of one weighted affix or both sides.
        Some(1.0 / (0.5 * hit / side + 0.5 * hit / (side + other)))
    }
    pub fn eligible(&self, b: &Base, item: &Item) -> bool {
        let name = item.identity.rsplit_once('/').map_or("", |x| x.0);
        if self.exact.as_deref().is_some_and(|wanted| wanted != name) {
            return false;
        }
        (0..2).all(|side| {
            let mut levels = self
                .filters
                .iter()
                .filter(|(k, _)| b.mods[*k].side == side)
                .map(|(k, t)| (&b.mods[k], b.mods[k].tiers[t - 1].0))
                .peekable();
            levels.peek().is_none()
                || levels.any(|(m, l)| l <= item.level && !m.excluded.iter().any(|n| n == name))
        })
    }
    pub fn uses_currency(&self, kind: usize) -> bool {
        match kind {
            4 => self.can_augment(),
            9 => self.annul,
            _ => true,
        }
    }
    pub fn can_augment(&self) -> bool {
        self.aug && (0..2).all(|s| self.accepts_free(s, 0))
    }
    fn accepts_free(&self, side: usize, free: u8) -> bool {
        let [min, max] = self.open_slots[side];
        (min.unwrap_or(0)..=max.unwrap_or(1)).contains(&free)
    }
    fn targets_side(&self, b: &Base, side: usize) -> bool {
        self.filters
            .keys()
            .any(|k| b.mods.get(k).is_some_and(|m| m.side == side))
    }
    pub fn slot_error(&self, b: &Base, en: bool) -> Option<&'static str> {
        let t = |ru, us| if en { us } else { ru };
        for side in 0..2 {
            let [min, max] = self.open_slots[side];
            if min.unwrap_or(0) > 1 || max.unwrap_or(1) > 1 || min.unwrap_or(0) > max.unwrap_or(1) {
                return Some(t(
                    "Для Magic допустимы 0 и 1. Минимум не может превышать максимум.",
                    "Magic allows 0 or 1. Minimum cannot exceed maximum.",
                ));
            }
            if self.targets_side(b, side) && !self.accepts_free(side, 0) {
                return Some(if side == 0 {
                    t(
                        "Нельзя одновременно требовать префикс и свободный префикс.",
                        "A required prefix conflicts with a free prefix.",
                    )
                } else {
                    t(
                        "Нельзя одновременно требовать суффикс и свободный суффикс.",
                        "A required suffix conflicts with a free suffix.",
                    )
                });
            }
        }
        if !(0..2).any(|s| self.accepts_free(s, 0)) {
            return Some(t(
                "У Magic должно быть хотя бы одно свойство. Обе стороны не могут быть свободны.",
                "Magic needs at least one modifier. Both sides cannot be free.",
            ));
        }
        None
    }
    pub fn decide(&self, b: &Base, item: &Item) -> Action {
        if item.normal {
            return Action::Transmute;
        }
        let mut good = [false; 2];
        for side in 0..2 {
            let mut choices = self
                .filters
                .iter()
                .filter(|(k, _)| b.mods[*k].side == side)
                .peekable();
            good[side] = choices.peek().is_none()
                || choices.any(|(k, t)| {
                    item.mods[side]
                        .as_ref()
                        .is_some_and(|(tier, body)| *tier <= *t && words(&b.mods[k].name) == *body)
                });
        }
        let slots_match = (0..2).all(|s| self.accepts_free(s, u8::from(item.mods[s].is_none())));
        if slots_match && good == [true, true] {
            Action::Keep
        } else if self.can_augment()
            && (0..2).any(|i| {
                good[i]
                    && item.mods[i].is_some()
                    && item.mods[1 - i].is_none()
                    && (self.targets_side(b, i)
                        || self.open_slots.iter().any(|bounds| bounds[1] == Some(0)))
            })
        {
            Action::Augment
        } else {
            Action::Alter
        }
    }
    // Only the result of an Alteration can trigger one Annulment attempt.
    pub fn next_action(
        &self,
        b: &Base,
        item: &Item,
        last: Option<&(Action, Item)>,
    ) -> Result<Action, String> {
        let ordinary = self.decide(b, item);
        let Some((action, before)) = last else {
            return Ok(ordinary);
        };
        match *action {
            Action::Transmute if item.normal => {
                return Err("Предмет остался Normal. Проверьте Orb of Transmutation.".into());
            }
            Action::Augment => {
                if item.mods.iter().any(Option::is_none)
                    || (0..2).any(|s| before.mods[s].is_some() && item.mods[s] != before.mods[s])
                {
                    return Err("После Aug не подтверждено добавление свойства. Проверьте предмет и валюту.".into());
                }
            }
            Action::Annul(wanted) => {
                let mut remaining = (0..2).filter(|&s| item.mods[s].is_some());
                let Some(side) = remaining.next() else {
                    return Err("После ануля не найден оставшийся мод".into());
                };
                if remaining.next().is_some() || item.mods[side] != before.mods[side] {
                    return Err(
                        "Не удалось подтвердить результат Orb of Annulment. Проверьте предмет."
                            .into(),
                    );
                }
                if side != wanted {
                    return Ok(Action::Alter);
                }
            }
            Action::Alter
                if self.annul
                    && ordinary == Action::Alter
                    && item.mods.iter().all(Option::is_some) =>
            {
                for side in 0..2 {
                    let Some((tier, body)) = &item.mods[side] else {
                        continue;
                    };
                    if !self.filters.iter().any(|(key, max)| {
                        let m = &b.mods[key];
                        m.side == side && tier <= max && words(&m.name) == *body
                    }) {
                        continue;
                    }
                    let mut survivor = item.clone();
                    survivor.mods[1 - side] = None;
                    if matches!(self.decide(b, &survivor), Action::Keep | Action::Augment) {
                        return Ok(Action::Annul(side));
                    }
                }
            }
            _ => {}
        }
        Ok(ordinary)
    }
    pub(crate) fn contains_slot(&self, id: usize, pt: Point) -> bool {
        let g = self.area(id);
        if !g.enabled {
            return self.positions(id, false).contains(&pt);
        }
        if !g.valid() {
            return false;
        }
        let [(x, y), (r, b)] = g.bounds.unwrap();
        if !(x..r).contains(&pt.0) || !(y..b).contains(&pt.1) {
            return false;
        }
        let col = (pt.0 - x) as usize * g.columns / (r - x) as usize;
        let row = (pt.1 - y) as usize * g.rows / (b - y) as usize;
        self.selected(id, row * g.columns + col)
    }
    pub fn overlapping_cards(&self) -> bool {
        for kind in [5, 6, 7] {
            let ids = self.ids(kind);
            for (n, &a) in ids.iter().enumerate() {
                for &b in &ids[..n] {
                    if kind != 6
                        && self.positions(a, true).first() != self.positions(b, true).first()
                    {
                        continue;
                    }
                    if kind == 7
                        && (self.unchecked_outputs.contains(&a)
                            || self.unchecked_outputs.contains(&b))
                    {
                        continue;
                    }
                    for (src, dst) in [(a, b), (b, a)] {
                        let g = self.area(src);
                        if g.enabled && g.valid() {
                            if (0..g.columns * g.rows).any(|i| {
                                self.selected(src, i) && self.contains_slot(dst, g.center(i))
                            }) {
                                return true;
                            }
                        } else if self
                            .positions(src, false)
                            .iter()
                            .any(|&pt| self.contains_slot(dst, pt))
                        {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
    fn has_currency(&self, id: usize) -> bool {
        let g = self.area(id);
        if g.enabled {
            g.valid() && (0..g.columns * g.rows).any(|i| self.selected(id, i))
        } else {
            !self.positions(id, false).is_empty()
        }
    }
    pub fn unused_base_area(&self, id: usize) -> bool {
        let grid = self.area(id);
        self.kind(id) == 5
            && if grid.enabled {
                grid.bounds.is_none()
            } else {
                self.positions(id, false).is_empty()
            }
    }
    pub fn layout_ready(&self) -> bool {
        !self.overlapping_cards()
            && [3, 4, 9].into_iter().all(|k| {
                !self.uses_currency(k)
                    || self.currency_tabs.values().any(|tab| {
                        tab.items
                            .iter()
                            .any(|&id| self.kind(id) == k && self.has_currency(id))
                    })
            })
            && self.currency_tabs.iter().all(|(&tab, c)| {
                c.items.iter().all(|&id| {
                    !self.uses_currency(self.kind(id))
                        || (!self.area(id).enabled && self.positions(id, false).is_empty())
                        || (!self.positions(tab, true).is_empty() && self.has_currency(id))
                })
            })
            && (5..=7).flat_map(|k| self.ids(k)).all(|id| {
                let kind = self.kind(id);
                // An unused base card allows crafting directly from inventory.
                if self.unused_base_area(id) {
                    return true;
                }
                if matches!(kind, 5 | 7) && self.positions(id, true).is_empty() {
                    return false;
                }
                if kind == 7 && self.unchecked_outputs.contains(&id) {
                    return true;
                }
                let g = self.area(id);
                if !g.enabled {
                    return !self.positions(id, false).is_empty();
                }
                g.valid()
                    && (0..g.columns * g.rows).any(|i| {
                        g.footprint(i, self.size)
                            .is_some_and(|cells| cells.iter().all(|&c| self.selected(id, c)))
                    })
            })
    }
    // Multiple cards can describe different regions of the same physical tab.
    pub fn output_spaces(&self, tab: usize) -> Option<Vec<Vec<Point>>> {
        let mut places = Vec::new();
        for id in self.ids(7) {
            if self.positions(id, true).first() != self.positions(tab, true).first() {
                continue;
            }
            if self.unchecked_outputs.contains(&id) {
                return None;
            }
            let g = self.area(id);
            if g.enabled {
                for i in 0..g.columns * g.rows {
                    if let Some(cells) = g.footprint(i, self.size)
                        && cells.iter().all(|&c| self.selected(id, c))
                    {
                        places.push(cells.into_iter().map(|c| g.center(c)).collect());
                    }
                }
            } else {
                places.extend(self.positions(id, false).iter().map(|&pt| vec![pt]));
            }
        }
        Some(places)
    }
    pub fn validate(&self, b: &Base) -> Result<(), String> {
        if !self.layout_ready() {
            return Err("Проверьте разметку и свободные клетки под размер предмета".into());
        }
        if self
            .exact
            .as_ref()
            .is_some_and(|name| !b.names.contains(name))
            || self
                .filters
                .keys()
                .any(|k| b.mods.get(k).is_some_and(|m| !self.allows_mod(m)))
        {
            return Err("Выбранная база не поддерживает эти свойства".into());
        }
        if let Some(reason) = self.slot_error(b, false) {
            return Err(reason.into());
        }
        if (self.filters.is_empty() && self.open_slots.iter().flatten().all(Option::is_none))
            || self
                .filters
                .iter()
                .any(|(k, t)| !b.mods.get(k).is_some_and(|m| *t > 0 && *t <= m.tiers.len()))
        {
            return Err("Проверьте фильтры".into());
        }
        for i in 0..2 {
            if !self.any[i] && self.filters.keys().filter(|k| b.mods[*k].side == i).count() > 1 {
                return Err("У magic только один мод каждой стороны. Выберите «Любой».".into());
            }
        }
        Ok(())
    }
}
#[test]
fn selected_odds_combine_only_accepted_tiers_on_one_side() {
    let db: Catalog = serde_json::from_str(include_str!("catalog.json")).unwrap();
    let b = &db["Utility Flask"];
    let mut p = Plan::default();
    assert_eq!(p.selected_odds(b, 0), (0, None));
    let mut choices = b
        .mods
        .iter()
        .filter(|(_, m)| m.side == 0 && m.weights.len() > 1);
    let (a, first) = choices.next().unwrap();
    let (c, second) = choices.next().unwrap();
    p.filters.insert(a.clone(), 1);
    assert_eq!(p.selected_odds(b, 0).1, p.average_clicks(b, first, 1));
    p.filters.insert(c.clone(), 2);
    p.filters.insert(
        b.mods.iter().find(|(_, m)| m.side == 1).unwrap().0.clone(),
        1,
    );
    p.open_slots[1][1] = Some(0);
    let (weight, clicks) = p.selected_odds(b, 0);
    assert_eq!(
        weight,
        first.weights[0] + second.weights[0] + second.weights[1]
    );
    let probability =
        1. / p.average_clicks(b, first, 1).unwrap() + 1. / p.average_clicks(b, second, 2).unwrap();
    assert!((clicks.unwrap() - 1. / probability).abs() < 1e-8);
}
#[test]
fn readiness_requires_usable_slots_and_respects_optional_currency() {
    let mut plan = Plan::default();
    assert!(!plan.layout_ready());
    for id in [0, 1, 2, 3, 6, 7] {
        plan.points[id].push((10, 20));
    }
    plan.migrate_currency();
    plan.grid = Grid {
        enabled: true,
        bounds: Some([(0, 0), (40, 40)]),
        columns: 2,
        rows: 2,
    };
    assert!(!plan.layout_ready());
    plan.aug = false;
    assert!(plan.layout_ready());
    plan.excluded.insert(5, [0, 1].into_iter().collect());
    assert!(!plan.layout_ready());
    plan.size = [1, 1];
    assert!(plan.layout_ready());
    plan.set_area(6, plan.grid);
    plan.excluded.insert(6, (0..4).collect());
    assert!(!plan.layout_ready());
}

#[test]
fn flask_cycle() {
    let db: Catalog = serde_json::from_str(include_str!("catalog.json")).unwrap();
    let b = &db["Utility Flask"];
    let mut p = Plan::default();
    for (k, m) in &b.mods {
        if matches!(
            m.name.as_str(),
            "Gain # Charges when you are Hit by an Enemy"
                | "#% increased Armour during Effect"
                | "#% increased Movement Speed during Effect"
        ) {
            p.filters.insert(k.clone(), 2);
        }
    }
    assert_eq!(p.filters.len(), 3);
    let s = "Item Class: Utility Flasks\r\nRarity: Magic\r\nFlagellant's Granite Flask\r\n--------\r\nItem Level: 85\r\n--------\r\n{ Prefix Modifier (Tier: 1) }\r\nGain 3 Charges when you are Hit by an Enemy";
    let item = b.parse(s).unwrap();
    assert!(p.eligible(b, &item));
    assert_eq!(p.decide(b, &item), Action::Augment);
    p.aug = false;
    assert_eq!(p.decide(b, &item), Action::Alter);
    p.aug = true;
    let both =
        format!("{s}\n{{ Suffix Modifier (Tier: 2) }}\n50(46-50)% increased Armour during Effect");
    assert_eq!(p.decide(b, &b.parse(&both).unwrap()), Action::Keep);
    assert_eq!(
        p.decide(b, &b.parse(&both.replace("Tier: 2", "Tier: 3")).unwrap()),
        Action::Alter
    );
    assert!(!p.eligible(b, &b.parse(&s.replace("85", "1")).unwrap()));
    assert!(b.parse(&s.replace("Granite Flask", "Short Bow")).is_none());
}
#[test]
fn flask_tab_needs_only_a_button_and_preserves_hidden_grid() {
    let mut p = Plan {
        aug: false,
        ..Default::default()
    };
    for id in [0, 1, 2, 3, 6] {
        p.points[id].push((10, 20))
    }
    p.grid = Grid {
        enabled: true,
        columns: 1,
        rows: 2,
        bounds: Some([(0, 0), (20, 40)]),
    };
    p.migrate_currency();
    p.set_area(
        7,
        Grid {
            enabled: true,
            ..Default::default()
        },
    );
    assert!(!p.layout_ready());
    p.unchecked_outputs.insert(7);
    assert!(p.layout_ready());
    p.resolve_slots().unwrap();
    assert_eq!(p.output_spaces(7), None);
    p.points[2].clear();
    assert!(!p.layout_ready());
    let other = p.add_area(7);
    p.positions_mut(other, true).push((5, 5));
    p.set_area(other, p.grid);
    p.remove_area(7);
    assert!(!p.unchecked_outputs.contains(&7));
    assert_eq!(p.output_spaces(7), Some(vec![vec![(10, 10), (10, 30)]]));
}
#[test]
fn legacy_currency_and_multiple_tabs_keep_same_coordinates_separate() {
    let mut p = Plan::default();
    p.points[1].push((1, 1));
    p.points[3].push((50, 50));
    p.set_area(
        4,
        Grid {
            enabled: true,
            columns: 2,
            rows: 1,
            bounds: Some([(0, 0), (40, 20)]),
        },
    );
    p.excluded.entry(4).or_default().insert(0);
    p.migrate_currency();
    p.migrate_currency();
    let a = *p.currency_tabs.keys().next().unwrap();
    let b = p.add_currency_tab();
    p.positions_mut(b, true).push((2, 2));
    let id = p.add_currency(b, 3);
    p.positions_mut(id, false).push((50, 50));
    p.resolve_slots().unwrap();
    assert_eq!(p.currency_slots(3), [(a, (50, 50)), (b, (50, 50))]);
    assert_eq!(p.currency_slots(4), [(a, (30, 10))]);
    p.remove_currency_tab(a);
    assert_eq!(p.currency_slots(3), [(b, (50, 50))]);
    assert!(p.currency_slots(4).is_empty());
}
#[test]
fn ring_tags_exact_names_and_cumulative_weights() {
    let db: Catalog = serde_json::from_str(include_str!("catalog.json")).unwrap();
    let ring = &db["Ring"];
    let (key, fire) = ring
        .mods
        .iter()
        .find(|(_, m)| m.name == "+#% to Fire Resistance")
        .unwrap();
    let mut p = Plan {
        base: "Ring".into(),
        ..Default::default()
    };
    p.filters.insert(key.clone(), 2);
    let read = |name: &str| {
        ring.parse(&format!(
            "Item Class: Rings\nRarity: Normal\n{name}\n--------\nItem Level: 85"
        ))
    };
    assert!(read("Bone Ring").is_none());
    assert!(!p.eligible(ring, &read("Cryonic Ring").unwrap()));
    assert!(p.eligible(ring, &read("Enthalpic Ring").unwrap()));
    let total = p.side_weight(ring, 1);
    assert_eq!(p.mod_weight(fire, 2), fire.weights[0] + fire.weights[1]);
    assert!(p.average_clicks(ring, fire, 1) > p.average_clicks(ring, fire, 2));
    p.exact = Some("Cryonic Ring".into());
    assert!(!p.eligible(ring, &read("Enthalpic Ring").unwrap()));
    assert!(p.side_weight(ring, 1) < total);
    assert_eq!(p.average_clicks(ring, fire, 2), None);
}
#[test]
fn mandatory_open_slots_override_any_and_control_augmentation() {
    let db: Catalog = serde_json::from_str(include_str!("catalog.json")).unwrap();
    let b = &db["Utility Flask"];
    let mut p = Plan::default();
    let prefix = "Item Class: Utility Flasks\nRarity: Magic\nGranite Flask\n--------\nItem Level: 85\n--------\n{ Prefix Modifier (Tier: 1) }\nGain 3 Charges when you are Hit by an Enemy";
    let one = b.parse(prefix).unwrap();
    let both = b
        .parse(&format!(
            "{prefix}\n{{ Suffix Modifier (Tier: 2) }}\n50% increased Armour during Effect"
        ))
        .unwrap();
    for (key, m) in &b.mods {
        if m.side == 0 {
            p.filters.insert(key.clone(), 1);
        }
    }
    p.open_slots[1] = [Some(1), None];
    assert!(p.any[0] && p.any[1]);
    assert_eq!(p.decide(b, &one), Action::Keep);
    assert_eq!(p.decide(b, &both), Action::Alter);
    assert!(!p.can_augment());
    assert!(p.slot_error(b, false).is_none());
    p.open_slots[1] = [None, Some(0)];
    assert_eq!(p.decide(b, &one), Action::Augment);
    assert_eq!(p.decide(b, &both), Action::Keep);
    p.any = [false, false];
    p.filters.clear();
    assert_eq!(p.decide(b, &one), Action::Augment);
    p.aug = false;
    assert_eq!(p.decide(b, &one), Action::Alter);
    p.open_slots[0] = [Some(1), None];
    assert_eq!(p.decide(b, &both), Action::Alter);
    p.open_slots[1] = [Some(1), None];
    assert!(p.slot_error(b, false).is_some());
    p.open_slots[1] = [Some(1), Some(0)];
    assert!(p.slot_error(b, false).is_some());
    p.open_slots[1] = [None, None];
    let key = b.mods.iter().find(|(_, m)| m.side == 0).unwrap().0;
    p.filters.insert(key.clone(), 1);
    assert!(p.slot_error(b, false).is_some());
}
#[test]
fn annul_only_after_alteration_and_verify_survivor() {
    let db: Catalog = serde_json::from_str(include_str!("catalog.json")).unwrap();
    let b = &db["Utility Flask"];
    let mut p = Plan::default();
    let mut wanted = Item {
        normal: false,
        level: 85,
        identity: "Granite Flask/85".into(),
        mods: Default::default(),
    };
    for (side, slot) in wanted.mods.iter_mut().enumerate() {
        let (key, m) = b
            .mods
            .iter()
            .find(|(_, m)| m.side == side && m.tiers.len() > 1)
            .unwrap();
        p.filters.insert(key.clone(), 1);
        *slot = Some((1, words(&m.name)));
    }
    for side in 0..2 {
        let mut mixed = wanted.clone();
        mixed.mods[1 - side].as_mut().unwrap().0 = 2;
        let alt = (Action::Alter, wanted.clone());
        p.annul = false;
        assert_eq!(p.next_action(b, &mixed, Some(&alt)), Ok(Action::Alter));
        p.annul = true;
        assert_eq!(p.next_action(b, &mixed, None), Ok(Action::Alter));
        assert_eq!(p.next_action(b, &wanted, Some(&alt)), Ok(Action::Keep));
        assert_eq!(
            p.next_action(b, &mixed, Some(&alt)),
            Ok(Action::Annul(side))
        );
        let attempt = (Action::Annul(side), mixed.clone());
        let mut hit = mixed.clone();
        hit.mods[1 - side] = None;
        let mut miss = mixed.clone();
        miss.mods[side] = None;
        assert_eq!(p.next_action(b, &hit, Some(&attempt)), Ok(Action::Augment));
        assert_eq!(p.next_action(b, &miss, Some(&attempt)), Ok(Action::Alter));
        assert!(p.next_action(b, &mixed, Some(&attempt)).is_err());
        assert_eq!(
            p.next_action(b, &mixed, Some(&(Action::Augment, hit.clone()))),
            Ok(Action::Alter)
        );
        let mut free = p.clone();
        free.filters.retain(|key, _| b.mods[key].side == side);
        free.open_slots[1 - side][0] = Some(1);
        assert_eq!(
            free.next_action(b, &mixed, Some(&alt)),
            Ok(Action::Annul(side))
        );
        assert_eq!(free.next_action(b, &hit, Some(&attempt)), Ok(Action::Keep));
    }
}
