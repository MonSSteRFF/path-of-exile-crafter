use super::*;
use currency::{Layout as TabLayout, ORBS};

fn group(ui: &mut Ui, key: impl std::hash::Hash, title: &str, en: bool) -> (bool, bool) {
    let id = ui.make_persistent_id(("group", key));
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(true);
    let add = ui
        .horizontal(|ui| {
            ui.heading(title);
            let add = ui
                .button("+")
                .on_hover_text(tr(en, "Добавить", "Add"))
                .clicked();
            let hint = if open {
                tr(en, "Свернуть все", "Collapse all")
            } else {
                tr(en, "Раскрыть все", "Expand all")
            };
            let r = ui
                .add_sized([24., 22.], Button::new(""))
                .on_hover_text(hint);
            let c = r.rect.center();
            let d = if open { 1. } else { -1. };
            ui.painter().add(Shape::line(
                vec![
                    c + vec2(-4., -2. * d),
                    c + vec2(0., 2. * d),
                    c + vec2(4., -2. * d),
                ],
                Stroke::new(1.6_f32, ui.visuals().text_color()),
            ));
            if r.clicked() {
                open = !open;
            }
            add
        })
        .inner;
    open |= add;
    ui.data_mut(|d| d.insert_temp(id, open));
    (open, add)
}
fn name_field(ui: &mut Ui, plan: &mut Plan, id: usize, name: String, width: f32, en: bool) -> bool {
    let label = plan.labels.entry(id).or_default();
    ui.add(
        TextEdit::singleline(label)
            .hint_text(RichText::new(name).color(ui.visuals().text_color()))
            .desired_width(width),
    )
    .on_hover_text(tr(en, "Название карточки", "Card name"))
    .lost_focus()
}
fn delete_button(ui: &mut Ui, en: bool) -> bool {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.small_button("×")
            .on_hover_text(tr(en, "Удалить карточку", "Remove card"))
            .clicked()
    })
    .inner
}
impl App {
    pub(super) fn positions(&mut self, ui: &mut Ui) {
        let en = self.cfg.en;
        let t = |ru, us| tr(en, ru, us);
        let current = self.cfg.current;
        let mut save = false;
        for (kind, title) in [
            (5, t("Базы", "Sources")),
            (6, t("Инвентарь", "Inventory")),
            (7, t("Результаты", "Outputs")),
        ] {
            let (open, add) = group(ui, (current, kind), title, en);
            if add {
                self.cfg.plans[current].add_area(kind);
                save = true
            }
            if open {
                let ids = self.cfg.plans[current].ids(kind);
                save |= self.area_cards(ui, &ids, title, None);
            }
            ui.add_space(4.);
        }
        let title = t("Валюта", "Currency");
        let (open, add) = group(ui, (current, "currency"), title, en);
        if add {
            self.cfg.plans[current].add_currency_tab();
            save = true;
        }
        if open {
            let tabs: Vec<_> = self.cfg.plans[current]
                .currency_tabs
                .keys()
                .copied()
                .collect();
            for (n, tab) in tabs.into_iter().enumerate() {
                ui.push_id(("currency", current, tab), |ui| {
                    let mut remove = false;
                    card(ui).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let plan = &mut self.cfg.plans[current];
                        ui.horizontal(|ui| {
                            save |= name_field(
                                ui,
                                plan,
                                tab,
                                format!("{title} {}", n + 1),
                                ui.available_width().min(210.),
                                en,
                            );
                            remove = delete_button(ui, en);
                        });
                        save |= point_controls(
                            ui,
                            plan.positions_mut(tab, true),
                            (tab, true),
                            &mut self.capture,
                            &mut self.preview,
                            &mut self.message,
                            en,
                        );
                        let layout = &mut plan.currency_tabs.get_mut(&tab).unwrap().layout;
                        let options = [
                            (TabLayout::Normal, t("Обычная 12×12", "Normal 12×12")),
                            (TabLayout::Quad, "Quad 24×24"),
                            (TabLayout::Essence, t("Эссенции", "Essence")),
                            (TabLayout::Special, t("Валютная", "Currency")),
                        ];
                        let current = options.iter().find(|(value, _)| value == layout).unwrap().1;
                        ComboBox::from_id_salt("tab_layout")
                            .width(166.)
                            .selected_text(current)
                            .show_ui(ui, |ui| {
                                for (value, label) in options {
                                    save |= ui.selectable_value(layout, value, label).changed();
                                }
                            });
                        self.scanner.controls(ui, plan, tab, &mut self.preview, en);
                        ui.separator();
                        let (open, add) = group(ui, tab, t("Сферы", "Orbs"), en);
                        if add {
                            let kind = ORBS
                                .iter()
                                .find(|(kind, _)| {
                                    !plan.currency_tabs[&tab]
                                        .items
                                        .iter()
                                        .any(|&id| plan.kind(id) == *kind)
                                })
                                .unwrap_or(&ORBS[0])
                                .0;
                            plan.add_currency(tab, kind);
                            save = true;
                        }
                        if open {
                            let ids = plan.currency_tabs[&tab].items.clone();
                            save |= self.area_cards(ui, &ids, "", Some(tab));
                        }
                    });
                    if remove {
                        self.cfg.plans[current].remove_currency_tab(tab);
                        self.editing_area = None;
                        save = true;
                    }
                });
            }
        }
        if save {
            self.save()
        }
    }
    fn area_cards(&mut self, ui: &mut Ui, ids: &[usize], title: &str, tab: Option<usize>) -> bool {
        let gap = ui.spacing().item_spacing.x;
        let available = ui.available_width();
        let count = ((available + gap) / (350. + gap)).floor().max(1.) as usize;
        let width = ((available + gap) / count as f32 - gap).min(374.);
        let mut save = false;
        let mut remove = None;
        for (row, chunk) in ids.chunks(count).enumerate() {
            ui.horizontal_top(|ui| {
                for (offset, &id) in chunk.iter().enumerate() {
                    let name = format!("{title} {}", row * count + offset + 1);
                    ui.allocate_ui_with_layout(
                        vec2(width, 0.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.push_id((self.cfg.current, id), |ui| {
                                let frame = card(ui)
                                    .fill(if tab.is_some() {
                                        ui.visuals().panel_fill
                                    } else {
                                        ui.visuals().faint_bg_color
                                    })
                                    .show(ui, |ui| {
                                        ui.set_width(width - 18.);
                                        let plan = &mut self.cfg.plans[self.cfg.current];
                                        ui.horizontal(|ui| {
                                            if tab.is_some() {
                                                let old = plan.kind(id);
                                                let mut kind = old;
                                                let label = ORBS
                                                    .iter()
                                                    .find(|o| o.0 == kind)
                                                    .map_or("—", |o| o.1);
                                                ComboBox::from_id_salt("orb")
                                                    .selected_text(label)
                                                    .show_ui(ui, |ui| {
                                                        for (value, label) in ORBS {
                                                            ui.selectable_value(
                                                                &mut kind, value, label,
                                                            );
                                                        }
                                                    });
                                                if kind != old {
                                                    plan.set_currency_kind(id, kind);
                                                    save = true;
                                                }
                                            } else {
                                                save |= name_field(
                                                    ui,
                                                    plan,
                                                    id,
                                                    name,
                                                    width * 0.47,
                                                    self.cfg.en,
                                                );
                                            }
                                            let g = plan.area(id);
                                            if !plan.unchecked_outputs.contains(&id)
                                                && g.enabled
                                                && g.valid()
                                            {
                                                muted(ui, format!("·  {} × {}", g.columns, g.rows));
                                            }
                                            if (tab.is_some() || ids.len() > 1)
                                                && delete_button(ui, self.cfg.en)
                                            {
                                                remove = Some(id)
                                            }
                                        });
                                        save |= self.area_body(ui, id, tab);
                                    });
                                if frame.response.contains_pointer()
                                    && self.preview.is_none()
                                    && self.show_grid.is_none()
                                    && self.selection.is_none()
                                {
                                    let plan = &self.cfg.plans[self.cfg.current];
                                    let g = plan.area(id);
                                    if plan.unchecked_outputs.contains(&id) {
                                        self.preview = plan.positions(id, true).first().copied();
                                    } else if g.enabled && g.valid() {
                                        self.show_grid = Some(g)
                                    } else {
                                        self.preview = plan.positions(id, false).first().copied()
                                    }
                                }
                            });
                        },
                    );
                }
            });
        }
        if let Some(id) = remove {
            let plan = &mut self.cfg.plans[self.cfg.current];
            if tab.is_some() {
                plan.remove_currency(id);
            } else {
                plan.remove_area(id);
            }
            self.editing_area = None;
            save = true;
        }
        save
    }
    fn area_body(&mut self, ui: &mut Ui, id: usize, tab: Option<usize>) -> bool {
        let en = self.cfg.en;
        let t = |ru, us| tr(en, ru, us);
        let plan = &mut self.cfg.plans[self.cfg.current];
        let kind = if tab.is_some() { 3 } else { plan.kind(id) };
        let inventory = kind == 6;
        let game = input::game_bounds();
        let mut g = plan.area(id);
        let mut save = false;
        ui.columns(2, |columns| {
            let ui = &mut columns[0];
            if matches!(kind, 5 | 7) {
                save |= point_controls(
                    ui,
                    plan.positions_mut(id, true),
                    (id,true),
                    &mut self.capture,
                    &mut self.preview,
                    &mut self.message,
                    en,
                );
            } else if inventory {
                muted(ui, t("Подходящие предметы в этих слотах войдут в первую партию. Свободные места заполнятся из вкладок баз.", "Eligible items here join the first batch. Free slots are filled from base tabs."));
            }
            if kind==7{
                let mut skip=plan.unchecked_outputs.contains(&id);
                if ui.checkbox(&mut skip,t("Не проверять","Skip slot checks")).on_hover_text(t(
                    "Подходит для Flask Tab. После переноса программа всё равно проверяет инвентарь.",
                    "Suitable for a Flask Tab. Inventory is still checked after the transfer."
                )).changed(){
                    if skip{plan.unchecked_outputs.insert(id);}else{plan.unchecked_outputs.remove(&id);}
                    save=true;
                }
                if skip{return}
            }
            if g.valid() && (kind == 3 || !plan.positions(id, false).is_empty() || !g.enabled) {
                save |= ui
                    .checkbox(&mut g.enabled, t("Сетка", "Use grid"))
                    .changed();
            }
            if g.enabled && g.valid() {
                let cells = g.columns * g.rows;
                let selected = cells
                    - plan
                        .excluded
                        .get(&id)
                        .map_or(0, |set| set.range(..cells).count());
                let active = self.editing_area == Some(id);
                if ui
                    .selectable_label(
                        active,
                        format!("{}  {selected}/{cells}", t("Клетки", "Slots")),
                    )
                    .clicked()
                {
                    self.editing_area = (!active).then_some(id)
                }
            } else if kind == 3 || !plan.positions(id, false).is_empty() {
                save |= point_controls(
                    ui,
                    plan.positions_mut(id, false),
                    (id,false),
                    &mut self.capture,
                    &mut self.preview,
                    &mut self.message,
                    en,
                );
            }
            let ui = &mut columns[1];
            ui.horizontal_wrapped(|ui| {
                for quad in [false, true] {
                    if quad && inventory {
                        continue;
                    }
                    let label = if quad {
                        "Quad"
                    } else if g.valid() {
                        t("Переразметить", "Redraw area")
                    } else {
                        t("Разметить", "Select area")
                    };
                    if ui
                        .button(label)
                        .on_hover_text(t(
                            "Кликните по клетке или протяните рамку. Esc отменяет выбор",
                            "Click a cell or drag a rectangle. Esc cancels",
                        ))
                        .clicked()
                    {
                        self.marker.show(None);
                        let template = game.map(|b| selection::panel_grid(b, inventory, quad));
                        self.selection =
                            Some((id, selection::begin(g, template, en, ui.ctx().clone(),self.cfg.visibility)));
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                for quad in [false, true] {
                    if inventory && quad {
                        continue;
                    }
                    let full = game.map(|b| selection::panel_grid(b, inventory, quad));
                    let label = if inventory {
                        t("Весь инвентарь 12×5", "Full inventory 12×5")
                    } else if quad {
                        "24×24"
                    } else {
                        "12×12"
                    };
                    let r = ui
                        .add_enabled(full.is_some(), Button::new(label).small())
                        .on_hover_text(t("Заполнить всю область", "Use the entire panel"))
                        .on_disabled_hover_text(t("Откройте Path of Exile", "Open Path of Exile"));
                    if r.hovered() {
                        self.show_grid = full
                    }
                    if r.clicked() {
                        g = full.unwrap();
                        plan.excluded.remove(&id);
                        save = true;
                    }
                }
                if let Some(source) = tab.and_then(|tab| {
                    plan.currency_tabs[&tab]
                        .items
                        .iter()
                        .copied()
                        .find(|&other| {
                            other != id && plan.kind(other) == 3 && plan.area(other).valid()
                        })
                }) && ui
                    .small_button(t("Сетка Alteration", "Alteration grid"))
                    .clicked()
                {
                    g = plan.area(source);
                    g.enabled = true;
                    plan.excluded.remove(&id);
                    save = true;
                }
            });
        });
        if !plan.unchecked_outputs.contains(&id)
            && g.enabled
            && g.valid()
            && self.editing_area == Some(id)
        {
            let excluded = plan.excluded.entry(id).or_default();
            ui.horizontal(|ui| {
                if ui.button(t("Все", "All")).clicked() {
                    excluded.clear();
                    save = true;
                }
                if ui.button(t("Снять все", "Clear")).clicked() {
                    *excluded = (0..g.columns * g.rows).collect();
                    save = true;
                }
            });
            slot_picker(ui, g, excluded);
            save |= ui.input(|i| i.pointer.primary_released()) && ui.ui_contains_pointer();
        }

        plan.set_area(id, g);
        save
    }
}
